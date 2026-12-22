/* SPDX-License-Identifier: Apache-2.0 OR MIT */
/* Stands in for `quint-connector`. The environment variable FAKE_ANSWER selects the answer. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct answer {
  const char *name;
  const char *output;
  int exit_code;
} answer;

#define PASS "{\"outcome\": \"pass\", \"traces\": [{\"trace_index\": 0, \"steps_checked\": 1}]}\n"
#define FAIL "{\"outcome\": \"fail\", \"failure\": {\"kind\": \"DriverError\", \"reason\": \"broken\"}}\n"

static const answer ANSWERS[] = {
    {"pass", PASS, 0},
    {"fail", FAIL, 1},
    {"pass-with-exit-code-1", PASS, 1},
    {"fail-with-exit-code-0", FAIL, 0},
    {"pass-without-traces", "{\"outcome\": \"pass\", \"traces\": []}\n", 0},
    {"pass-without-the-key-traces", "{\"outcome\": \"pass\"}\n", 0},
    {"failure-without-a-kind", "{\"outcome\": \"fail\"}\n", 1},
    {"unknown-outcome", "{\"outcome\": \"skipped\", \"traces\": []}\n", 0},
    {"two-reports", PASS PASS, 0},
    {"not-json", "pass\n", 0},
    {"no-output", "", 0},
    {"stopped", "", 1},
};

int main(int argc, char **argv) {
  const char *wanted = getenv("FAKE_ANSWER");
  for (int i = 1; i < argc; i++) {
    fprintf(stderr, "[%s]", argv[i]);
  }
  fputs("\n", stderr);
  for (size_t i = 0; wanted != NULL && i < sizeof ANSWERS / sizeof ANSWERS[0]; i++) {
    if (strcmp(ANSWERS[i].name, wanted) == 0) {
      if (strcmp(ANSWERS[i].output, FAIL) == 0) {
        fputs("quint-connector: FAILED: driver error: broken\n", stderr);
      }
      fputs(ANSWERS[i].output, stdout);
      return ANSWERS[i].exit_code;
    }
  }
  return 99;
}
