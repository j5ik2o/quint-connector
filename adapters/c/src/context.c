/* SPDX-License-Identifier: Apache-2.0 OR MIT */
#include "internal.h"

#include <stdarg.h>
#include <stdlib.h>
#include <string.h>

/* The C library of MSVC has no max_align_t. */
typedef union alignment {
  long long integer;
  long double number;
  void *pointer;
} alignment;

typedef struct qc_allocation {
  struct qc_allocation *next;
  alignment memory[];
} qc_allocation;

void *qc_allocate(qc_context *context, size_t count, size_t size) {
  qc_allocation *allocation = NULL;
  if (count <= (SIZE_MAX - sizeof(qc_allocation)) / size) {
    allocation = calloc(1, sizeof(qc_allocation) + count * size);
  }
  if (allocation == NULL) {
    /* The core reports a driver that ends without a reply. */
    fputs("quint-connector: out of memory\n", stderr);
    _Exit(1);
  }
  allocation->next = context->allocations;
  context->allocations = allocation;
  return allocation->memory;
}

void *qc_grow(qc_context *context, void *array, size_t count, size_t *capacity, size_t size) {
  if (count < *capacity) {
    return array;
  }
  *capacity = count < 4 ? 8 : count * 2;
  void *grown = qc_allocate(context, *capacity, size);
  if (count > 0) {
    memcpy(grown, array, count * size);
  }
  return grown;
}

void qc_context_release(qc_context *context) {
  while (context->allocations != NULL) {
    qc_allocation *next = context->allocations->next;
    free(context->allocations);
    context->allocations = next;
  }
  *context = (qc_context){0};
}

qc_text qc_copy(qc_context *context, const char *bytes, size_t length) {
  char *copy = qc_allocate(context, length + 1, 1);
  if (length > 0) {
    memcpy(copy, bytes, length);
  }
  return (qc_text){copy, length};
}

qc_text qc_text_of(const char *string) {
  return (qc_text){string, strlen(string)};
}

int qc_compare_text(qc_text a, qc_text b) {
  size_t shorter = a.length < b.length ? a.length : b.length;
  int order = shorter > 0 ? memcmp(a.bytes, b.bytes, shorter) : 0;
  return order != 0 ? order : (a.length > b.length) - (a.length < b.length);
}

/* Returns the length of the first character, or 0 if it is not valid. */
static size_t utf8_character(const unsigned char *bytes, size_t length) {
  unsigned char first = bytes[0];
  if (first < 0x80) {
    return 1;
  }
  size_t size = first < 0xE0 ? 2 : first < 0xF0 ? 3 : 4;
  if (first < 0xC2 || first > 0xF4 || length < size) {
    return 0;
  }
  /* The second byte excludes long spellings, surrogates, and values above U+10FFFF. */
  unsigned char low = first == 0xE0 ? 0xA0 : first == 0xF0 ? 0x90 : 0x80;
  unsigned char high = first == 0xED ? 0x9F : first == 0xF4 ? 0x8F : 0xBF;
  if (bytes[1] < low || bytes[1] > high) {
    return 0;
  }
  for (size_t i = 2; i < size; i++) {
    if (bytes[i] < 0x80 || bytes[i] > 0xBF) {
      return 0;
    }
  }
  return size;
}

bool qc_is_utf8(const char *bytes, size_t length) {
  for (size_t position = 0; position < length;) {
    size_t size = utf8_character((const unsigned char *)bytes + position, length - position);
    if (size == 0) {
      return false;
    }
    position += size;
  }
  return true;
}

void qc_replace_invalid_utf8(char *string) {
  size_t length = strlen(string);
  for (size_t position = 0; position < length;) {
    size_t size = utf8_character((const unsigned char *)string + position, length - position);
    if (size == 0) {
      string[position] = '?';
      size = 1;
    }
    position += size;
  }
}

void qc_fail(qc_context *context, const char *format, ...) {
  if (context->failure != NULL) {
    return;
  }
  va_list arguments;
  va_start(arguments, format);
  va_list again;
  va_copy(again, arguments);
  int length = vsnprintf(NULL, 0, format, arguments);
  va_end(arguments);
  if (length > 0) {
    char *message = qc_allocate(context, (size_t)length + 1, 1);
    vsnprintf(message, (size_t)length + 1, format, again);
    qc_replace_invalid_utf8(message);
    context->failure = message;
  } else {
    context->failure = "the driver reported a failure without a message";
  }
  va_end(again);
}

bool qc_failed(const qc_context *context) {
  return context->failure != NULL;
}
