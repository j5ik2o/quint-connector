/* SPDX-License-Identifier: Apache-2.0 OR MIT */
/*
 * The driver of the `values` suite. `--broken` is the negative control. The
 * implementation keeps integers as decimal strings, so they have no size limit.
 */
#include "quint_connector.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* --- The implementation ----------------------------------------------------- */

typedef struct label {
  char *key;
  char *text;
} label;

typedef struct row {
  char **numbers;
  size_t count;
} row;

typedef enum shape_kind { EMPTY, CIRCLE, RECT } shape_kind;

typedef struct values {
  char *number;
  bool flag;
  char *text;
  char *pair_text;
  char *pair_number;
  char **members;
  size_t member_count;
  label *labels;
  size_t label_count;
  char *name;
  bool active;
  shape_kind shape;
  /* The radius of a circle, or the width of a rectangle. */
  char *width;
  char *height;
  row *rows;
  size_t row_count;
  /* Everything above that is not in the struct itself. */
  void **memory;
  size_t memory_count;
} values;

static void *resize(void *memory, size_t size) {
  void *resized = realloc(memory, size > 0 ? size : 1);
  if (resized == NULL) {
    fputs("out of memory\n", stderr);
    exit(1);
  }
  return resized;
}

/* Memory that lives as long as the implementation. */
static void *allocate(values *self, size_t size) {
  self->memory = resize(self->memory, (self->memory_count + 1) * sizeof(void *));
  void *memory = resize(NULL, size);
  self->memory[self->memory_count++] = memory;
  return memory;
}

static char *copy(values *self, const char *text) {
  char *memory = allocate(self, strlen(text) + 1);
  strcpy(memory, text);
  return memory;
}

static void add_member(values *self, const char *number) {
  for (size_t i = 0; i < self->member_count; i++) {
    if (strcmp(self->members[i], number) == 0) {
      return;
    }
  }
  char **members = allocate(self, (self->member_count + 1) * sizeof *members);
  for (size_t i = 0; i < self->member_count; i++) {
    members[i] = self->members[i];
  }
  members[self->member_count++] = copy(self, number);
  self->members = members;
}

static void put_label(values *self, const char *key, const char *text) {
  for (size_t i = 0; i < self->label_count; i++) {
    if (strcmp(self->labels[i].key, key) == 0) {
      self->labels[i].text = copy(self, text);
      return;
    }
  }
  label *labels = allocate(self, (self->label_count + 1) * sizeof *labels);
  for (size_t i = 0; i < self->label_count; i++) {
    labels[i] = self->labels[i];
  }
  labels[self->label_count++] = (label){copy(self, key), copy(self, text)};
  self->labels = labels;
}

static void append_row(values *self, row added) {
  row *rows = allocate(self, (self->row_count + 1) * sizeof *rows);
  for (size_t i = 0; i < self->row_count; i++) {
    rows[i] = self->rows[i];
  }
  rows[self->row_count++] = added;
  self->rows = rows;
}

/* --- The driver ------------------------------------------------------------- */

static void *init(qc_context *context, void *user_data) {
  const bool *broken = user_data;
  values *self = resize(NULL, sizeof *self);
  *self = (values){0};
  self->number = copy(self, *broken ? "0" : qc_as_decimal(context, qc_pick(context, "firstNumber")));
  self->text = copy(self, "");
  self->pair_text = copy(self, "");
  self->pair_number = copy(self, "0");
  self->name = copy(self, "");
  return self;
}

static void close_values(qc_context *context, void *instance) {
  (void)context;
  values *self = instance;
  for (size_t i = 0; i < self->memory_count; i++) {
    free(self->memory[i]);
  }
  free(self->memory);
  free(self);
}

static void add_members(qc_context *context, values *self, const qc_value *members) {
  size_t count = qc_count(context, members, QC_SET);
  for (size_t i = 0; i < count; i++) {
    add_member(self, qc_as_decimal(context, qc_item(context, members, i)));
  }
}

static void merge_labels(qc_context *context, values *self, const qc_value *labels) {
  size_t count = qc_count(context, labels, QC_MAP);
  for (size_t i = 0; i < count; i++) {
    put_label(
        self, qc_as_decimal(context, qc_key(context, labels, i)), qc_as_string(context, qc_item(context, labels, i)));
  }
}

static void rotate_shape(qc_context *context, values *self, const qc_value *shape) {
  const char *tag = qc_variant_tag(context, shape);
  const qc_value *payload = qc_variant_payload(context, shape);
  if (strcmp(tag, "Empty") == 0) {
    self->shape = EMPTY;
  } else if (strcmp(tag, "Circle") == 0) {
    self->shape = CIRCLE;
    self->width = copy(self, qc_as_decimal(context, payload));
  } else if (strcmp(tag, "Rect") == 0) {
    self->shape = RECT;
    self->width = copy(self, qc_as_decimal(context, qc_field(context, payload, "height")));
    self->height = copy(self, qc_as_decimal(context, qc_field(context, payload, "width")));
  } else {
    qc_fail(context, "unknown shape %s", tag);
  }
}

