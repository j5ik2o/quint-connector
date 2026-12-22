/* SPDX-License-Identifier: Apache-2.0 OR MIT */
/* An implementation with a timer whose signal interrupts every slow system call. */
#define _XOPEN_SOURCE 700

#include "quint_connector.h"

#include <signal.h>
#include <string.h>
#include <sys/time.h>

/* Larger than any pipe, so that the signal also interrupts the reply. */
static char large_text[4000000];

static void ignore(int signal_number) {
  (void)signal_number;
}

static void *init(qc_context *context, void *user_data) {
  (void)user_data;
  memset(large_text, 'a', sizeof large_text - 1);
  /* Without SA_RESTART, an interrupted call fails with EINTR. */
  struct sigaction action = {.sa_handler = ignore};
  const struct itimerval interval = {{0, 200}, {0, 200}};
  if (sigaction(SIGALRM, &action, NULL) != 0 || setitimer(ITIMER_REAL, &interval, NULL) != 0) {
    qc_fail(context, "cannot start the timer");
  }
  return large_text;
}

static void step(qc_context *context, void *instance, const char *action) {
  (void)context;
  (void)instance;
  (void)action;
}

static void project(qc_context *context, void *instance, qc_value *state) {
  qc_put_field(context, state, "bytesRead", qc_integer(context, 0));
  qc_put_field(context, state, "text", qc_string(context, instance));
}

int main(void) {
  static const char *const fields[] = {"bytesRead"};
  static const char *const actions[] = {"Write", "Read"};
  const qc_driver driver = {
      .compare_fields = fields,
      .compare_field_count = 1,
      .known_actions = actions,
      .known_action_count = 2,
      .init = init,
      .step = step,
      .project = project,
  };
  return qc_run(&driver);
}
