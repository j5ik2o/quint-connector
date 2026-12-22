// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.internal;

import io.github.j5ik2o.quint.connector.Value;
import java.util.stream.Collectors;
import java.util.stream.Stream;

/** Writes a value for people, in the form that the core uses in its messages. */
public final class ValueText {
  private ValueText() {}

  public static String of(Value value) {
    if (value instanceof Value.IntegerValue integer) {
      return integer.value().toString();
    }
    if (value instanceof Value.BooleanValue bool) {
      return Boolean.toString(bool.value());
    }
    if (value instanceof Value.StringValue string) {
      return quote(string.value());
    }
    if (value instanceof Value.TupleValue tuple) {
      return "(" + join(tuple.elements().stream().map(ValueText::of)) + ")";
    }
    if (value instanceof Value.SetValue set) {
      return "Set(" + join(set.elements().stream().map(ValueText::of)) + ")";
    }
    if (value instanceof Value.MapValue map) {
      return "Map("
          + join(map.entries().entrySet().stream().map(e -> of(e.getKey()) + " -> " + of(e.getValue())))
          + ")";
    }
    if (value instanceof Value.RecordValue record) {
      return "{"
          + join(record.fields().entrySet().stream().map(e -> e.getKey() + ": " + of(e.getValue())))
          + "}";
    }
    if (value instanceof Value.VariantValue variant) {
      return variant.tag() + "(" + of(variant.value()) + ")";
    }
    throw new AssertionError(value);
  }

  private static String join(Stream<String> parts) {
    return parts.collect(Collectors.joining(", "));
  }

  private static String quote(String text) {
    StringBuilder out = new StringBuilder("\"");
    for (char c : text.toCharArray()) {
      switch (c) {
        case '"', '\\' -> out.append('\\').append(c);
        case '\n' -> out.append("\\n");
        case '\r' -> out.append("\\r");
        case '\t' -> out.append("\\t");
        default -> out.append(c < ' ' ? String.format("\\u{%x}", (int) c) : String.valueOf(c));
      }
    }
    return out.append('"').toString();
  }
}
