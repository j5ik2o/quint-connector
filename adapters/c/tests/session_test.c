/* SPDX-License-Identifier: Apache-2.0 OR MIT */
/* What the library answers for requests, driver code, and values that are right or wrong. */
#include "internal.h"

#include <inttypes.h>
#include <stdlib.h>
#include <string.h>

#define COUNT(array) (sizeof(array) / sizeof((array)[0]))

#define HELLO "{\"op\": \"hello\", \"protocol_version\": 1}"
#define SHUTDOWN "{\"op\": \"shutdown\"}"
#define PICKS(value) "{\"p\": {\"tag\": \"Some\", \"value\": " value "}}"
#define INIT(trace) "{\"op\": \"init\", \"trace_index\": " trace ", \"picks\": " PICKS("true") "}"
#define STEP_WITH(trace, step, action, picks)                                                                          \
  "{\"op\": \"step\", \"trace_index\": " trace ", \"step_index\": " step ", \"action\": \"" action                    \
  "\", \"picks\": " picks "}"
#define STEP(step) STEP_WITH("0", step, "Act", PICKS("true"))
#define OK "{\"ok\": true}\n"
#define STATE(value) "{\"ok\": true, \"state\": {\"x\": " value "}}\n"
#define HELLO_OK                                                                                                       \
  "{\"ok\": true, \"protocol_version\": 1, \"compare_fields\": [\"x\"], \"known_actions\": [\"Act\"]}\n"

static int failures;

static void check(bool condition, const char *name, const char *detail) {
  if (!condition) {
    fprintf(stderr, "FAILED: %s: %s\n", name, detail);
    failures++;
  }
}

/* --- A driver whose state is the pick `p` ----------------------------------- */

typedef struct echo {
  int inits;
  int steps;
  int closes;
  bool init_returns_null;
  bool init_fails;
  bool step_fails;
  bool close_fails;
  /* Replaces the projection. */
  void (*project)(qc_context *context, qc_value *state);
  /* Replaces the step. */
  void (*step)(qc_context *context);
} echo;

static void *echo_init(qc_context *context, void *user_data) {
  echo *self = user_data;
  self->inits++;
  if (self->init_fails) {
    qc_fail(context, "init failed");
  }
  return self->init_returns_null ? NULL : self;
}

static void echo_step(qc_context *context, void *instance, const char *action) {
  echo *self = instance;
  self->steps++;
  check(strcmp(action, "Act") == 0, "action", action);
  if (self->step_fails) {
    qc_fail(context, "step %d failed: %s", self->steps, "\xff\"quoted\"");
    qc_fail(context, "the second failure");
  }
  if (self->step != NULL) {
    self->step(context);
  }
}

static void echo_project(qc_context *context, void *instance, qc_value *state) {
  echo *self = instance;
  if (self->project != NULL) {
    self->project(context, state);
  } else {
    qc_put_field(context, state, "x", qc_pick(context, "p"));
  }
}

static void echo_close(qc_context *context, void *instance) {
  echo *self = instance;
  self->closes++;
  if (self->close_fails) {
    qc_fail(context, "still busy");
  }
}

typedef struct exchange {
  /* All replies, each with its line feed. */
  char *replies;
  int exit_code;
} exchange;

/* Sends bytes to the library and collects what it writes. */
static exchange exchange_bytes(echo *self, const char *requests, size_t length) {
  static const char *const fields[] = {"x"};
  static const char *const actions[] = {"Act"};
  const qc_driver driver = {fields, 1, actions, 1, echo_init, echo_step, echo_project, echo_close, self};
  FILE *in = tmpfile();
  FILE *out = tmpfile();
  if (in == NULL || out == NULL || fwrite(requests, 1, length, in) != length) {
    perror("cannot use a temporary file");
    exit(1);
  }
  rewind(in);
  exchange result = {NULL, qc_serve(&driver, in, out)};
  long size = ftell(out);
  rewind(out);
  result.replies = calloc((size_t)size + 1, 1);
  if (result.replies == NULL || fread(result.replies, 1, (size_t)size, out) != (size_t)size) {
    perror("cannot read the replies");
    exit(1);
  }
  fclose(in);
  fclose(out);
  return result;
}

