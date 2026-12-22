// SPDX-License-Identifier: Apache-2.0 OR MIT
// Reads the small JSON objects that the simulator receives: a "type" and one
// other field, which is an integer, true, or false. It refuses everything else.
// Use a JSON library for anything larger.
#ifndef JSON_LINE_H
#define JSON_LINE_H

#include <stdbool.h>
#include <stdint.h>

typedef struct {
  char type[16];
  char name[16]; // the name of the other field
  bool is_boolean;
  int64_t value; // 0 or 1 for a boolean
} json_line;

bool json_line_parse(const char *text, json_line *line);

#endif
