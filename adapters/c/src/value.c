/* SPDX-License-Identifier: Apache-2.0 OR MIT */
#include "internal.h"

#include <inttypes.h>
#include <string.h>

static const char *const KIND_NAMES[] = {
    "an integer", "a boolean", "a string", "a tuple", "a list", "a set", "a map", "a record", "a variant"};

/* The arrays and objects of an empty value. Each entry of a map has one more. */
static const int OWN_DEPTH[] = {1, 0, 0, 2, 1, 2, 2, 1, 1};

/* --- Integers in decimal ---------------------------------------------------- */

static bool is_decimal(qc_text text) {
  size_t sign = text.length > 0 && text.bytes[0] == '-';
  size_t digits = text.length - sign;
  if (digits == 0 || (text.bytes[sign] == '0' && text.length > 1)) {
    return false;
  }
  for (size_t i = sign; i < text.length; i++) {
    if (text.bytes[i] < '0' || text.bytes[i] > '9') {
      return false;
    }
  }
  return true;
}

static int compare_decimals(qc_text a, qc_text b) {
  bool a_negative = a.bytes[0] == '-';
  bool b_negative = b.bytes[0] == '-';
  if (a_negative != b_negative) {
    return a_negative ? -1 : 1;
  }
  int order = a.length != b.length ? (a.length > b.length ? 1 : -1) : qc_compare_text(a, b);
  return a_negative ? -order : order;
}

/* --- Order ------------------------------------------------------------------ */

int qc_compare(const qc_value *a, const qc_value *b) {
  if (a->kind != b->kind) {
    return a->kind > b->kind ? 1 : -1;
  }
  int order = 0;
  switch (a->kind) {
    case QC_INTEGER: return compare_decimals(a->text, b->text);
    case QC_BOOLEAN: return (int)a->boolean - (int)b->boolean;
    case QC_STRING: return qc_compare_text(a->text, b->text);
    case QC_VARIANT: order = qc_compare_text(a->text, b->text); break;
    default: break;
  }
  for (size_t i = 0; order == 0 && i < a->count && i < b->count; i++) {
    if (a->keys != NULL) {
      order = qc_compare(a->keys[i], b->keys[i]);
    }
    if (order == 0) {
      order = qc_compare(a->items[i], b->items[i]);
    }
  }
  return order != 0 ? order : (a->count > b->count) - (a->count < b->count);
}

/* Finds the position of `wanted` in a sorted array, or the position where it belongs. */
static bool find(const qc_value *const *sorted, size_t count, const qc_value *wanted, size_t *position) {
  size_t low = 0;
  size_t high = count;
  while (low < high) {
    size_t middle = low + (high - low) / 2;
    int order = qc_compare(sorted[middle], wanted);
    if (order == 0) {
      *position = middle;
      return true;
    }
    if (order < 0) {
      low = middle + 1;
    } else {
      high = middle;
    }
  }
  *position = low;
  return false;
}

/* --- Creating --------------------------------------------------------------- */

static qc_value *new_value(qc_context *context, qc_kind kind) {
  qc_value *value = qc_allocate(context, 1, sizeof(qc_value));
  value->kind = kind;
  value->depth = OWN_DEPTH[kind];
  return value;
}

static const qc_value *new_integer(qc_context *context, qc_text digits) {
  if (!is_decimal(digits)) {
    qc_fail(context, "not a decimal integer: \"%s\"", digits.bytes);
    return NULL;
  }
  qc_value *value = new_value(context, QC_INTEGER);
  value->text = qc_copy(context, digits.bytes, digits.length);
  return value;
}

const qc_value *qc_decimal(qc_context *context, const char *digits) {
  if (digits == NULL) {
    qc_fail(context, "the digits of an integer are NULL");
    return NULL;
  }
  return new_integer(context, qc_text_of(digits));
}

const qc_value *qc_integer(qc_context *context, int64_t value) {
  char digits[24];
  snprintf(digits, sizeof digits, "%" PRId64, value);
  return qc_decimal(context, digits);
}

const qc_value *qc_unsigned(qc_context *context, uint64_t value) {
  char digits[24];
  snprintf(digits, sizeof digits, "%" PRIu64, value);
  return qc_decimal(context, digits);
}

