/* SPDX-License-Identifier: Apache-2.0 OR MIT */
/* An implementation that uses the standard streams in every way that the library must survive. */
#include "quint_connector.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef _WIN32
#include <io.h>
#include <windows.h>
#define write_descriptor _write
#else
#include <unistd.h>
#define write_descriptor write
#endif

static int64_t bytes_read;

static void *init(qc_context *context, void *user_data) {
  (void)context;
  (void)user_data;
  bytes_read = 0;
  return &bytes_read;
}

static void step(qc_context *context, void *instance, const char *action) {
  static const char noise[] = "noise from a descriptor\n";
  if (strcmp(action, "Write") == 0) {
    puts("noise from stdio");
    if (write_descriptor(1, noise, sizeof noise - 1) < 0 || system("echo noise from a child") != 0) {
      qc_fail(context, "cannot make noise");
    }
#ifdef _WIN32
    DWORD written;
    WriteFile(GetStdHandle(STD_OUTPUT_HANDLE), noise, sizeof noise - 1, &written, NULL);
#endif
  } else {
    while (getchar() != EOF) {
      ++*(int64_t *)instance;
    }
  }
}

static void project(qc_context *context, void *instance, qc_value *state) {
  qc_put_field(context, state, "bytesRead", qc_integer(context, *(int64_t *)instance));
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