/* Sends requests, separated by line feeds, and returns the reply at `index`. The caller frees it. */
static char *reply_to(echo *self, const char *requests, size_t index) {
  exchange result = exchange_bytes(self, requests, strlen(requests));
  char *start = result.replies;
  for (size_t i = 0; i < index && *start != '\0'; i++) {
    start += strcspn(start, "\n");
    start += *start == '\n';
  }
  size_t length = strcspn(start, "\n");
  length += start[length] == '\n';
  memmove(result.replies, start, length);
  result.replies[length] = '\0';
  return result.replies;
}

static bool is_error(const char *reply, const char *part) {
  return strncmp(reply, "{\"ok\": false, \"error\": \"", 23) == 0 && strstr(reply, part) != NULL;
}

static void expect_exchange(const char *name, echo *self, const char *requests, const char *replies, int exit_code) {
  exchange result = exchange_bytes(self, requests, strlen(requests));
  check(strcmp(result.replies, replies) == 0, name, result.replies);
  check(result.exit_code == exit_code, name, "wrong exit code");
  free(result.replies);
}

static void expect_error(const char *name, echo *self, const char *requests, size_t index, const char *part) {
  char *reply = reply_to(self, requests, index);
  check(is_error(reply, part), name, reply);
  free(reply);
}

/* --- Requests --------------------------------------------------------------- */

static void test_order_of_requests(void) {
  echo self = {0};
  expect_exchange(
      "a complete exchange", &self,
      HELLO "\r\n" INIT("4") "\n" STEP_WITH("4", "1", "Act", PICKS("false")) "\n" INIT("5") "\n" SHUTDOWN "\r\n",
      HELLO_OK STATE("true") STATE("false") STATE("true") OK, 0);
  check(self.inits == 2 && self.steps == 1 && self.closes == 2, "a complete exchange", "wrong number of calls");

  expect_exchange("the input ends", &(echo){0}, HELLO "\n", HELLO_OK, 1);
  expect_exchange("a last line without a line feed", &(echo){0}, HELLO "\n" SHUTDOWN, HELLO_OK, 1);
  self = (echo){0};
  expect_exchange("the input ends in a trace", &self, HELLO "\n" INIT("0") "\n", HELLO_OK STATE("true"), 1);
  check(self.closes == 1, "the input ends in a trace", "not closed");

  expect_exchange("shutdown alone", &(echo){0}, SHUTDOWN "\n", OK, 0);
  expect_error("hello without a version", &(echo){0}, "{\"op\": \"hello\"}\n", 0, "protocol_version");
  expect_error("the version is a fraction", &(echo){0}, "{\"op\": \"hello\", \"protocol_version\": 1.0}\n", 0, "integer");
  expect_error("init before hello", &(echo){0}, INIT("0") "\n", 0, "hello");
  expect_error("hello twice", &(echo){0}, HELLO "\n" HELLO "\n", 1, "not the first request");
  expect_error("step before init", &(echo){0}, HELLO "\n" STEP("1") "\n", 1, "init");
  expect_error("a trace is left out", &(echo){0}, HELLO "\n" INIT("0") "\n" INIT("2") "\n", 2, "trace 2");

  static const char other_version[] = "{\"op\": \"hello\", \"protocol_version\": 20, \"new_key\": null}\n";
  char requests[512];
  snprintf(requests, sizeof requests, "%s%s\n%s\n", other_version, INIT("0"), SHUTDOWN);
  char *reply = reply_to(&(echo){0}, requests, 0);
  check(strcmp(reply, HELLO_OK) == 0, "another version", reply);
  free(reply);
  expect_error("init after another version", &(echo){0}, requests, 1, "hello");
  reply = reply_to(&(echo){0}, requests, 2);
  check(strcmp(reply, OK) == 0, "shutdown after another version", reply);
  free(reply);
}

static void test_hello_cannot_follow_a_failure(void) {
  static const char *const first[] = {"not json", "{\"op\": \"hello\"}", INIT("0")};
  for (size_t i = 0; i < COUNT(first); i++) {
    echo self = {0};
    char requests[512];
    snprintf(requests, sizeof requests, "%s\n%s\n%s\n%s\n", first[i], HELLO, INIT("0"), SHUTDOWN);
    expect_error(first[i], &self, requests, 0, "");
    expect_error(first[i], &self, requests, 1, "not the first request");
    expect_error(first[i], &self, requests, 2, "before a successful hello");
    check(self.inits == 0, first[i], "init ran");
    exchange result = exchange_bytes(&self, requests, strlen(requests));
    size_t length = strlen(result.replies);
    check(length > strlen(OK) && strcmp(result.replies + length - strlen(OK), OK) == 0, first[i], result.replies);
    check(result.exit_code == 0, first[i], "wrong exit code");
    free(result.replies);
  }
}

