/* SPDX-License-Identifier: Apache-2.0 OR MIT */
#include "internal.h"

#include <string.h>

typedef struct parser {
  qc_context *context;
  const char *start;
  const char *next;
  const char *end;
  int depth;
} parser;

static const qc_json *parse_value(parser *p);

/* Always returns NULL, so that the caller can return the result. */
static void *malformed(parser *p, const char *problem) {
  qc_fail(p->context, "malformed JSON at byte %zu: %s", (size_t)(p->next - p->start), problem);
  return NULL;
}

/* The byte at the position, or -1 at the end. */
static int peek(const parser *p) {
  return p->next < p->end ? (unsigned char)*p->next : -1;
}

static void skip_whitespace(parser *p) {
  while (peek(p) == ' ' || peek(p) == '\t' || peek(p) == '\r' || peek(p) == '\n') {
    p->next++;
  }
}

static bool skip(parser *p, char expected) {
  skip_whitespace(p);
  if (peek(p) != expected) {
    return false;
  }
  p->next++;
  return true;
}

static bool is_digit(int c) {
  return c >= '0' && c <= '9';
}

static qc_json *new_json(parser *p, qc_json_kind kind) {
  qc_json *json = qc_allocate(p->context, 1, sizeof(qc_json));
  json->kind = kind;
  return json;
}

static const qc_json *parse_literal(parser *p, const char *word, qc_json_kind kind, bool boolean) {
  size_t length = strlen(word);
  if ((size_t)(p->end - p->next) < length || memcmp(p->next, word, length) != 0) {
    return malformed(p, "not a JSON value");
  }
  p->next += length;
  qc_json *json = new_json(p, kind);
  json->boolean = boolean;
  return json;
}

static bool skip_digits(parser *p) {
  if (!is_digit(peek(p))) {
    return false;
  }
  while (is_digit(peek(p))) {
    p->next++;
  }
  return true;
}

static const qc_json *parse_number(parser *p) {
  const char *start = p->next;
  if (peek(p) == '-') {
    p->next++;
  }
  if (peek(p) == '0') {
    p->next++;
  } else if (!skip_digits(p)) {
    return malformed(p, "not a JSON value");
  }
  if (peek(p) == '.') {
    p->next++;
    if (!skip_digits(p)) {
      return malformed(p, "a digit is missing");
    }
  }
  if (peek(p) == 'e' || peek(p) == 'E') {
    p->next++;
    if (peek(p) == '+' || peek(p) == '-') {
      p->next++;
    }
    if (!skip_digits(p)) {
      return malformed(p, "a digit is missing");
    }
  }
  qc_json *json = new_json(p, QC_JSON_NUMBER);
  json->text = qc_copy(p->context, start, (size_t)(p->next - start));
  return json;
}

/* Reads four hexadecimal digits. Returns -1 if they are not there. */
static long parse_hex(parser *p) {
  long unit = 0;
  for (int i = 0; i < 4; i++) {
    int c = peek(p);
    if (is_digit(c)) {
      unit = unit * 16 + (c - '0');
    } else if (c >= 'a' && c <= 'f') {
      unit = unit * 16 + (c - 'a' + 10);
    } else if (c >= 'A' && c <= 'F') {
      unit = unit * 16 + (c - 'A' + 10);
    } else {
      return -1;
    }
    p->next++;
  }
  return unit;
}

static bool is_high_surrogate(long unit) {
  return unit >= 0xD800 && unit <= 0xDBFF;
}

static bool is_low_surrogate(long unit) {
  return unit >= 0xDC00 && unit <= 0xDFFF;
}

/* Reads the part of a \u escape after the `u`, with both halves of a surrogate pair. */
static char *parse_unicode_escape(parser *p, char *out) {
  long character = parse_hex(p);
  if (character < 0) {
    return malformed(p, "a \\u escape needs four hexadecimal digits");
  }
  if (is_high_surrogate(character) && p->end - p->next >= 2 && memcmp(p->next, "\\u", 2) == 0) {
    p->next += 2;
    long low = parse_hex(p);
    if (!is_low_surrogate(low)) {
      return malformed(p, "half of a surrogate pair");
    }
    character = 0x10000 + (character - 0xD800) * 0x400 + (low - 0xDC00);
  } else if (is_high_surrogate(character) || is_low_surrogate(character)) {
    return malformed(p, "half of a surrogate pair");
  }
  if (character < 0x80) {
    *out++ = (char)character;
  } else if (character < 0x800) {
    *out++ = (char)(0xC0 | (character >> 6));
    *out++ = (char)(0x80 | (character & 0x3F));
  } else if (character < 0x10000) {
    *out++ = (char)(0xE0 | (character >> 12));
    *out++ = (char)(0x80 | ((character >> 6) & 0x3F));
    *out++ = (char)(0x80 | (character & 0x3F));
  } else {
    *out++ = (char)(0xF0 | (character >> 18));
    *out++ = (char)(0x80 | ((character >> 12) & 0x3F));
    *out++ = (char)(0x80 | ((character >> 6) & 0x3F));
    *out++ = (char)(0x80 | (character & 0x3F));
  }
  return out;
}