const qc_value *qc_boolean(qc_context *context, bool boolean) {
  qc_value *value = new_value(context, QC_BOOLEAN);
  value->boolean = boolean;
  return value;
}

const qc_value *qc_bytes(qc_context *context, const char *bytes, size_t length) {
  if (bytes == NULL) {
    qc_fail(context, "a string is NULL");
    return NULL;
  }
  if (!qc_is_utf8(bytes, length)) {
    qc_fail(context, "a string is not valid UTF-8");
    return NULL;
  }
  qc_value *value = new_value(context, QC_STRING);
  value->text = qc_copy(context, bytes, length);
  return value;
}

const qc_value *qc_string(qc_context *context, const char *text) {
  return qc_bytes(context, text, text == NULL ? 0 : strlen(text));
}

qc_value *qc_tuple(qc_context *context) {
  return new_value(context, QC_TUPLE);
}

qc_value *qc_list(qc_context *context) {
  return new_value(context, QC_LIST);
}

qc_value *qc_set(qc_context *context) {
  return new_value(context, QC_SET);
}

qc_value *qc_map(qc_context *context) {
  return new_value(context, QC_MAP);
}

qc_value *qc_record(qc_context *context) {
  return new_value(context, QC_RECORD);
}

/* A record with exactly the fields `tag`, a string, and `value` is encoded like a variant. */
static bool looks_like_variant(const qc_value *value) {
  return value->kind == QC_RECORD && value->count == 2 && qc_compare_text(value->keys[0]->text, qc_text_of("tag")) == 0
         && value->items[0]->kind == QC_STRING && qc_compare_text(value->keys[1]->text, qc_text_of("value")) == 0;
}

/* Puts `item`, and `key` if there is one, at a position in the collection. */
static void insert(
    qc_context *context, qc_value *collection, size_t position, const qc_value *key, const qc_value *item) {
  if (item == collection || key == collection) {
    qc_fail(context, "a collection cannot contain itself");
    return;
  }
  if (looks_like_variant(item) || (key != NULL && looks_like_variant(key))) {
    qc_fail(context, "a record with only the fields tag, a string, and value looks like a variant");
    return;
  }
  int own_depth = OWN_DEPTH[collection->kind] + (collection->kind == QC_MAP);
  int inner_depth = key != NULL && key->depth > item->depth ? key->depth : item->depth;
  if (own_depth + inner_depth > QC_MAX_DEPTH) {
    qc_fail(context, "a value has more than %d nested arrays and objects", QC_MAX_DEPTH);
    return;
  }
  if (own_depth + inner_depth > collection->depth) {
    collection->depth = own_depth + inner_depth;
  }
  size_t after = collection->count - position;
  size_t capacity = collection->capacity;
  collection->items = qc_grow(context, collection->items, collection->count, &capacity, sizeof(qc_value *));
  memmove(collection->items + position + 1, collection->items + position, after * sizeof(qc_value *));
  collection->items[position] = item;
  if (key != NULL) {
    capacity = collection->capacity;
    collection->keys = qc_grow(context, collection->keys, collection->count, &capacity, sizeof(qc_value *));
    memmove(collection->keys + position + 1, collection->keys + position, after * sizeof(qc_value *));
    collection->keys[position] = key;
    /* The library allocates every value, so none of them is really constant. */
    ((qc_value *)key)->frozen = true;
  }
  collection->capacity = capacity;
  collection->count++;
  ((qc_value *)item)->frozen = true;
}

/* A value that cannot change again keeps sets sorted and makes a cycle impossible. */
static bool can_change(qc_context *context, const qc_value *collection) {
  if (collection == NULL) {
    qc_fail(context, "the collection is NULL");
    return false;
  }
  if (collection->frozen) {
    qc_fail(context, "%s that is part of another value cannot change", KIND_NAMES[collection->kind]);
    return false;
  }
  return true;
}

void qc_add(qc_context *context, qc_value *collection, const qc_value *element) {
  if (!can_change(context, collection)) {
    return;
  }
  if (element == NULL) {
    qc_fail(context, "an element is NULL");
    return;
  }
  size_t position = collection->count;
  if (collection->kind == QC_SET) {
    if (find(collection->items, collection->count, element, &position)) {
      qc_fail(context, "a set has an element twice");
      return;
    }
  } else if (collection->kind != QC_TUPLE && collection->kind != QC_LIST) {
    qc_fail(context, "cannot add an element to %s", KIND_NAMES[collection->kind]);
    return;
  }
  insert(context, collection, position, NULL, element);
}

