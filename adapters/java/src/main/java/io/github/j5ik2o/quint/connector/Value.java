// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector;

import io.github.j5ik2o.quint.connector.internal.ValueText;
import java.math.BigInteger;
import java.util.Collection;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;

/**
 * An immutable Quint value, as defined in {@code spec/itf.md} section 3. Equality is structural.
 *
 * <p>The {@code as} methods throw {@link InvalidValueException} if the value has another type.
 */
public sealed interface Value {
  record IntegerValue(BigInteger value) implements Value {
    public IntegerValue {
      Objects.requireNonNull(value);
    }
  }

  record BooleanValue(boolean value) implements Value {}

  record StringValue(String value) implements Value {
    public StringValue {
      Objects.requireNonNull(value);
    }
  }

  record TupleValue(List<Value> elements) implements Value {
    public TupleValue {
      elements = List.copyOf(elements);
    }
  }

  /** A list. It never equals a tuple with the same elements. */
  record ListValue(List<Value> elements) implements Value {
    public ListValue {
      elements = List.copyOf(elements);
    }
  }

  record SetValue(Set<Value> elements) implements Value {
    public SetValue {
      elements = Collections.unmodifiableSet(new LinkedHashSet<>(requireNoNulls(elements)));
    }
  }

  record MapValue(Map<Value, Value> entries) implements Value {
    public MapValue {
      entries = copy(entries);
    }
  }

  /**
   * A record. No field name can start with {@code #}. A record with exactly the fields {@code tag} (a
   * string) and {@code value} has the same JSON as a variant, so it cannot be a part of a state.
   */
  record RecordValue(Map<String, Value> fields) implements Value {
    public RecordValue {
      fields = copy(fields);
      for (String name : fields.keySet()) {
        if (name.startsWith("#")) {
          throw new InvalidValueException("a record cannot have a field named " + name);
        }
      }
    }
  }

  /** A variant of a sum type. A variant without a payload carries the empty tuple. */
  record VariantValue(String tag, Value value) implements Value {
    public VariantValue {
      Objects.requireNonNull(tag);
      Objects.requireNonNull(value);
    }
  }

  static Value of(BigInteger value) {
    return new IntegerValue(value);
  }

  static Value of(long value) {
    return new IntegerValue(BigInteger.valueOf(value));
  }

  static Value of(boolean value) {
    return new BooleanValue(value);
  }

  static Value of(String value) {
    return new StringValue(value);
  }

  static Value tuple(Value... elements) {
    return new TupleValue(List.of(elements));
  }

  static Value list(List<Value> elements) {
    return new ListValue(elements);
  }

  static Value set(Set<Value> elements) {
    return new SetValue(elements);
  }

  static Value map(Map<Value, Value> entries) {
    return new MapValue(entries);
  }

  static Value record(Map<String, Value> fields) {
    return new RecordValue(fields);
  }

  static Value variant(String tag, Value value) {
    return new VariantValue(tag, value);
  }

  /** A variant without a payload. */
  static Value variant(String tag) {
    return new VariantValue(tag, tuple());
  }

  static Value some(Value value) {
    return variant("Some", value);
  }

  static Value none() {
    return variant("None");
  }

  default BigInteger asInteger() {
    return as(IntegerValue.class, "an integer").value();
  }

  /** Narrows an integer. Throws {@link InvalidValueException} if it does not fit in an int. */
  default int asIntExact() {
    BigInteger value = asInteger();
    if (value.bitLength() >= Integer.SIZE) {
      throw new InvalidValueException(value + " does not fit in an int");
    }
    return value.intValue();
  }

  /** Narrows an integer. Throws {@link InvalidValueException} if it does not fit in a long. */
  default long asLongExact() {
    BigInteger value = asInteger();
    if (value.bitLength() >= Long.SIZE) {
      throw new InvalidValueException(value + " does not fit in a long");
    }
    return value.longValue();
  }

  default boolean asBoolean() {
    return as(BooleanValue.class, "a boolean").value();
  }

  default String asString() {
    return as(StringValue.class, "a string").value();
  }

  default List<Value> asTuple() {
    return as(TupleValue.class, "a tuple").elements();
  }

  default List<Value> asList() {
    return as(ListValue.class, "a list").elements();
  }

  default Set<Value> asSet() {
    return as(SetValue.class, "a set").elements();
  }

  default Map<Value, Value> asMap() {
    return as(MapValue.class, "a map").entries();
  }

  default VariantValue asVariant() {
    return as(VariantValue.class, "a variant");
  }

  default Map<String, Value> asRecord() {
    return as(RecordValue.class, "a record").fields();
  }

  /** Returns a field of a record. Throws {@link InvalidValueException} if it is absent. */
  default Value field(String name) {
    Value value = asRecord().get(name);
    if (value == null) {
      throw new InvalidValueException("no field " + name + " in " + ValueText.of(this));
    }
    return value;
  }

  private <T extends Value> T as(Class<T> type, String expected) {
    if (!type.isInstance(this)) {
      throw new InvalidValueException("expected " + expected + ", got " + ValueText.of(this));
    }
    return type.cast(this);
  }

  private static <K> Map<K, Value> copy(Map<K, Value> entries) {
    requireNoNulls(entries.keySet());
    requireNoNulls(entries.values());
    return Collections.unmodifiableMap(new LinkedHashMap<>(entries));
  }

  private static <C extends Collection<?>> C requireNoNulls(C values) {
    values.forEach(Objects::requireNonNull);
    return values;
  }
}
