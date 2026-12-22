// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.internal;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import io.github.j5ik2o.quint.connector.InvalidValueException;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

class JsonTest {
  @ParameterizedTest
  @ValueSource(
      strings = {
        "",
        " ",
        "{",
        "{}}",
        "{} {}",
        "[1,]",
        "[1 2]",
        "{\"a\": 1,}",
        "{\"a\" 1}",
        "{a: 1}",
        "{'a': 1}",
        "{\"a\": 1, \"a\": 1}",
        "{\"a\": 1, \"\\u0061\": 1}",
        "nul",
        "True",
        "NaN",
        "01",
        "+1",
        "1.",
        ".5",
        "\"open",
        "\"tab\there\"",
        "\"\\x\"",
        "\"\\u12\"",
        "\"\\u+123\"",
        "\"\\ud800\"",
        "\"\\udc00\\ud800\"",
        "\uFEFF{}",
        "\u00A0{}",
        "// comment\n{}",
      })
  void rejectsMalformedText(String text) {
    assertThrows(InvalidValueException.class, () -> Json.parse(text));
  }

  @Test
  void accepts127NestedArraysAndObjectsInBothDirections() {
    String deepest = "{\"a\": " + "[".repeat(126) + "]".repeat(126) + "}";
    Json json = Json.parse(deepest);
    assertEquals(deepest, json.write());
    assertThrows(InvalidValueException.class, () -> Json.parse("[" + deepest + "]"));
    assertThrows(InvalidValueException.class, () -> new Json.Arr(List.of(json)).write());
  }

  @Test
  void rejectsDeepNestingInsteadOfOverflowingTheStack() {
    assertThrows(InvalidValueException.class, () -> Json.parse("[".repeat(1_000_000)));
  }

  @Test
  void readsEveryEscape() {
    assertEquals(
        new Json.Str("\"\\/\b\f\n\r\té\uD83D\uDE00"),
        Json.parse("\"\\\"\\\\\\/\\b\\f\\n\\r\\t\\u00e9\\ud83d\\uDE00\""));
  }

  @Test
  void acceptsWhitespaceBetweenTokens() {
    assertEquals(
        new Json.Obj(Map.of("a", new Json.Num("-1.5e+3"))), Json.parse(" {\t\"a\" : -1.5e+3 } \r"));
  }
}