static void append_rows(qc_context *context, values *self, const qc_value *rows) {
  size_t row_count = qc_count(context, rows, QC_LIST);
  for (size_t i = 0; i < row_count; i++) {
    const qc_value *numbers = qc_item(context, rows, i);
    row added = {NULL, qc_count(context, numbers, QC_LIST)};
    added.numbers = allocate(self, added.count * sizeof(char *));
    for (size_t j = 0; j < added.count; j++) {
      added.numbers[j] = copy(self, qc_as_decimal(context, qc_item(context, numbers, j)));
    }
    append_row(self, added);
  }
}

static void step(qc_context *context, void *instance, const char *action) {
  values *self = instance;
  if (strcmp(action, "SetNumber") == 0) {
    self->number = copy(self, qc_as_decimal(context, qc_pick(context, "newNumber")));
  } else if (strcmp(action, "SetFlag") == 0) {
    self->flag = qc_as_boolean(context, qc_pick(context, "newFlag"));
  } else if (strcmp(action, "SetText") == 0) {
    self->text = copy(self, qc_as_string(context, qc_pick(context, "newText")));
  } else if (strcmp(action, "SwapPair") == 0) {
    const qc_value *pair = qc_pick(context, "newPair");
    if (qc_count(context, pair, QC_TUPLE) != 2) {
      qc_fail(context, "newPair is not a pair");
      return;
    }
    self->pair_number = copy(self, qc_as_decimal(context, qc_item(context, pair, 0)));
    self->pair_text = copy(self, qc_as_string(context, qc_item(context, pair, 1)));
  } else if (strcmp(action, "AddMembers") == 0) {
    add_members(context, self, qc_pick(context, "newMembers"));
  } else if (strcmp(action, "MergeLabels") == 0) {
    merge_labels(context, self, qc_pick(context, "newLabels"));
  } else if (strcmp(action, "InvertProfile") == 0) {
    const qc_value *profile = qc_pick(context, "newProfile");
    self->name = copy(self, qc_as_string(context, qc_field(context, profile, "name")));
    self->active = !qc_as_boolean(context, qc_field(context, profile, "active"));
  } else if (strcmp(action, "RotateShape") == 0) {
    rotate_shape(context, self, qc_pick(context, "newShape"));
  } else if (strcmp(action, "AppendRows") == 0) {
    append_rows(context, self, qc_pick(context, "newRows"));
  } else {
    qc_fail(context, "unknown action %s", action);
  }
}

static const qc_value *project_shape(qc_context *context, const values *self) {
  switch (self->shape) {
    case CIRCLE: return qc_variant(context, "Circle", qc_decimal(context, self->width));
    case RECT: {
      qc_value *sides = qc_record(context);
      qc_put_field(context, sides, "width", qc_decimal(context, self->width));
      qc_put_field(context, sides, "height", qc_decimal(context, self->height));
      return qc_variant(context, "Rect", sides);
    }
    case EMPTY: break;
  }
  return qc_variant(context, "Empty", NULL);
}

static void project(qc_context *context, void *instance, qc_value *state) {
  const values *self = instance;
  qc_put_field(context, state, "number", qc_decimal(context, self->number));
  qc_put_field(context, state, "flag", qc_boolean(context, self->flag));
  qc_put_field(context, state, "text", qc_string(context, self->text));

  qc_value *pair = qc_tuple(context);
  qc_add(context, pair, qc_string(context, self->pair_text));
  qc_add(context, pair, qc_decimal(context, self->pair_number));
  qc_put_field(context, state, "pair", pair);

  qc_value *members = qc_set(context);
  for (size_t i = 0; i < self->member_count; i++) {
    qc_add(context, members, qc_decimal(context, self->members[i]));
  }
  qc_put_field(context, state, "members", members);

  qc_value *labels = qc_map(context);
  for (size_t i = 0; i < self->label_count; i++) {
    qc_put(context, labels, qc_decimal(context, self->labels[i].key), qc_string(context, self->labels[i].text));
  }
  qc_put_field(context, state, "labels", labels);

  qc_value *profile = qc_record(context);
  qc_put_field(context, profile, "name", qc_string(context, self->name));
  qc_put_field(context, profile, "active", qc_boolean(context, self->active));
  qc_put_field(context, state, "profile", profile);

  qc_put_field(context, state, "shape", project_shape(context, self));

  qc_value *rows = qc_list(context);
  for (size_t i = 0; i < self->row_count; i++) {
    qc_value *numbers = qc_list(context);
    for (size_t j = 0; j < self->rows[i].count; j++) {
      qc_add(context, numbers, qc_decimal(context, self->rows[i].numbers[j]));
    }
    qc_add(context, rows, numbers);
  }
  qc_put_field(context, state, "rows", rows);
}

#define COUNT(array) (sizeof(array) / sizeof((array)[0]))

int main(int argc, char **argv) {
  static const char *const fields[] = {
      "number", "flag", "text", "pair", "members", "labels", "profile", "shape", "rows"};
  static const char *const actions[] = {
      "SetNumber",   "SetFlag",       "SetText",     "SwapPair",  "AddMembers",
      "MergeLabels", "InvertProfile", "RotateShape", "AppendRows"};
  bool broken = argc > 1 && strcmp(argv[1], "--broken") == 0;
  const qc_driver driver = {
      .compare_fields = fields,
      .compare_field_count = COUNT(fields),
      .known_actions = actions,
      .known_action_count = COUNT(actions),
      .init = init,
      .step = step,
      .project = project,
      .close = close_values,
      .user_data = &broken,
  };
  return qc_run(&driver);
}
