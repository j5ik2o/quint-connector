// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector;

import io.github.j5ik2o.quint.connector.internal.Json;
import java.nio.ByteBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.StandardCharsets;
import java.util.Set;
import java.util.regex.Pattern;

/** A request of the core, as defined in {@code spec/sidecar-protocol.md} section 3. */
sealed interface Request {
  int PROTOCOL_VERSION = 1;
  Pattern POSITION = Pattern.compile("0|[1-9][0-9]{0,17}");
  Pattern JSON_INTEGER = Pattern.compile("-?[0-9]+");

  record Hello(boolean isSameVersion) implements Request {}

  record Init(long traceIndex, Picks picks) implements Request {}

  record Step(long traceIndex, long stepIndex, String action, Picks picks) implements Request {}

  record Shutdown() implements Request {}

  static Request parse(byte[] line) {
    if (!(Json.parse(decode(line)) instanceof Json.Obj message)) {
      throw new InvalidValueException("a request must be a JSON object");
    }
    String op = string(message, "op");
    return switch (op) {
      case "hello" -> hello(message);
      case "init" -> {
        message.requireKeys(Set.of("op", "trace_index", "picks"));
        yield new Init(position(message, "trace_index"), Picks.fromJson(message.get("picks")));
      }
      case "step" -> {
        message.requireKeys(Set.of("op", "trace_index", "step_index", "action", "picks"));
        yield new Step(
            position(message, "trace_index"),
            position(message, "step_index"),
            string(message, "action"),
            Picks.fromJson(message.get("picks")));
      }
      case "shutdown" -> {
        message.requireKeys(Set.of("op"));
        yield new Shutdown();
      }
      default -> throw new InvalidValueException("unknown op " + op);
    };
  }

  private static String decode(byte[] line) {
    try {
      // The decoder of a charset reports malformed input. The String constructor replaces it.
      return StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(line)).toString();
    } catch (CharacterCodingException e) {
      throw new InvalidValueException("a request must be valid UTF-8");
    }
  }

  /** Another version can have other keys, and the answer to it is the version of this library. */
  private static Request hello(Json.Obj message) {
    if (!(message.get("protocol_version") instanceof Json.Num version)
        || !JSON_INTEGER.matcher(version.text()).matches()) {
      throw new InvalidValueException("protocol_version must be an integer");
    }
    boolean isSameVersion = version.text().equals(Integer.toString(PROTOCOL_VERSION));
    if (isSameVersion) {
      message.requireKeys(Set.of("op", "protocol_version"));
    }
    return new Hello(isSameVersion);
  }

  private static String string(Json.Obj message, String key) {
    if (message.get(key) instanceof Json.Str string) {
      return string.value();
    }
    throw new InvalidValueException(key + " must be a string");
  }

  private static long position(Json.Obj message, String key) {
    if (message.get(key) instanceof Json.Num number && POSITION.matcher(number.text()).matches()) {
      return Long.parseLong(number.text());
    }
    throw new InvalidValueException(key + " must be an integer that is not negative");
  }
}
