// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.internal;

import io.github.j5ik2o.quint.connector.InvalidValueException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.Supplier;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** A strict JSON tree (RFC 8259). A number keeps its text, so that nothing can round it. */
public sealed interface Json {
  /** The limit of {@code spec/itf.md} section 3.10 for one message. */
  int MAX_DEPTH = 127;

  String TOO_DEEP = "more than " + MAX_DEPTH + " nested arrays and objects";

  record Obj(Map<String, Json> members) implements Json {
    public Json get(String key) {
      Json value = members.get(key);
      if (value == null) {
        throw new InvalidValueException("missing key " + key);
      }
      return value;
    }

    public void requireKeys(Set<String> keys) {
      if (!members.keySet().equals(keys)) {
        throw new InvalidValueException("expected the keys " + keys + ", got " + members.keySet());
      }
    }
  }

  record Arr(List<Json> elements) implements Json {}

  record Str(String value) implements Json {}

  record Num(String text) implements Json {}

  record Bool(boolean value) implements Json {}

  record Null() implements Json {}

  static Obj object(String key1, Json value1, String key2, Json value2) {
    Map<String, Json> members = new LinkedHashMap<>();
    members.put(key1, value1);
    members.put(key2, value2);
    return new Obj(members);
  }

  static Json parse(String text) {
    return new Parser(text).document();
  }

  /**
   * Writes the tree on one line. Fails for a tree that is nested too deeply. The UTF-8 encoder of the
   * reply reports half of a surrogate pair.
   */
  default String write() {
    StringBuilder out = new StringBuilder();
    write(this, out, 0);
    return out.toString();
  }

  private static void write(Json json, StringBuilder out, int depth) {
    if (depth == MAX_DEPTH && (json instanceof Obj || json instanceof Arr)) {
      throw new InvalidValueException(TOO_DEEP);
    }
    if (json instanceof Obj object) {
      String separator = "";
      out.append('{');
      for (Map.Entry<String, Json> member : object.members().entrySet()) {
        out.append(separator);
        writeString(member.getKey(), out);
        out.append(": ");
        write(member.getValue(), out, depth + 1);
        separator = ", ";
      }
      out.append('}');
    } else if (json instanceof Arr array) {
      String separator = "";
      out.append('[');
      for (Json element : array.elements()) {
        out.append(separator);
        write(element, out, depth + 1);
        separator = ", ";
      }
      out.append(']');
    } else if (json instanceof Str string) {
      writeString(string.value(), out);
    } else if (json instanceof Num number) {
      out.append(number.text());
    } else if (json instanceof Bool bool) {
      out.append(bool.value());
    } else {
      out.append("null");
    }
  }

  private static void writeString(String value, StringBuilder out) {
    out.append('"');
    for (int i = 0; i < value.length(); i++) {
      char c = value.charAt(i);
      if (c == '"' || c == '\\') {
        out.append('\\').append(c);
      } else if (c < ' ') {
        out.append(String.format("\\u%04x", (int) c));
      } else {
        out.append(c);
      }
    }
    out.append('"');
  }

  /** Recursive descent over one document. */
  final class Parser {
    private static final Pattern NUMBER =
        Pattern.compile("-?(0|[1-9][0-9]*)(\\.[0-9]+)?([eE][+-]?[0-9]+)?");
    private static final Pattern HEX = Pattern.compile("[0-9a-fA-F]{4}");

    private final String text;
    private int position;
    private int depth;

    private Parser(String text) {
      this.text = text;
    }

    private Json document() {
      Json value = value();
      skipWhitespace();
      if (position < text.length()) {
        throw error("text after the JSON value");
      }
      return value;
    }

    private Json value() {
      skipWhitespace();
      if (position == text.length()) {
        throw error("a JSON value is missing");
      }
      return switch (text.charAt(position)) {
        case '{' -> nested(this::object);
        case '[' -> nested(this::array);
        case '"' -> new Str(string());
        case 't' -> literal("true", new Bool(true));
        case 'f' -> literal("false", new Bool(false));
        case 'n' -> literal("null", new Null());
        default -> number();
      };
    }

    private Json nested(Supplier<Json> container) {
      if (++depth > MAX_DEPTH) {
        throw error(TOO_DEEP);
      }
      position++;
      Json value = container.get();
      depth--;
      return value;
    }

    private Json object() {
      Map<String, Json> members = new LinkedHashMap<>();
      if (skip('}')) {
        return new Obj(members);
      }
      do {
        skipWhitespace();
        String key = string();
        expect(':');
        if (members.put(key, value()) != null) {
          throw error("duplicate key " + key);
        }
      } while (skip(','));
      expect('}');
      return new Obj(members);
    }

    private Json array() {
      List<Json> elements = new ArrayList<>();
      if (skip(']')) {
        return new Arr(elements);
      }
      do {
        elements.add(value());
      } while (skip(','));
      expect(']');
      return new Arr(elements);
    }

    private String string() {
      if (position == text.length() || text.charAt(position) != '"') {
        throw error("a string is missing");
      }
      position++;
      StringBuilder out = new StringBuilder();
      while (true) {
        char c = next();
        if (c == '"') {
          return requirePairedSurrogates(out.toString());
        }
        if (c < ' ') {
          throw error("a control character in a string");
        }
        out.append(c == '\\' ? escape() : c);
      }
    }

    private char escape() {
      char c = next();
      return switch (c) {
        case '"', '\\', '/' -> c;
        case 'b' -> '\b';
        case 'f' -> '\f';
        case 'n' -> '\n';
        case 'r' -> '\r';
        case 't' -> '\t';
        case 'u' -> {
          Matcher hex = HEX.matcher(text).region(position, text.length());
          if (!hex.lookingAt()) {
            throw error("a bad \\u escape");
          }
          position = hex.end();
          yield (char) Integer.parseInt(hex.group(), 16);
        }
        default -> throw error("a bad escape");
      };
    }

    private String requirePairedSurrogates(String value) {
      if (value.codePoints().anyMatch(c -> c >= Character.MIN_SURROGATE && c <= Character.MAX_SURROGATE)) {
        throw error("half of a surrogate pair in a string");
      }
      return value;
    }

    private Json number() {
      Matcher number = NUMBER.matcher(text).region(position, text.length());
      if (!number.lookingAt()) {
        throw error("not a JSON value");
      }
      position = number.end();
      return new Num(number.group());
    }

    private Json literal(String word, Json value) {
      if (!text.startsWith(word, position)) {
        throw error("not a JSON value");
      }
      position += word.length();
      return value;
    }

    private char next() {
      if (position == text.length()) {
        throw error("a string does not end");
      }
      return text.charAt(position++);
    }

    private boolean skip(char c) {
      skipWhitespace();
      if (position < text.length() && text.charAt(position) == c) {
        position++;
        return true;
      }
      return false;
    }

    private void expect(char c) {
      if (!skip(c)) {
        throw error("expected " + c);
      }
    }

    private void skipWhitespace() {
      while (position < text.length() && " \t\r\n".indexOf(text.charAt(position)) >= 0) {
        position++;
      }
    }

    private InvalidValueException error(String problem) {
      return new InvalidValueException("malformed JSON at character " + position + ": " + problem);
    }
  }
}