static char *parse_escape(parser *p, char *out) {
  static const char letters[] = "\"\\/bfnrt";
  static const char meanings[] = "\"\\/\b\f\n\r\t";
  int letter = peek(p);
  p->next += letter >= 0;
  if (letter == 'u') {
    return parse_unicode_escape(p, out);
  }
  const char *found = letter > 0 ? strchr(letters, letter) : NULL;
  if (found == NULL) {
    return malformed(p, "an unknown escape");
  }
  *out++ = meanings[found - letters];
  return out;
}

static bool parse_text(parser *p, qc_text *text) {
  if (!skip(p, '"')) {
    malformed(p, "a string is missing");
    return false;
  }
  /* An escape is never shorter than what it stands for. */
  const char *close = p->next;
  while (close < p->end && *close != '"') {
    close += *close == '\\' && close + 1 < p->end ? 2 : 1;
  }
  char *bytes = qc_allocate(p->context, (size_t)(close - p->next) + 1, 1);
  char *out = bytes;
  while (peek(p) != '"') {
    int c = peek(p);
    if (c < 0) {
      malformed(p, "a string does not end");
      return false;
    }
    if (c < ' ') {
      malformed(p, "a control character in a string");
      return false;
    }
    p->next++;
    if (c != '\\') {
      *out++ = (char)c;
    } else if ((out = parse_escape(p, out)) == NULL) {
      return false;
    }
  }
  p->next++;
  *text = (qc_text){bytes, (size_t)(out - bytes)};
  return true;
}

static const qc_json *parse_string(parser *p) {
  qc_json *json = new_json(p, QC_JSON_STRING);
  return parse_text(p, &json->text) ? json : NULL;
}

static bool has_name(const qc_json *object, qc_text name) {
  for (size_t i = 0; i < object->count; i++) {
    if (qc_compare_text(object->names[i], name) == 0) {
      return true;
    }
  }
  return false;
}

static bool parse_name(parser *p, qc_json *object, size_t *capacity) {
  qc_text name;
  if (!parse_text(p, &name)) {
    return false;
  }
  if (has_name(object, name)) {
    malformed(p, "a repeated key");
    return false;
  }
  if (!skip(p, ':')) {
    malformed(p, "expected `:`");
    return false;
  }
  object->names = qc_grow(p->context, object->names, object->count, capacity, sizeof(qc_text));
  object->names[object->count] = name;
  return true;
}

/* Reads an array or an object. */
static const qc_json *parse_container(parser *p, qc_json_kind kind, char close) {
  if (p->depth == QC_MAX_DEPTH) {
    return malformed(p, "more than 127 nested arrays and objects");
  }
  p->depth++;
  p->next++;
  qc_json *json = new_json(p, kind);
  size_t name_capacity = 0;
  if (!skip(p, close)) {
    do {
      if (kind == QC_JSON_OBJECT && !parse_name(p, json, &name_capacity)) {
        return NULL;
      }
      const qc_json *item = parse_value(p);
      if (item == NULL) {
        return NULL;
      }
      json->items = qc_grow(p->context, json->items, json->count, &json->capacity, sizeof(qc_json *));
      json->items[json->count++] = item;
    } while (skip(p, ','));
    if (!skip(p, close)) {
      return malformed(p, "an array or an object does not end");
    }
  }
  p->depth--;
  return json;
}

static const qc_json *parse_value(parser *p) {
  skip_whitespace(p);
  switch (peek(p)) {
    case '{': return parse_container(p, QC_JSON_OBJECT, '}');
    case '[': return parse_container(p, QC_JSON_ARRAY, ']');
    case '"': return parse_string(p);
    case 't': return parse_literal(p, "true", QC_JSON_BOOLEAN, true);
    case 'f': return parse_literal(p, "false", QC_JSON_BOOLEAN, false);
    case 'n': return parse_literal(p, "null", QC_JSON_NULL, false);
    default: return parse_number(p);
  }
}

const qc_json *qc_json_parse(qc_context *context, const char *bytes, size_t length) {
  if (!qc_is_utf8(bytes, length)) {
    qc_fail(context, "a message must be valid UTF-8");
    return NULL;
  }
  parser p = {context, bytes, bytes, bytes + length, 0};
  const qc_json *json = parse_value(&p);
  if (json == NULL) {
    return NULL;
  }
  skip_whitespace(&p);
  return p.next == p.end ? json : malformed(&p, "text after the JSON value");
}

const qc_json *qc_json_member(const qc_json *object, const char *name) {
  qc_text wanted = qc_text_of(name);
  for (size_t i = 0; i < object->count; i++) {
    if (qc_compare_text(object->names[i], wanted) == 0) {
      return object->items[i];
    }
  }
  return NULL;
}

static void write_byte(qc_context *context, qc_output *output, char byte) {
  output->bytes = qc_grow(context, output->bytes, output->length, &output->capacity, 1);
  output->bytes[output->length++] = byte;
}

void qc_write(qc_context *context, qc_output *output, const char *json) {
  for (; *json != '\0'; json++) {
    write_byte(context, output, *json);
  }
}

void qc_write_string(qc_context *context, qc_output *output, qc_text text) {
  write_byte(context, output, '"');
  for (size_t i = 0; i < text.length; i++) {
    unsigned char c = (unsigned char)text.bytes[i];
    if (c < ' ') {
      char escape[7];
      snprintf(escape, sizeof escape, "\\u%04x", c);
      qc_write(context, output, escape);
    } else {
      if (c == '"' || c == '\\') {
        write_byte(context, output, '\\');
      }
      write_byte(context, output, (char)c);
    }
  }
  write_byte(context, output, '"');
}