static void test_wrong_steps_do_not_reach_the_driver(void) {
  static const char *const steps[] = {
      STEP_WITH("0", "2", "Act", PICKS("true")), STEP_WITH("0", "0", "Act", PICKS("true")),
      STEP_WITH("1", "1", "Act", PICKS("true")), STEP_WITH("0", "1", "act", PICKS("true")),
      STEP_WITH("0", "1", "Act\\u0000", PICKS("true")), STEP_WITH("0", "1", "Act", "{\"p\": true}"),
      STEP_WITH("0", "1", "Act", "{\"p\": {\"tag\": \"None\", \"value\": true}}"),
      STEP_WITH("0", "1", "Act", "{\"#p\": {\"tag\": \"None\", \"value\": {\"#tup\": []}}}"),
      STEP_WITH("0", "1", "Act", "[]"), STEP_WITH("0", "1", "Act", "null"),
      "{\"op\": \"step\", \"trace_index\": 0, \"step_index\": 1, \"action\": 1, \"picks\": {}}"};
  for (size_t i = 0; i < COUNT(steps); i++) {
    echo self = {0};
    char requests[1024];
    snprintf(requests, sizeof requests, "%s\n%s\n%s\n%s\n", HELLO, INIT("0"), steps[i], SHUTDOWN);
    expect_error(steps[i], &self, requests, 2, "");
    check(self.steps == 0, steps[i], "the step ran");
  }
}

static void test_malformed_requests(void) {
  static const char *const wrong[] = {
      "", " ", "not json", "nul", "True", "NaN", "[]", "null", "1", "01", "+1", "1.", ".5", "-", "1e", "{", "{}}",
      "{'op': 1}", "{op: 1}", "{\"op\" 1}", "[1,]", "[1 2]", "[", "\"open", "\"\\", "\"\\x\"", "\"\\u12\"",
      "\"\\u+123\"", "\"\\ud800\"", "\"\\udc00\\ud800\"", "\"\\ud800\\u0041\"", "\"tab\there\"", "// comment",
      "\xEF\xBB\xBF{\"op\": \"shutdown\"}", "\xC2\xA0{\"op\": \"shutdown\"}", "{\"op\": \"\xFF\"}",
      "{\"op\": \"\xC0\xAF\"}", "{\"op\": \"\xED\xA0\x80\"}", "{\"op\": \"\xF4\x90\x80\x80\"}", "{\"op\": \"\xE2\x82",
      "{\"op\": \"shutdown\"} {}", "{\"op\": \"shutdown\",}", "{\"op\": \"shutdown\", \"extra\": true}",
      "{\"op\": \"shutdown\", \"op\": \"shutdown\"}", "{\"op\": \"shutdown\", \"\\u006fp\": \"shutdown\"}",
      "{\"op\": \"Shutdown\"}", "{\"op\": \"shutdown\\u0000\"}", "{\"op\": 1}", "{}",
      "{\"op\": \"init\", \"trace_index\": 0}", "{\"op\": \"init\", \"trace_index\": 0, \"picks\": null}",
      "{\"op\": \"init\", \"trace_index\": 0, \"picks\": {}, \"x\": 1}",
      "{\"op\": \"init\", \"trace_index\": 0.0, \"picks\": {}}", "{\"op\": \"init\", \"trace_index\": 0e0, \"picks\": {}}",
      "{\"op\": \"init\", \"trace_index\": \"0\", \"picks\": {}}", "{\"op\": \"init\", \"trace_index\": -1, \"picks\": {}}",
      "{\"op\": \"init\", \"trace_index\": -0, \"picks\": {}}",
      "{\"op\": \"init\", \"trace_index\": 18446744073709551616, \"picks\": {}}"};
  for (size_t i = 0; i < COUNT(wrong); i++) {
    char requests[512];
    snprintf(requests, sizeof requests, "%s\n%s\n%s\n", HELLO, wrong[i], SHUTDOWN);
    echo self = {0};
    exchange result = exchange_bytes(&self, requests, strlen(requests));
    size_t start = strlen(HELLO_OK);
    size_t end = strlen(result.replies) - strlen(OK);
    check(is_error(result.replies + start, ""), wrong[i], result.replies);
    check(strcmp(result.replies + end, OK) == 0 && result.exit_code == 0, wrong[i], "shutdown must still succeed");
    check(self.inits == 0, wrong[i], "init ran");
    free(result.replies);
  }
  static const char zero_byte[] = HELLO "\0\n";
  exchange result = exchange_bytes(&(echo){0}, zero_byte, sizeof zero_byte - 1);
  check(is_error(result.replies, "malformed"), "a zero byte", result.replies);
  free(result.replies);
}

