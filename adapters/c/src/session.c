/* SPDX-License-Identifier: Apache-2.0 OR MIT */
#include "internal.h"

#include <errno.h>
#include <stdlib.h>
#include <string.h>

#define PROTOCOL_VERSION "1"

typedef enum phase {
  AWAIT_HELLO,
  /* The first request failed, or the core speaks another version. Only `shutdown` can succeed. */
  AWAIT_SHUTDOWN,
  /* No trace is running: before the first `init`, or after a failure. */
  AWAIT_INIT,
  IN_TRACE
} phase;

typedef struct session {
  const qc_driver *driver;
  phase phase;
  /* What `init` returned, until `close` ran. */
  void *instance;
  bool had_trace;
  uint64_t trace_index;
  uint64_t next_step;
} session;

/* --- Reading a request ------------------------------------------------------ */

/* Checks that the request has these keys and no others. `keys` ends with NULL. */
static bool has_keys(qc_context *context, const qc_json *request, const char *const *keys) {
  size_t count = 0;
  for (; keys[count] != NULL; count++) {
    if (qc_json_member(request, keys[count]) == NULL) {
      qc_fail(context, "the request has no key %s", keys[count]);
      return false;
    }
  }
  if (request->count != count) {
    qc_fail(context, "the request has an unknown key");
    return false;
  }
  return true;
}

static bool is_integer(const qc_json *json) {
  return json != NULL && json->kind == QC_JSON_NUMBER && strpbrk(json->text.bytes, ".eE") == NULL;
}

static bool read_position(qc_context *context, const qc_json *request, const char *key, uint64_t *position) {
  const qc_json *number = qc_json_member(request, key);
  if (!is_integer(number)) {
    qc_fail(context, "%s must be an integer", key);
    return false;
  }
  return qc_as_uint64(context, qc_decimal(context, number->text.bytes), position);
}

/* --- Answering a request ---------------------------------------------------- */

static void write_names(qc_context *context, qc_output *reply, const char *key, const char *const *names, size_t count) {
  qc_write(context, reply, ", ");
  qc_write_string(context, reply, qc_text_of(key));
  qc_write(context, reply, ": [");
  for (size_t i = 0; i < count; i++) {
    qc_write(context, reply, i > 0 ? ", " : "");
    const qc_value *name = qc_string(context, names[i]);
    if (name != NULL) {
      qc_encode(context, reply, name);
    }
  }
  qc_write(context, reply, "]");
}

static void answer_hello(session *s, qc_context *context, const qc_json *request, qc_output *reply) {
  static const char *const keys[] = {"op", "protocol_version", NULL};
  if (s->phase != AWAIT_HELLO) {
    qc_fail(context, "hello is not the first request");
    return;
  }
  const qc_json *version = qc_json_member(request, "protocol_version");
  if (!is_integer(version)) {
    qc_fail(context, "protocol_version must be an integer");
    return;
  }
  /* Another version can have other keys, and the core compares the versions. */
  bool same_version = strcmp(version->text.bytes, PROTOCOL_VERSION) == 0;
  if (same_version && !has_keys(context, request, keys)) {
    return;
  }
  qc_write(context, reply, "{\"ok\": true, \"protocol_version\": " PROTOCOL_VERSION);
  write_names(context, reply, "compare_fields", s->driver->compare_fields, s->driver->compare_field_count);
  write_names(context, reply, "known_actions", s->driver->known_actions, s->driver->known_action_count);
  qc_write(context, reply, "}");
  if (!qc_failed(context)) {
    s->phase = same_version ? AWAIT_INIT : AWAIT_SHUTDOWN;
  }
}

/* Ends the trace. No step is possible until the next `init`. */
static void end_trace(session *s, qc_context *context) {
  void *instance = s->instance;
  s->instance = NULL;
  if (s->phase == IN_TRACE) {
    s->phase = AWAIT_INIT;
  }
  if (instance != NULL && s->driver->close != NULL) {
    s->driver->close(context, instance);
  }
}