void qc_put(qc_context *context, qc_value *map, const qc_value *key, const qc_value *value) {
  if (!can_change(context, map)) {
    return;
  }
  if (map->kind != QC_MAP) {
    qc_fail(context, "cannot put an entry into %s", KIND_NAMES[map->kind]);
    return;
  }
  if (key == NULL || value == NULL) {
    qc_fail(context, "the %s of a map entry is NULL", key == NULL ? "key" : "value");
    return;
  }
  size_t position;
  if (find(map->keys, map->count, key, &position)) {
    qc_fail(context, "a map has a key twice");
    return;
  }
  insert(context, map, position, key, value);
}

static void put_field(qc_context *context, qc_value *record, qc_text name, const qc_value *value) {
  if (!can_change(context, record)) {
    return;
  }
  if (record->kind != QC_RECORD) {
    qc_fail(context, "cannot put a field into %s", KIND_NAMES[record->kind]);
    return;
  }
  if (value == NULL) {
    qc_fail(context, "the value of %s is NULL", name.bytes);
    return;
  }
  if (name.length > 0 && name.bytes[0] == '#') {
    qc_fail(context, "the name %s starts with #", name.bytes);
    return;
  }
  const qc_value *key = qc_bytes(context, name.bytes, name.length);
  size_t position;
  if (key == NULL) {
    return;
  }
  if (find(record->keys, record->count, key, &position)) {
    qc_fail(context, "the name %s occurs twice", name.bytes);
    return;
  }
  insert(context, record, position, key, value);
}

void qc_put_field(qc_context *context, qc_value *record, const char *name, const qc_value *value) {
  if (name == NULL) {
    qc_fail(context, "the name of a field is NULL");
    return;
  }
  put_field(context, record, qc_text_of(name), value);
}

static const qc_value *new_variant(qc_context *context, qc_text tag, const qc_value *payload) {
  if (!qc_is_utf8(tag.bytes, tag.length)) {
    qc_fail(context, "a tag is not valid UTF-8");
    return NULL;
  }
  qc_value *value = new_value(context, QC_VARIANT);
  value->text = qc_copy(context, tag.bytes, tag.length);
  insert(context, value, 0, NULL, payload);
  return value->count == 1 ? value : NULL;
}

const qc_value *qc_variant(qc_context *context, const char *tag, const qc_value *payload) {
  if (tag == NULL) {
    qc_fail(context, "a tag is NULL");
    return NULL;
  }
  /* NULL after a failure is the result of that failure, which is already reported. */
  return new_variant(context, qc_text_of(tag), payload == NULL ? qc_tuple(context) : payload);
}

/* --- Reading ---------------------------------------------------------------- */

static bool expect(qc_context *context, const qc_value *value, qc_kind kind) {
  if (value == NULL) {
    qc_fail(context, "expected %s, but there is no value", KIND_NAMES[kind]);
    return false;
  }
  if (value->kind != kind) {
    qc_fail(context, "expected %s, but got %s", KIND_NAMES[kind], KIND_NAMES[value->kind]);
    return false;
  }
  return true;
}

qc_kind qc_value_kind(qc_context *context, const qc_value *value) {
  if (value == NULL) {
    qc_fail(context, "there is no value");
    return QC_TUPLE;
  }
  return value->kind;
}

bool qc_as_boolean(qc_context *context, const qc_value *value) {
  return expect(context, value, QC_BOOLEAN) && value->boolean;
}

const char *qc_as_bytes(qc_context *context, const qc_value *value, size_t *length) {
  bool is_string = expect(context, value, QC_STRING);
  *length = is_string ? value->text.length : 0;
  return is_string ? value->text.bytes : "";
}

/* Returns "" for a text that C code would cut off at a zero byte. */
static const char *without_zero_byte(qc_context *context, qc_text text) {
  if (strlen(text.bytes) != text.length) {
    qc_fail(context, "a string contains a zero byte");
    return "";
  }
  return text.bytes;
}

const char *qc_as_string(qc_context *context, const qc_value *value) {
  return expect(context, value, QC_STRING) ? without_zero_byte(context, value->text) : "";
}