/* --- Values ----------------------------------------------------------------- */

/* Sends a value as a pick and expects it back in the state. NULL expects an error. */
static void expect_echo(const char *value, const char *expected) {
  size_t size = strlen(value) + 512;
  char *requests = malloc(size);
  char *state = malloc(size);
  if (requests == NULL || state == NULL) {
    exit(1);
  }
  snprintf(requests, size, "%s\n%s\n" STEP_WITH("0", "1", "Act", PICKS("%s")) "\n", HELLO, INIT("0"), value);
  snprintf(state, size, STATE("%s"), expected == NULL ? "" : expected);
  echo self = {0};
  char *reply = reply_to(&self, requests, 2);
  if (expected == NULL) {
    check(is_error(reply, "") && self.steps == 0, value, reply);
  } else {
    check(strcmp(reply, state) == 0, value, reply);
  }
  free(reply);
  free(requests);
  free(state);
}

#define INTEGER(digits) "{\"#bigint\": \"" digits "\"}"

static void test_values_round_trip(void) {
  static const char *const values[] = {
      INTEGER("0"), INTEGER("-2"), INTEGER("123456789012345678901234567890"), "true", "false", "\"\"", "\"3\"",
      "\"\\\"\\\\\\u000a\\u0000日本😀\"", "{\"#tup\": []}", "{\"#tup\": [" INTEGER("1") ", " INTEGER("1") "]}", "[]",
      "[[], [\"a\", \"a\"], [{\"#tup\": [[]]}]]", "{\"#set\": []}", "{\"#set\": [[], [\"b\", \"a\"]]}",
      "{\"#set\": [{\"#tup\": [true]}, [true]]}", "{\"#map\": []}", "{\"#map\": [[[], []]]}",
      "{\"#map\": [[\"k\", \"v\"], [{\"#set\": [\"a\", \"b\"]}, {\"#map\": [[true, false]]}]]}", "{}",
      "{\"xs\": [true, false]}", "{\"mbt::x\": {\"nested\": {\"#set\": []}}, \"value\": true}",
      "{\"tag\": \"Bag\", \"value\": []}", "{\"tag\": \"Some\", \"value\": {\"tag\": \"None\", \"value\": {\"#tup\": []}}}",
      "{\"tag\": \"A\"}", "{\"tag\": true, \"value\": true}", "{\"tag\": \"A\", \"value\": true, \"x\": true}",
      "{\"tag\": \"\", \"value\": {\"tag\": \"x\\u0000\", \"value\": {}}}"};
  for (size_t i = 0; i < COUNT(values); i++) {
    expect_echo(values[i], values[i]);
  }
  /* Integers are sorted as numbers. */
  expect_echo(
      "{\"#set\": [" INTEGER("10") ", " INTEGER("9") ", " INTEGER("-10") ", " INTEGER("-9") "]}",
      "{\"#set\": [" INTEGER("-10") ", " INTEGER("-9") ", " INTEGER("9") ", " INTEGER("10") "]}");
  expect_echo("\"\\\"\\/\\b\\f\\n\\r\\t\\u00e9\\ud83d\\uDE00\"", "\"\\\"/\\u0008\\u000c\\u000a\\u000d\\u0009é😀\"");
}

