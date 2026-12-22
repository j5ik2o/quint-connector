/* SPDX-License-Identifier: Apache-2.0 OR MIT */
/* The driver of the `counter` suite. `--broken` is the negative control. */
#include "quint_connector.h"

#include <stdlib.h>
#include <string.h>

typedef struct counter {
  int64_t count;
  const char *mode;
} counter;

static void *init(qc_context *context, void *user_data) {
  (void)context;
  counter *instance = calloc(1, sizeof *instance);
  if (instance != NULL) {
    instance->mode = user_data;
  }
  return instance;
}

static void step(qc_context *context, void *instance, const char *action) {
  counter *self = instance;
  int32_t amount;
  if (!qc_as_int32(context, qc_pick(context, "amount"), &amount)) {
    return;
  }
  if (strcmp(self->mode, "--hang") == 0) {
    for (;;) {
    }
  }
  if (strcmp(action, "Increment") == 0) {
    self->count += amount + (strcmp(self->mode, "--broken") == 0);
  } else if (strcmp(action, "Decrement") == 0) {
    self->count -= amount;
  } else {
    qc_fail(context, "unknown action %s", action);
  }
}

static void project(qc_context *context, void *instance, qc_value *state) {
  const counter *self = instance;
  qc_put_field(context, state, "count", qc_integer(context, self->count));
}

static void close_counter(qc_context *context, void *instance) {
  (void)context;
  free(instance);
}

int main(int argc, char **argv) {
  static const char *const fields[] = {"count"};
  static const char *const actions[] = {"Increment", "Decrement"};
  static char correct[] = "";
  const qc_driver driver = {
      .compare_fields = fields,
      .compare_field_count = 1,
      .known_actions = actions,
      .known_action_count = 2,
      .init = init,
      .step = step,
      .project = project,
      .close = close_counter,
      .user_data = argc > 1 ? argv[1] : correct,
  };
  return qc_run(&driver);
}