const char *qc_as_decimal(qc_context *context, const qc_value *value) {
  return expect(context, value, QC_INTEGER) ? value->text.bytes : "";
}

/*
 * Reads an integer between -`below_zero` and `max` as a sign and a magnitude.
 * After a failure, the magnitude is 0.
 */
static bool narrow(
    qc_context *context, const qc_value *value, const char *type, uint64_t below_zero, uint64_t max, bool *negative,
    uint64_t *magnitude) {
  *negative = false;
  *magnitude = 0;
  if (!expect(context, value, QC_INTEGER)) {
    return false;
  }
  const char *digit = value->text.bytes;
  bool is_negative = *digit == '-';
  uint64_t limit = is_negative ? below_zero : max;
  uint64_t result = 0;
  for (digit += is_negative; *digit != '\0'; digit++) {
    uint64_t next = (uint64_t)(*digit - '0');
    if (next > limit || result > (limit - next) / 10) {
      qc_fail(context, "the integer %s does not fit in %s", value->text.bytes, type);
      return false;
    }
    result = result * 10 + next;
  }
  *negative = is_negative;
  *magnitude = result;
  return true;
}

static bool narrow_signed(
    qc_context *context, const qc_value *value, const char *type, uint64_t max, int64_t *out) {
  bool negative;
  uint64_t magnitude;
  bool fits = narrow(context, value, type, max + 1, max, &negative, &magnitude);
  /* The magnitude of INT64_MIN is not an int64_t. */
  *out = negative ? -(int64_t)(magnitude - 1) - 1 : (int64_t)magnitude;
  return fits;
}

static bool narrow_unsigned(
    qc_context *context, const qc_value *value, const char *type, uint64_t max, uint64_t *out) {
  bool negative;
  return narrow(context, value, type, 0, max, &negative, out);
}