static void test_wrong_values(void) {
  static const char *const values[] = {
      "null", "3", "[3]", "[null]", "{\"#bigint\": 3}", INTEGER(""), INTEGER("-"), INTEGER("+1"), INTEGER("01"),
      INTEGER("-0"), INTEGER("-01"), INTEGER(" 1"), INTEGER("1.0"), INTEGER("0x1"), INTEGER("0_2"), INTEGER("١"),
      INTEGER("1\\u0000"), "{\"#bigint\": \"1\", \"x\": true}", "{\"#tup\": {}}", "{\"#tup\": [null]}", "{\"#set\": [1]}",
      "{\"#set\": true}", "{\"#set\": [\"a\", \"a\"]}", "{\"#set\": [[], []]}",
      "{\"#set\": [{\"#set\": [\"a\", \"b\"]}, {\"#set\": [\"b\", \"a\"]}]}",
      "{\"#set\": [{\"#map\": [[\"a\", true], [\"b\", true]]}, {\"#map\": [[\"b\", true], [\"a\", true]]}]}",
      "{\"#set\": [{\"a\": true, \"b\": true}, {\"b\": true, \"a\": true}]}",
      "{\"#set\": [{\"tag\": \"A\", \"value\": \"a\"}, {\"tag\": \"A\", \"value\": \"a\"}]}",
      "{\"#map\": [[\"k\", true], [\"k\", false]]}", "{\"#map\": [[]]}", "{\"#map\": [[\"k\"]]}",
      "{\"#map\": [[\"k\", \"v\", \"w\"]]}", "{\"#map\": [\"kv\"]}", "{\"#map\": {\"k\": \"v\"}}", "{\"#meta\": {}}",
      "{\"#unserializable\": \"x\"}", "{\"a\": true, \"#x\": true}", "{\"a\": true, \"a\": true}",
      "{\"a\": true, \"\\u0061\": true}", "{\"a\": null}", "{\"tag\": 3, \"value\": true}",
      "{\"#x\": true, \"tag\": \"A\"}", "\"\\ud800\"", "{\"\\ud800\": true}"};
  for (size_t i = 0; i < COUNT(values); i++) {
    expect_echo(values[i], NULL);
  }
}

static char *nested(size_t depth) {
  char *value = calloc(2 * depth + 1, 1);
  if (value == NULL) {
    exit(1);
  }
  memset(value, '[', depth);
  memset(value + depth, ']', depth);
  return value;
}

static void project_nested(qc_context *context, qc_value *state, int depth) {
  qc_value *value = qc_list(context);
  for (int i = 1; i < depth; i++) {
    qc_value *outer = qc_list(context);
    qc_add(context, outer, value);
    value = outer;
  }
  qc_put_field(context, state, "x", value);
}

static void project_125_levels(qc_context *context, qc_value *state) {
  project_nested(context, state, 125);
}

static void project_126_levels(qc_context *context, qc_value *state) {
  project_nested(context, state, 126);
}

static void project_100000_levels(qc_context *context, qc_value *state) {
  project_nested(context, state, 100000);
}

static void test_nesting_limit(void) {
  /* A pick is inside the request, `picks`, and `Some`. The state is inside the reply. */
  char *deepest = nested(124);
  char *too_deep = nested(125);
  char *much_too_deep = nested(1000000);
  expect_echo(deepest, deepest);
  expect_echo(too_deep, NULL);
  expect_echo(much_too_deep, NULL);
  free(deepest);
  free(too_deep);
  free(much_too_deep);

  char *reply = reply_to(&(echo){.project = project_125_levels}, HELLO "\n" INIT("0") "\n", 1);
  check(strncmp(reply, "{\"ok\": true", 11) == 0, "a state with 127 levels", reply);
  free(reply);
  expect_error("a state with 128 levels", &(echo){.project = project_126_levels}, HELLO "\n" INIT("0") "\n", 1, "nested");
  expect_error("a deep state", &(echo){.project = project_100000_levels}, HELLO "\n" INIT("0") "\n", 1, "nested");
}

/* --- Driver code ------------------------------------------------------------ */

