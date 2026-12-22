// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.internal;

import io.github.j5ik2o.quint.connector.Value;
import java.util.Set;
import java.util.stream.Collectors;
import java.util.stream.Stream;

/** Writes a value for people, in the form that the core uses in its messages. */
public final class ValueText {
  /** Letters without a shape. */
  private static final Set<Integer> HANGUL_FILLERS = Set.of(0x115f, 0x1160, 0x3164, 0xffa0);

  /**
   * The spacing marks with the Unicode property Other_Grapheme_Extend, which Java does not offer.
   * Many of them form one letter with the mark before them, for example in Tamil.
   */
  private static final Set<Integer> JOINING_SPACING_MARKS =
      Set.of(
          0x9be, 0x9d7, 0xb3e, 0xb57, 0xbbe, 0xbd7, 0xcc0, 0xcc2, 0xcc7, 0xcc8, 0xcca, 0xccb,
          0xcd5, 0xcd6, 0xd3e, 0xd57, 0xdcf, 0xddf, 0x1715, 0x1734, 0x1b35, 0x1b3b, 0x1b3d, 0x1b43,
          0x1b44, 0x1baa, 0x1bf2, 0x1bf3, 0x302e, 0x302f, 0xa953, 0xa9c0, 0x111c0, 0x11235,
          0x1133e, 0x1134d, 0x11357, 0x113b8, 0x113c2, 0x113c5, 0x113c7, 0x113c8, 0x113c9, 0x113cf,
          0x114b0, 0x114bd, 0x115af, 0x116b6, 0x11930, 0x1193d, 0x11f41, 0x16ff0, 0x16ff1, 0x1d165,
          0x1d166, 0x1d16d, 0x1d16e, 0x1d16f, 0x1d170, 0x1d171, 0x1d172);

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
    if (value instanceof Value.ListValue list) {
      return "[" + join(list.elements().stream().map(ValueText::of)) + "]";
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
    text.codePoints()
        .forEach(
            c -> {
              switch (c) {
                case '"', '\\' -> out.append('\\').appendCodePoint(c);
                case '\n' -> out.append("\\n");
                case '\r' -> out.append("\\r");
                case '\t' -> out.append("\\t");
                case '\0' -> out.append("\\0");
                default -> {
                  if (isVisible(c)) {
                    out.appendCodePoint(c);
                  } else {
                    out.append(String.format("\\u{%x}", c));
                  }
                }
              }
            });
    return out.append('"').toString();
  }

  /**
   * Two texts that differ only in an invisible character, or in a mark that joins the character
   * before it, must not look the same.
   */
  private static boolean isVisible(int c) {
    if (HANGUL_FILLERS.contains(c) || JOINING_SPACING_MARKS.contains(c)) {
      return false;
    }
    return c == ' '
        || switch (Character.getType(c)) {
          case Character.CONTROL,
                  Character.ENCLOSING_MARK,
                  Character.FORMAT,
                  Character.LINE_SEPARATOR,
                  Character.NON_SPACING_MARK,
                  Character.PARAGRAPH_SEPARATOR,
                  Character.PRIVATE_USE,
                  Character.SPACE_SEPARATOR,
                  Character.SURROGATE,
                  Character.UNASSIGNED ->
              false;
          default -> true;
        };
  }
}