#define DEFINE_NARROW(name, type, wide, narrow_wide, max)                                                              \
  bool name(qc_context *context, const qc_value *value, type *out) {                                                   \
    wide result;                                                                                                       \
    bool fits = narrow_wide(context, value, #type, max, &result);                                                      \
    *out = (type)result;                                                                                               \
    return fits;                                                                                                       \
  }

DEFINE_NARROW(qc_as_int8, int8_t, int64_t, narrow_signed, INT8_MAX)
DEFINE_NARROW(qc_as_int16, int16_t, int64_t, narrow_signed, INT16_MAX)
DEFINE_NARROW(qc_as_int32, int32_t, int64_t, narrow_signed, INT32_MAX)
DEFINE_NARROW(qc_as_int64, int64_t, int64_t, narrow_signed, INT64_MAX)
DEFINE_NARROW(qc_as_uint8, uint8_t, uint64_t, narrow_unsigned, UINT8_MAX)
DEFINE_NARROW(qc_as_uint16, uint16_t, uint64_t, narrow_unsigned, UINT16_MAX)
DEFINE_NARROW(qc_as_uint32, uint32_t, uint64_t, narrow_unsigned, UINT32_MAX)
DEFINE_NARROW(qc_as_uint64, uint64_t, uint64_t, narrow_unsigned, UINT64_MAX)

size_t qc_count(qc_context *context, const qc_value *value, qc_kind kind) {
  if (kind < QC_TUPLE || kind > QC_RECORD) {
    qc_fail(context, "only a collection has a count");
    return 0;
  }
  return expect(context, value, kind) ? value->count : 0;
}

const qc_value *qc_item(qc_context *context, const qc_value *value, size_t index) {
  if (value == NULL || value->kind < QC_TUPLE || value->kind > QC_RECORD) {
    qc_fail(context, "expected a collection, but got %s", value == NULL ? "no value" : KIND_NAMES[value->kind]);
    return NULL;
  }
  if (index >= value->count) {
    qc_fail(context, "%s with %zu items has no item %zu", KIND_NAMES[value->kind], value->count, index);
    return NULL;
  }
  return value->items[index];
}

const qc_value *qc_key(qc_context *context, const qc_value *map, size_t index) {
  if (!expect(context, map, QC_MAP)) {
    return NULL;
  }
  if (index >= map->count) {
    qc_fail(context, "a map with %zu entries has no entry %zu", map->count, index);
    return NULL;
  }
  return map->keys[index];
}

static const qc_value *lookup(const qc_value *record, const char *name) {
  size_t position;
  const qc_value key = {.kind = QC_STRING, .text = qc_text_of(name)};
  return find(record->keys, record->count, &key, &position) ? record->items[position] : NULL;
}

const qc_value *qc_field(qc_context *context, const qc_value *record, const char *name) {
  if (!expect(context, record, QC_RECORD)) {
    return NULL;
  }
  const qc_value *value = lookup(record, name);
  if (value == NULL) {
    qc_fail(context, "a record has no field %s", name);
  }
  return value;
}

const char *qc_variant_tag(qc_context *context, const qc_value *variant) {
  return expect(context, variant, QC_VARIANT) ? without_zero_byte(context, variant->text) : "";
}

const qc_value *qc_variant_payload(qc_context *context, const qc_value *variant) {
  return expect(context, variant, QC_VARIANT) ? variant->items[0] : NULL;
}

const qc_value *qc_pick_optional(qc_context *context, const char *name) {
  const qc_value *option = context->picks == NULL ? NULL : lookup(context->picks, name);
  if (option == NULL) {
    qc_fail(context, "there is no pick %s", name);
    return NULL;
  }
  return strcmp(option->text.bytes, "Some") == 0 ? option->items[0] : NULL;
}

const qc_value *qc_pick(qc_context *context, const char *name) {
  const qc_value *value = qc_pick_optional(context, name);
  if (value == NULL) {
    qc_fail(context, "pick %s is None", name);
  }
  return value;
}

/* --- Decoding --------------------------------------------------------------- */

/* Adds the elements of an array. Returns NULL after a failure. */
static const qc_value *decode_elements(qc_context *context, qc_value *collection, const qc_json *array) {
  if (array->kind != QC_JSON_ARRAY) {
    qc_fail(context, "the elements of %s must be an array", KIND_NAMES[collection->kind]);
    return NULL;
  }
  for (size_t i = 0; i < array->count && !qc_failed(context); i++) {
    qc_add(context, collection, qc_decode(context, array->items[i]));
  }
  return qc_failed(context) ? NULL : collection;
}

static const qc_value *decode_map(qc_context *context, const qc_json *array) {
  if (array->kind != QC_JSON_ARRAY) {
    qc_fail(context, "the entries of a map must be an array");
    return NULL;
  }
  qc_value *map = qc_map(context);
  for (size_t i = 0; i < array->count && !qc_failed(context); i++) {
    const qc_json *entry = array->items[i];
    if (entry->kind != QC_JSON_ARRAY || entry->count != 2) {
      qc_fail(context, "an entry of a map must be an array of a key and a value");
      return NULL;
    }
    const qc_value *key = qc_decode(context, entry->items[0]);
    qc_put(context, map, key, qc_decode(context, entry->items[1]));
  }
  return qc_failed(context) ? NULL : map;
}

static const qc_value *decode_fields(qc_context *context, qc_value *record, const qc_json *object) {
  for (size_t i = 0; i < object->count && !qc_failed(context); i++) {
    put_field(context, record, object->names[i], qc_decode(context, object->items[i]));
  }
  return qc_failed(context) ? NULL : record;
}

static const qc_value *decode_object(qc_context *context, const qc_json *object) {
  const qc_json *tag = qc_json_member(object, "tag");
  const qc_json *payload = qc_json_member(object, "value");
  if (object->count == 2 && tag != NULL && tag->kind == QC_JSON_STRING && payload != NULL) {
    const qc_value *value = qc_decode(context, payload);
    return value == NULL ? NULL : new_variant(context, tag->text, value);
  }
  bool is_tagged = false;
  for (size_t i = 0; i < object->count; i++) {
    is_tagged = is_tagged || (object->names[i].length > 0 && object->names[i].bytes[0] == '#');
  }
  if (!is_tagged) {
    return decode_fields(context, qc_record(context), object);
  }
  if (object->count != 1) {
    qc_fail(context, "a key that starts with # must be the only key");
    return NULL;
  }
  const qc_text form = object->names[0];
  const qc_json *content = object->items[0];
  if (qc_compare_text(form, qc_text_of("#bigint")) == 0) {
    if (content->kind != QC_JSON_STRING) {
      qc_fail(context, "the digits of an integer must be a string");
      return NULL;
    }
    return new_integer(context, content->text);
  }
  if (qc_compare_text(form, qc_text_of("#tup")) == 0) {
    return decode_elements(context, qc_tuple(context), content);
  }
  if (qc_compare_text(form, qc_text_of("#set")) == 0) {
    return decode_elements(context, qc_set(context), content);
  }
  if (qc_compare_text(form, qc_text_of("#map")) == 0) {
    return decode_map(context, content);
  }
  qc_fail(context, "the key %s is not known", form.bytes);
  return NULL;
}

const qc_value *qc_decode(qc_context *context, const qc_json *json) {
  switch (json->kind) {
    case QC_JSON_BOOLEAN: return qc_boolean(context, json->boolean);
    case QC_JSON_STRING: return qc_bytes(context, json->text.bytes, json->text.length);
    case QC_JSON_ARRAY: return decode_elements(context, qc_list(context), json);
    case QC_JSON_OBJECT: return decode_object(context, json);
    default: break;
  }
  qc_fail(context, "%s is not a Quint value", json->kind == QC_JSON_NULL ? "null" : "a JSON number");
  return NULL;
}

static bool is_option(const qc_value *value) {
  if (value->kind != QC_VARIANT) {
    return false;
  }
  const qc_value *payload = value->items[0];
  return qc_compare_text(value->text, qc_text_of("Some")) == 0
         || (qc_compare_text(value->text, qc_text_of("None")) == 0 && payload->kind == QC_TUPLE && payload->count == 0);
}

const qc_value *qc_decode_picks(qc_context *context, const qc_json *json) {
  if (json->kind != QC_JSON_OBJECT) {
    qc_fail(context, "picks must be an object");
    return NULL;
  }
  const qc_value *picks = decode_fields(context, qc_record(context), json);
  for (size_t i = 0; picks != NULL && i < picks->count; i++) {
    if (!is_option(picks->items[i])) {
      qc_fail(context, "pick %s is neither Some nor None", picks->keys[i]->text.bytes);
      return NULL;
    }
  }
  return picks;
}

/* --- Encoding --------------------------------------------------------------- */

static void encode_items(qc_context *context, qc_output *output, const qc_value *value) {
  qc_write(context, output, "[");
  for (size_t i = 0; i < value->count; i++) {
    qc_write(context, output, i > 0 ? ", " : "");
    if (value->kind == QC_MAP) {
      qc_write(context, output, "[");
      qc_encode(context, output, value->keys[i]);
      qc_write(context, output, ", ");
    }
    qc_encode(context, output, value->items[i]);
    qc_write(context, output, value->kind == QC_MAP ? "]" : "");
  }
  qc_write(context, output, "]");
}

static void encode_form(qc_context *context, qc_output *output, const char *form, const qc_value *value) {
  qc_write(context, output, "{\"");
  qc_write(context, output, form);
  qc_write(context, output, "\": ");
  if (value->kind == QC_INTEGER) {
    qc_write_string(context, output, value->text);
  } else {
    encode_items(context, output, value);
  }
  qc_write(context, output, "}");
}

void qc_encode(qc_context *context, qc_output *output, const qc_value *value) {
  switch (value->kind) {
    case QC_INTEGER: encode_form(context, output, "#bigint", value); break;
    case QC_BOOLEAN: qc_write(context, output, value->boolean ? "true" : "false"); break;
    case QC_STRING: qc_write_string(context, output, value->text); break;
    case QC_TUPLE: encode_form(context, output, "#tup", value); break;
    case QC_LIST: encode_items(context, output, value); break;
    case QC_SET: encode_form(context, output, "#set", value); break;
    case QC_MAP: encode_form(context, output, "#map", value); break;
    case QC_RECORD:
      qc_write(context, output, "{");
      for (size_t i = 0; i < value->count; i++) {
        qc_write(context, output, i > 0 ? ", " : "");
        qc_write_string(context, output, value->keys[i]->text);
        qc_write(context, output, ": ");
        qc_encode(context, output, value->items[i]);
      }
      qc_write(context, output, "}");
      break;
    case QC_VARIANT:
      qc_write(context, output, "{\"tag\": ");
      qc_write_string(context, output, value->text);
      qc_write(context, output, ", \"value\": ");
      qc_encode(context, output, value->items[0]);
      qc_write(context, output, "}");
      break;
  }
}