static void test_failures_of_the_driver(void) {
  echo self = {.step_fails = true};
  exchange result = exchange_bytes(
      &self, HELLO "\n" INIT("0") "\n" STEP("1") "\n" STEP("2") "\n" INIT("1") "\n" SHUTDOWN "\n",
      strlen(HELLO "\n" INIT("0") "\n" STEP("1") "\n" STEP("2") "\n" INIT("1") "\n" SHUTDOWN "\n"));
  static const char start[] =
      HELLO_OK STATE("true") "{\"ok\": false, \"error\": \"step 1 failed: ?\\\"quoted\\\"\"}\n{\"ok\": false";
  static const char end[] = STATE("true") OK;
  check(strncmp(result.replies, start, strlen(start)) == 0, "a failed step", result.replies);
  check(strcmp(result.replies + strlen(result.replies) - strlen(end), end) == 0, "after a failed step", result.replies);
  check(self.steps == 1 && self.closes == 2 && result.exit_code == 0, "a failed step", "wrong number of calls");
  free(result.replies);

  self = (echo){.init_returns_null = true};
  expect_error("init returns NULL", &self, HELLO "\n" INIT("0") "\n" SHUTDOWN "\n", 1, "NULL");
  check(self.closes == 0, "init returns NULL", "closed");
  self = (echo){.init_fails = true};
  expect_error("init fails", &self, HELLO "\n" INIT("0") "\n" SHUTDOWN "\n", 1, "init failed");
  check(self.closes == 1, "init fails", "not closed");

  self = (echo){.close_fails = true};
  expect_exchange(
      "close fails", &self, HELLO "\n" INIT("0") "\n" SHUTDOWN "\n",
      HELLO_OK STATE("true") "{\"ok\": false, \"error\": \"still busy\"}\n", 1);
  check(self.closes == 1, "close fails", "closed twice");
}

static void project_tag(qc_context *context, qc_value *state) {
  qc_put_field(context, state, "tag", qc_string(context, "A"));
  qc_put_field(context, state, "value", qc_boolean(context, true));
}

static void project_record_like_variant(qc_context *context, qc_value *state) {
  qc_value *record = qc_record(context);
  qc_put_field(context, record, "tag", qc_string(context, "A"));
  qc_put_field(context, record, "value", qc_boolean(context, true));
  qc_put_field(context, state, "x", record);
}

static void project_reserved_name(qc_context *context, qc_value *state) {
  qc_put_field(context, state, "#x", qc_boolean(context, true));
}

static void project_twice(qc_context *context, qc_value *state) {
  qc_put_field(context, state, "x", qc_boolean(context, true));
  qc_put_field(context, state, "x", qc_boolean(context, true));
}

static void project_invalid_utf8(qc_context *context, qc_value *state) {
  qc_put_field(context, state, "x", qc_string(context, "\xED\xA0\x80"));
}

static void project_invalid_name(qc_context *context, qc_value *state) {
  qc_put_field(context, state, "\xFF", qc_boolean(context, true));
}

static void project_minus_zero(qc_context *context, qc_value *state) {
  qc_put_field(context, state, "x", qc_decimal(context, "-0"));
}

static void project_null(qc_context *context, qc_value *state) {
  qc_put_field(context, state, "x", NULL);
}

static void project_repeated_element(qc_context *context, qc_value *state) {
  qc_value *set = qc_set(context);
  qc_add(context, set, qc_integer(context, 1));
  qc_add(context, set, qc_decimal(context, "1"));
  qc_put_field(context, state, "x", set);
}

static void project_repeated_key(qc_context *context, qc_value *state) {
  qc_value *map = qc_map(context);
  qc_put(context, map, qc_string(context, "k"), qc_integer(context, 1));
  qc_put(context, map, qc_string(context, "k"), qc_integer(context, 2));
  qc_put_field(context, state, "x", map);
}

static void project_cycle(qc_context *context, qc_value *state) {
  qc_value *inner = qc_list(context);
  qc_value *outer = qc_list(context);
  qc_add(context, outer, inner);
  qc_add(context, inner, outer);
  qc_put_field(context, state, "x", outer);
}

static void project_itself(qc_context *context, qc_value *state) {
  qc_put_field(context, state, "x", state);
}

static void project_element_of_record(qc_context *context, qc_value *state) {
  qc_add(context, state, qc_integer(context, 1));
}

static void test_projections(void) {
  char *reply = reply_to(&(echo){.project = project_tag}, HELLO "\n" INIT("0") "\n", 1);
  check(strcmp(reply, "{\"ok\": true, \"state\": {\"tag\": \"A\", \"value\": true}}\n") == 0, "variables with the names tag and value", reply);
  free(reply);

  static const struct {
    void (*project)(qc_context *context, qc_value *state);
    const char *error;
  } wrong[] = {
      {project_record_like_variant, "like a variant"}, {project_reserved_name, "starts with #"}, {project_twice, "occurs twice"},
      {project_invalid_utf8, "UTF-8"},       {project_invalid_name, "UTF-8"},          {project_minus_zero, "-0"},
      {project_null, "x is NULL"},           {project_repeated_element, "twice"},      {project_repeated_key, "twice"},
      {project_cycle, "cannot change"},      {project_itself, "contain itself"},       {project_element_of_record, "cannot add"}};
  for (size_t i = 0; i < COUNT(wrong); i++) {
    expect_error(wrong[i].error, &(echo){.project = wrong[i].project}, HELLO "\n" INIT("0") "\n", 1, wrong[i].error);
  }
}