static void answer_state(session *s, qc_context *context, qc_output *reply) {
  if (qc_failed(context)) {
    return;
  }
  qc_value *state = qc_record(context);
  s->driver->project(context, s->instance, state);
  /* The reply is one more object around the state. */
  if (state->depth >= QC_MAX_DEPTH) {
    qc_fail(context, "the state has too many nested arrays and objects");
  }
  if (qc_failed(context)) {
    return;
  }
  qc_write(context, reply, "{\"ok\": true, \"state\": ");
  qc_encode(context, reply, state);
  qc_write(context, reply, "}");
}

static void answer_init(session *s, qc_context *context, const qc_json *request, qc_output *reply) {
  static const char *const keys[] = {"op", "trace_index", "picks", NULL};
  uint64_t trace_index;
  if (!has_keys(context, request, keys) || !read_position(context, request, "trace_index", &trace_index)) {
    return;
  }
  if (s->phase != AWAIT_INIT && s->phase != IN_TRACE) {
    qc_fail(context, "init came before a successful hello");
    return;
  }
  if (s->had_trace && trace_index != s->trace_index + 1) {
    qc_fail(context, "trace %llu does not follow trace %llu", (unsigned long long)trace_index,
            (unsigned long long)s->trace_index);
    return;
  }
  context->picks = qc_decode_picks(context, qc_json_member(request, "picks"));
  if (context->picks == NULL) {
    return;
  }
  end_trace(s, context);
  if (qc_failed(context)) {
    return;
  }
  s->had_trace = true;
  s->trace_index = trace_index;
  s->next_step = 1;
  s->instance = s->driver->init(context, s->driver->user_data);
  if (s->instance == NULL) {
    qc_fail(context, "init returned NULL");
    return;
  }
  s->phase = IN_TRACE;
  answer_state(s, context, reply);
}

static bool is_known_action(const qc_driver *driver, qc_text action) {
  for (size_t i = 0; i < driver->known_action_count; i++) {
    if (qc_compare_text(qc_text_of(driver->known_actions[i]), action) == 0) {
      return true;
    }
  }
  return false;
}

static void answer_step(session *s, qc_context *context, const qc_json *request, qc_output *reply) {
  static const char *const keys[] = {"op", "trace_index", "step_index", "action", "picks", NULL};
  uint64_t trace_index;
  uint64_t step_index;
  if (!has_keys(context, request, keys) || !read_position(context, request, "trace_index", &trace_index)
      || !read_position(context, request, "step_index", &step_index)) {
    return;
  }
  if (s->phase != IN_TRACE) {
    qc_fail(context, "step came without a successful init");
    return;
  }
  if (trace_index != s->trace_index || step_index != s->next_step) {
    qc_fail(context, "expected trace %llu step %llu, but got trace %llu step %llu", (unsigned long long)s->trace_index,
            (unsigned long long)s->next_step, (unsigned long long)trace_index, (unsigned long long)step_index);
    return;
  }
  const qc_json *action = qc_json_member(request, "action");
  if (action->kind != QC_JSON_STRING || !is_known_action(s->driver, action->text)) {
    qc_fail(context, "unknown action %s", action->kind == QC_JSON_STRING ? action->text.bytes : "of a wrong type");
    return;
  }
  context->picks = qc_decode_picks(context, qc_json_member(request, "picks"));
  if (context->picks == NULL) {
    return;
  }
  s->next_step++;
  s->driver->step(context, s->instance, action->text.bytes);
  answer_state(s, context, reply);
}

static void answer_shutdown(session *s, qc_context *context, qc_output *reply) {
  end_trace(s, context);
  if (!qc_failed(context)) {
    qc_write(context, reply, "{\"ok\": true}");
  }
}

/* Answers one request. Returns whether it was `shutdown`. */
static bool answer(session *s, qc_context *context, qc_text line, qc_output *reply) {
  const qc_json *request = qc_json_parse(context, line.bytes, line.length);
  if (request == NULL) {
    return false;
  }
  if (request->kind != QC_JSON_OBJECT) {
    qc_fail(context, "a request must be a JSON object");
    return false;
  }
  const qc_json *op = qc_json_member(request, "op");
  if (op == NULL || op->kind != QC_JSON_STRING) {
    qc_fail(context, "op must be a string");
    return false;
  }
  if (qc_compare_text(op->text, qc_text_of("hello")) == 0) {
    answer_hello(s, context, request, reply);
  } else if (qc_compare_text(op->text, qc_text_of("init")) == 0) {
    answer_init(s, context, request, reply);
  } else if (qc_compare_text(op->text, qc_text_of("step")) == 0) {
    answer_step(s, context, request, reply);
  } else if (qc_compare_text(op->text, qc_text_of("shutdown")) == 0) {
    static const char *const keys[] = {"op", NULL};
    if (has_keys(context, request, keys)) {
      answer_shutdown(s, context, reply);
      return true;
    }
  } else {
    qc_fail(context, "unknown op %s", op->text.bytes);
  }
  return false;
}

