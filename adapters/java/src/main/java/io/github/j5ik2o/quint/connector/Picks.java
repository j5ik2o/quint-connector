// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector;

import io.github.j5ik2o.quint.connector.internal.Json;
import io.github.j5ik2o.quint.connector.internal.ValueCodec;
import io.github.j5ik2o.quint.connector.internal.ValueText;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Optional;

/** The nondet picks of one state. */
public final class Picks {
  private final Map<String, Optional<Value>> bindings;

  private Picks(Map<String, Optional<Value>> bindings) {
    this.bindings = bindings;
  }

  static Picks fromJson(Json json) {
    Map<String, Optional<Value>> bindings = new LinkedHashMap<>();
    ValueCodec.namedValues(json)
        .forEach((name, value) -> bindings.put(name, option(name, value)));
    return new Picks(bindings);
  }

  private static Optional<Value> option(String name, Value value) {
    if (value.equals(Value.none())) {
      return Optional.empty();
    }
    if (value instanceof Value.VariantValue variant && variant.tag().equals("Some")) {
      return Optional.of(variant.value());
    }
    throw new InvalidValueException("pick " + name + " is neither Some nor None: " + ValueText.of(value));
  }

  /**
   * Returns the value of a pick that the driver needs.
   *
   * @throws InvalidValueException if the pick is absent or {@code None}
   */
  public Value get(String name) {
    return find(name)
        .orElseThrow(() -> new InvalidValueException("pick " + name + " is None"));
  }

  /**
   * Returns the value of a pick that the action does not always use, or empty for {@code None}.
   *
   * @throws InvalidValueException if the pick is absent, because every state lists every pick
   */
  public Optional<Value> find(String name) {
    Optional<Value> value = bindings.get(name);
    if (value == null) {
      throw new InvalidValueException("pick " + name + " is absent, the picks are " + bindings.keySet());
    }
    return value;
  }
}