static void step_with_optional_pick(qc_context *context) {
  check(qc_pick_optional(context, "unused") == NULL && !qc_failed(context), "a pick that is None", "a failure");
}

static void step_with_absent_pick(qc_context *context) {
  qc_pick_optional(context, "absent");
}

static void step_with_unused_pick(qc_context *context) {
  qc_as_boolean(context, qc_pick(context, "unused"));
}

static void test_picks(void) {
#define PICKED                                                                                                         \
  HELLO "\n" INIT("0") "\n" STEP_WITH("0", "1", "Act",                                                                 \
      "{\"p\": {\"tag\": \"Some\", \"value\": true}, \"unused\": {\"tag\": \"None\", \"value\": {\"#tup\": []}}}") "\n"
  char *reply = reply_to(&(echo){.step = step_with_optional_pick}, PICKED, 2);
  check(strcmp(reply, STATE("true")) == 0, "an optional pick", reply);
  free(reply);
  expect_error("an absent pick", &(echo){.step = step_with_absent_pick}, PICKED, 2, "no pick absent");
  expect_error("a pick that is None", &(echo){.step = step_with_unused_pick}, PICKED, 2, "pick unused is None");
}

/* --- Accessors -------------------------------------------------------------- */

/* Runs an expression on a new context and checks whether it reports a failure. */
#define CHECK_FAILURE(expected, expression)                                                                            \
  do {                                                                                                                 \
    qc_context local = {0};                                                                                            \
    qc_context *context = &local;                                                                                      \
    (void)(expression);                                                                                                \
    check(qc_failed(context) == (expected), #expression, qc_failed(context) ? context->failure : "no failure");        \
    qc_context_release(context);                                                                                       \
  } while (0)

#define CHECK_INTEGER(type, name, digits, fits, expected)                                                              \
  do {                                                                                                                 \
    qc_context context = {0};                                                                                          \
    type result = 1;                                                                                                   \
    bool returned = name(&context, qc_decimal(&context, digits), &result);                                             \
    check(                                                                                                             \
        returned == (fits) && qc_failed(&context) != (fits) && result == (expected), #name " of " digits,              \
        "a wrong result");                                                                                             \
    qc_context_release(&context);                                                                                      \
  } while (0)

static void test_integers_never_lose_digits(void) {
  CHECK_INTEGER(int8_t, qc_as_int8, "127", true, INT8_MAX);
  CHECK_INTEGER(int8_t, qc_as_int8, "128", false, 0);
  CHECK_INTEGER(int8_t, qc_as_int8, "-128", true, INT8_MIN);
  CHECK_INTEGER(int8_t, qc_as_int8, "-129", false, 0);
  CHECK_INTEGER(int16_t, qc_as_int16, "32767", true, INT16_MAX);
  CHECK_INTEGER(int16_t, qc_as_int16, "32768", false, 0);
  CHECK_INTEGER(int16_t, qc_as_int16, "-32768", true, INT16_MIN);
  CHECK_INTEGER(int16_t, qc_as_int16, "-32769", false, 0);
  CHECK_INTEGER(int32_t, qc_as_int32, "2147483647", true, INT32_MAX);
  CHECK_INTEGER(int32_t, qc_as_int32, "2147483648", false, 0);
  CHECK_INTEGER(int32_t, qc_as_int32, "-2147483648", true, INT32_MIN);
  CHECK_INTEGER(int32_t, qc_as_int32, "-2147483649", false, 0);
  CHECK_INTEGER(int64_t, qc_as_int64, "0", true, 0);
  CHECK_INTEGER(int64_t, qc_as_int64, "-1", true, -1);
  CHECK_INTEGER(int64_t, qc_as_int64, "9223372036854775807", true, INT64_MAX);
  CHECK_INTEGER(int64_t, qc_as_int64, "9223372036854775808", false, 0);
  CHECK_INTEGER(int64_t, qc_as_int64, "-9223372036854775808", true, INT64_MIN);
  CHECK_INTEGER(int64_t, qc_as_int64, "-9223372036854775809", false, 0);
  CHECK_INTEGER(int64_t, qc_as_int64, "100000000000000000000000000000", false, 0);
  CHECK_INTEGER(uint8_t, qc_as_uint8, "255", true, UINT8_MAX);
  CHECK_INTEGER(uint8_t, qc_as_uint8, "256", false, 0);
  CHECK_INTEGER(uint16_t, qc_as_uint16, "65535", true, UINT16_MAX);
  CHECK_INTEGER(uint16_t, qc_as_uint16, "65536", false, 0);
  CHECK_INTEGER(uint32_t, qc_as_uint32, "4294967295", true, UINT32_MAX);
  CHECK_INTEGER(uint32_t, qc_as_uint32, "4294967296", false, 0);
  CHECK_INTEGER(uint64_t, qc_as_uint64, "18446744073709551615", true, UINT64_MAX);
  CHECK_INTEGER(uint64_t, qc_as_uint64, "18446744073709551616", false, 0);
  CHECK_INTEGER(uint64_t, qc_as_uint64, "-1", false, 0);

  qc_context context = {0};
  check(
      strcmp(qc_as_decimal(&context, qc_integer(&context, INT64_MIN)), "-9223372036854775808") == 0
          && strcmp(qc_as_decimal(&context, qc_unsigned(&context, UINT64_MAX)), "18446744073709551615") == 0,
      "integers in decimal", "wrong digits");
  qc_context_release(&context);
}

static void test_accessors_reject_other_kinds(void) {
  size_t length;
  CHECK_FAILURE(true, qc_as_boolean(context, qc_integer(context, 1)));
  CHECK_FAILURE(true, qc_as_boolean(context, NULL));
  CHECK_FAILURE(true, qc_as_string(context, qc_integer(context, 1)));
  CHECK_FAILURE(true, qc_as_bytes(context, qc_boolean(context, true), &length));
  CHECK_FAILURE(true, qc_as_decimal(context, qc_string(context, "1")));
  CHECK_FAILURE(true, qc_count(context, qc_tuple(context), QC_LIST));
  CHECK_FAILURE(true, qc_count(context, qc_string(context, "abc"), QC_STRING));
  CHECK_FAILURE(true, qc_item(context, qc_list(context), 0));
  CHECK_FAILURE(true, qc_item(context, qc_string(context, "abc"), 0));
  CHECK_FAILURE(true, qc_item(context, qc_variant(context, "A", NULL), 0));
  CHECK_FAILURE(true, qc_key(context, qc_map(context), 0));
  CHECK_FAILURE(true, qc_field(context, qc_record(context), "x"));
  CHECK_FAILURE(true, qc_field(context, qc_map(context), "x"));
  CHECK_FAILURE(true, qc_variant_tag(context, qc_string(context, "A")));
  CHECK_FAILURE(true, qc_variant_payload(context, NULL));
  CHECK_FAILURE(true, qc_value_kind(context, NULL));
  CHECK_FAILURE(true, qc_pick(context, "p"));
  CHECK_FAILURE(true, qc_string(context, NULL));
  CHECK_FAILURE(true, qc_decimal(context, NULL));

  /* A C string would end at the zero byte. */
  CHECK_FAILURE(true, qc_as_string(context, qc_bytes(context, "a\0b", 3)));
  CHECK_FAILURE(false, qc_as_bytes(context, qc_bytes(context, "a\0b", 3), &length));
  check(length == 3, "a string with a zero byte", "wrong length");
}

int main(void) {
  test_order_of_requests();
  test_hello_cannot_follow_a_failure();
  test_wrong_steps_do_not_reach_the_driver();
  test_malformed_requests();
  test_values_round_trip();
  test_wrong_values();
  test_nesting_limit();
  test_failures_of_the_driver();
  test_projections();
  test_picks();
  test_integers_never_lose_digits();
  test_accessors_reject_other_kinds();
  if (failures > 0) {
    fprintf(stderr, "%d checks failed\n", failures);
    return 1;
  }
  puts("all checks passed");
  return 0;
}