/* --- The loop --------------------------------------------------------------- */

/* A signal handler of the implementation can interrupt a stream. Then the stream can go on. */
static bool was_interrupted(FILE *stream) {
  if (!ferror(stream) || errno != EINTR) {
    return false;
  }
  clearerr(stream);
  return true;
}

/* Reads a line without its end. A last line without a line feed is not a request. */
static bool read_line(qc_context *context, FILE *requests, qc_text *line) {
  char *bytes = NULL;
  size_t length = 0;
  size_t capacity = 0;
  for (int c = getc(requests); c != '\n'; c = getc(requests)) {
    if (c == EOF) {
      if (was_interrupted(requests)) {
        continue;
      }
      return false;
    }
    bytes = qc_grow(context, bytes, length, &capacity, 1);
    bytes[length++] = (char)c;
  }
  *line = (qc_text){length == 0 ? "" : bytes, length};
  return true;
}

/* Releases the implementation after a failure. The reply already names the first failure. */
static void abandon_trace(session *s) {
  qc_context context = {0};
  end_trace(s, &context);
  if (qc_failed(&context)) {
    fprintf(stderr, "quint-connector: cannot release the implementation: %s\n", context.failure);
  }
  qc_context_release(&context);
}

static bool write_reply(qc_context *context, FILE *replies, qc_output *reply) {
  if (qc_failed(context)) {
    /* The reply is complete before any of it is written, so half a reply can go. */
    reply->length = 0;
    qc_write(context, reply, "{\"ok\": false, \"error\": ");
    qc_write_string(context, reply, qc_text_of(context->failure));
    qc_write(context, reply, "}");
  }
  qc_write(context, reply, "\n");
  size_t written = 0;
  do {
    written += fwrite(reply->bytes + written, 1, reply->length - written, replies);
  } while (written < reply->length && was_interrupted(replies));
  return written == reply->length && fflush(replies) == 0;
}

/* Answers the next request. Returns the exit code, or -1 to go on. */
static int serve_request(session *s, FILE *requests, FILE *replies) {
  qc_context context = {0};
  qc_output reply = {0};
  qc_text line;
  if (!read_line(&context, requests, &line)) {
    fputs("quint-connector: the requests ended without shutdown\n", stderr);
    qc_context_release(&context);
    return 1;
  }
  bool is_last = answer(s, &context, line, &reply);
  /* Show the output of the implementation at the step that it belongs to. */
  fflush(stdout);
  bool failed = qc_failed(&context);
  bool written = write_reply(&context, replies, &reply);
  qc_context_release(&context);
  if (!written) {
    fputs("quint-connector: cannot write a reply\n", stderr);
    return 1;
  }
  if (failed) {
    if (s->phase == AWAIT_HELLO) {
      s->phase = AWAIT_SHUTDOWN;
    }
    abandon_trace(s);
  }
  return is_last ? failed : -1;
}

int qc_serve(const qc_driver *driver, FILE *requests, FILE *replies) {
  session s = {.driver = driver};
  int exit_code;
  do {
    exit_code = serve_request(&s, requests, replies);
  } while (exit_code < 0);
  abandon_trace(&s);
  return exit_code;
}

int qc_run(const qc_driver *driver) {
  if (driver->init == NULL || driver->step == NULL || driver->project == NULL) {
    fputs("quint-connector: a driver needs init, step, and project\n", stderr);
    return 1;
  }
  FILE *requests;
  FILE *replies;
  if (!qc_claim_streams(&requests, &replies)) {
    perror("quint-connector: cannot redirect the standard streams");
    return 1;
  }
  int exit_code = qc_serve(driver, requests, replies);
  fclose(requests);
  return fclose(replies) == 0 ? exit_code : 1;
}
