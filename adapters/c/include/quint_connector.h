/* SPDX-License-Identifier: Apache-2.0 OR MIT */
/*
 * Turns handwritten driver code into a process that `quint-connector` can
 * replay Quint traces against. See README.md for a guide.
 *
 * Failures. The first failure in a callback is reported to the core, and the
 * run fails. The driver code reports one with qc_fail(). Every function below
 * reports its own, and then returns NULL, 0, false, or "". A driver that does
 * not look at the result therefore still fails the run.
 *
 * Memory. The library owns every qc_value and every string that it returns.
 * They live until the callback returns. Copy what the implementation keeps.
 */
#ifndef QUINT_CONNECTOR_H
#define QUINT_CONNECTOR_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#if defined(__GNUC__)
#define QC_PRINTF(string, first) __attribute__((format(printf, string, first)))
#else
#define QC_PRINTF(string, first)
#endif

/* One request of the core. */
typedef struct qc_context qc_context;

/* A Quint value. It does not change once it is part of another value. */
typedef struct qc_value qc_value;

typedef enum qc_kind {
  QC_INTEGER,
  QC_BOOLEAN,
  QC_STRING,
  QC_TUPLE,
  QC_LIST,
  QC_SET,
  QC_MAP,
  QC_RECORD,
  QC_VARIANT
} qc_kind;

typedef struct qc_driver {
  /* The state fields that the core compares after every step, in order. */
  const char *const *compare_fields;
  size_t compare_field_count;

  /* The actions that `step` accepts, without `init`. */
  const char *const *known_actions;
  size_t known_action_count;

  /*
   * Starts a trace: creates a new implementation, in the state that `init` of
   * the specification describes, and returns it. Nothing may remain from an
   * earlier trace. NULL is a failure.
   */
  void *(*init)(qc_context *context, void *user_data);

  /* Executes one of the known actions. */
  void (*step)(qc_context *context, void *instance, const char *action);

  /* Puts the observable state into `state`, with one qc_put_field() for each field. */
  void (*project)(qc_context *context, void *instance, qc_value *state);

  /* Optional. Releases what `init` returned. Runs once for each instance. */
  void (*close)(qc_context *context, void *instance);

  /* Optional. Passed to `init`. */
  void *user_data;
} qc_driver;

/*
 * Answers the requests of the core until it sends `shutdown`. Call this first
 * in main(), and return its result from main(). From this call on, standard
 * output goes to standard error, and standard input is empty.
 */
int qc_run(const qc_driver *driver);

/* Reports a failure, with the format of printf(). Only the first one counts. */
void qc_fail(qc_context *context, const char *format, ...) QC_PRINTF(2, 3);

/* Whether a failure was reported in this request. */
bool qc_failed(const qc_context *context);

/* --- Picks, in `init` and `step` ------------------------------------------ */

/* The value of a pick. It is a failure if the pick is absent or `None`. */
const qc_value *qc_pick(qc_context *context, const char *name);

/* The same for a pick that the action does not always use: NULL for `None`. */
const qc_value *qc_pick_optional(qc_context *context, const char *name);

/* --- Reading. It is a failure if the value has another kind or is NULL. --- */

qc_kind qc_value_kind(qc_context *context, const qc_value *value);
bool qc_as_boolean(qc_context *context, const qc_value *value);

/* A string without a zero byte inside. Otherwise it is a failure. */
const char *qc_as_string(qc_context *context, const qc_value *value);

/* Any string, in UTF-8. `length` does not count the zero byte at the end. */
const char *qc_as_bytes(qc_context *context, const qc_value *value, size_t *length);

/* An integer of any size, as an optional `-` and digits without leading zeros. */
const char *qc_as_decimal(qc_context *context, const qc_value *value);

/*
 * An integer that fits the type. Otherwise it is a failure, the result is
 * false, and `*out` is 0. Nothing is cut off.
 */
bool qc_as_int8(qc_context *context, const qc_value *value, int8_t *out);
bool qc_as_int16(qc_context *context, const qc_value *value, int16_t *out);
bool qc_as_int32(qc_context *context, const qc_value *value, int32_t *out);
bool qc_as_int64(qc_context *context, const qc_value *value, int64_t *out);
bool qc_as_uint8(qc_context *context, const qc_value *value, uint8_t *out);
bool qc_as_uint16(qc_context *context, const qc_value *value, uint16_t *out);
bool qc_as_uint32(qc_context *context, const qc_value *value, uint32_t *out);
bool qc_as_uint64(qc_context *context, const qc_value *value, uint64_t *out);

/*
 * The number of elements of a QC_TUPLE, QC_LIST, or QC_SET, of entries of a
 * QC_MAP, or of fields of a QC_RECORD. `kind` is the kind that the driver
 * expects.
 */
size_t qc_count(qc_context *context, const qc_value *value, qc_kind kind);

/*
 * The element at `index`, or the value of the entry or field at `index`. A
 * tuple and a list keep their order. The others are sorted.
 */
const qc_value *qc_item(qc_context *context, const qc_value *value, size_t index);

/* The key of the map entry at `index`. */
const qc_value *qc_key(qc_context *context, const qc_value *map, size_t index);

const qc_value *qc_field(qc_context *context, const qc_value *record, const char *name);

/* A variant of a sum type. The payload of a variant without one is `()`. */
const char *qc_variant_tag(qc_context *context, const qc_value *variant);
const qc_value *qc_variant_payload(qc_context *context, const qc_value *variant);

/* --- Creating ------------------------------------------------------------- */

const qc_value *qc_integer(qc_context *context, int64_t value);
const qc_value *qc_unsigned(qc_context *context, uint64_t value);

/* `digits` is an optional `-` and digits without leading zeros. Zero is "0". */
const qc_value *qc_decimal(qc_context *context, const char *digits);

const qc_value *qc_boolean(qc_context *context, bool value);

/* Strings must be valid UTF-8. */
const qc_value *qc_string(qc_context *context, const char *text);
const qc_value *qc_bytes(qc_context *context, const char *bytes, size_t length);

/* `payload` can be NULL, for a variant without one. */
const qc_value *qc_variant(qc_context *context, const char *tag, const qc_value *payload);

/* Empty collections, to be filled before they become part of another value. */
qc_value *qc_tuple(qc_context *context);
qc_value *qc_list(qc_context *context);
qc_value *qc_set(qc_context *context);
qc_value *qc_map(qc_context *context);
qc_value *qc_record(qc_context *context);

/* Adds an element to a tuple, a list, or a set. A set must not have it yet. */
void qc_add(qc_context *context, qc_value *collection, const qc_value *element);

/* Adds an entry to a map, which must not have the key yet. */
void qc_put(qc_context *context, qc_value *map, const qc_value *key, const qc_value *value);

/* Adds a field to a record or to the state, which must not have it yet. */
void qc_put_field(qc_context *context, qc_value *record, const char *name, const qc_value *value);

#ifdef __cplusplus
}
#endif

#endif
