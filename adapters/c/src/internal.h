/* SPDX-License-Identifier: Apache-2.0 OR MIT */
#ifndef QC_INTERNAL_H
#define QC_INTERNAL_H

#include "quint_connector.h"

#include <stdio.h>

/* The limit of spec/itf.md section 3.10 for one message. */
#define QC_MAX_DEPTH 127

/* UTF-8 that can contain zero bytes. A zero byte also follows the end. */
typedef struct qc_text {
  const char *bytes;
  size_t length;
} qc_text;

struct qc_context {
  struct qc_allocation *allocations;
  const char *failure;
  /* A record from the name of each pick to `Some` or `None`. */
  const qc_value *picks;
};

struct qc_value {
  qc_kind kind;
  /* Nested arrays and objects in the encoding of the value. */
  int depth;
  /* Part of another value, so it must not change. */
  bool frozen;
  bool boolean;
  /* The digits of an integer, a string, or the tag of a variant. */
  qc_text text;
  /* The keys of a map and the names of a record, in the order of `items`. */
  const qc_value **keys;
  /* A set is sorted by its items. A map and a record are sorted by their keys. */
  const qc_value **items;
  size_t count;
  size_t capacity;
};

/* --- context.c --- */

void qc_context_release(qc_context *context);
/* Zeroed memory that lives as long as the context. Ends the process if there is none. */
void *qc_allocate(qc_context *context, size_t count, size_t size);
/* Makes room for one more element. */
void *qc_grow(qc_context *context, void *array, size_t count, size_t *capacity, size_t size);
qc_text qc_copy(qc_context *context, const char *bytes, size_t length);
qc_text qc_text_of(const char *string);
int qc_compare_text(qc_text a, qc_text b);
bool qc_is_utf8(const char *bytes, size_t length);
void qc_replace_invalid_utf8(char *string);

/* --- json.c --- */

typedef enum qc_json_kind {
  QC_JSON_NULL,
  QC_JSON_BOOLEAN,
  QC_JSON_NUMBER,
  QC_JSON_STRING,
  QC_JSON_ARRAY,
  QC_JSON_OBJECT
} qc_json_kind;

typedef struct qc_json {
  qc_json_kind kind;
  bool boolean;
  /* A string, or the spelling of a number, so that nothing can round it. */
  qc_text text;
  /* The names of an object, in the order of `items`. */
  qc_text *names;
  const struct qc_json **items;
  size_t count;
  size_t capacity;
} qc_json;

/* Reads one strict JSON document (RFC 8259). Returns NULL after a failure. */
const qc_json *qc_json_parse(qc_context *context, const char *bytes, size_t length);
/* Returns NULL if the object has no such member. */
const qc_json *qc_json_member(const qc_json *object, const char *name);

typedef struct qc_output {
  char *bytes;
  size_t length;
  size_t capacity;
} qc_output;

void qc_write(qc_context *context, qc_output *output, const char *json);
void qc_write_string(qc_context *context, qc_output *output, qc_text text);

/* --- value.c --- */

/* Reads the encoding of spec/itf.md section 3. Returns NULL after a failure. */
const qc_value *qc_decode(qc_context *context, const qc_json *json);
/* Reads `picks`. */
const qc_value *qc_decode_picks(qc_context *context, const qc_json *json);
void qc_encode(qc_context *context, qc_output *output, const qc_value *value);
/* A total order. The result is 0 only for equal values. */
int qc_compare(const qc_value *a, const qc_value *b);

/* --- session.c --- */

/* Answers requests until `shutdown` or the end of the input. Returns the exit code. */
int qc_serve(const qc_driver *driver, FILE *requests, FILE *replies);

/* --- streams.c --- */

/* Takes the protocol streams away from the rest of the process. */
bool qc_claim_streams(FILE **requests, FILE **replies);

#endif
