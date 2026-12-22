// SPDX-License-Identifier: Apache-2.0 OR MIT
#include "json_line.h"

#include <string.h>

static void skip_space(const char **text) {
  *text += strspn(*text, " \t\r\n");
}

static bool accept(const char **text, const char *token) {
  size_t length = strlen(token);
  if (strncmp(*text, token, length) != 0) {
    return false;
  }
  *text += length;
  return true;
}

static bool symbol(const char **text, const char *token) {
  skip_space(text);
  return accept(text, token);
}

// The names and types of the messages have only letters.
static bool word(const char **text, char out[16]) {
  if (!symbol(text, "\"")) {
    return false;
  }
  size_t length = strspn(*text, "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ");
  if (length == 0 || length >= 16) {
    return false;
  }
  memcpy(out, *text, length);
  out[length] = '\0';
  *text += length;
  return accept(text, "\"");
}

// Reads a whole number without a sign. No message has a negative number.
static bool number(const char **text, int64_t *out) {
  size_t length = strspn(*text, "0123456789");
  if (length == 0 || length > 18 || (length > 1 && **text == '0')) {
    return false;
  }
  *out = 0;
  for (size_t i = 0; i < length; i++) {
    *out = *out * 10 + ((*text)[i] - '0');
  }
  *text += length;
  return true;
}

static bool scalar(const char **text, json_line *line) {
  skip_space(text);
  line->is_boolean = true;
  if (accept(text, "true")) {
    line->value = 1;
    return true;
  }
  if (accept(text, "false")) {
    line->value = 0;
    return true;
  }
  line->is_boolean = false;
  return number(text, &line->value);
}

bool json_line_parse(const char *text, json_line *line) {
  *line = (json_line){0};
  if (!symbol(&text, "{")) {
    return false;
  }
  // JSON does not define an order, so the type can be the second field.
  for (int field = 0; field < 2; field++) {
    char name[16];
    if ((field > 0 && !symbol(&text, ",")) || !word(&text, name) || !symbol(&text, ":")) {
      return false;
    }
    if (strcmp(name, "type") == 0) {
      if (line->type[0] != '\0' || !word(&text, line->type)) {
        return false;
      }
    } else {
      if (line->name[0] != '\0' || !scalar(&text, line)) {
        return false;
      }
      strcpy(line->name, name);
    }
  }
  if (!symbol(&text, "}")) {
    return false;
  }
  skip_space(&text);
  return *text == '\0';
}
