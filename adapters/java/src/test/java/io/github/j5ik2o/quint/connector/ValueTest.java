// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import io.github.j5ik2o.quint.connector.internal.Json;
import io.github.j5ik2o.quint.connector.internal.ValueCodec;
import io.github.j5ik2o.quint.connector.internal.ValueText;
import java.math.BigInteger;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.Function;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.MethodSource;
import org.junit.jupiter.params.provider.ValueSource;

class ValueTest {
  record Encoded(Value value, String json) {}

  static List<Encoded> encodings() {
    return List.of(
        new Encoded(Value.of(0), "{\"#bigint\": \"0\"}"),
        new Encoded(Value.of(-2), "{\"#bigint\": \"-2\"}"),
        new Encoded(
            Value.of(new BigInteger("123456789012345678901234567890")),
            "{\"#bigint\": \"123456789012345678901234567890\"}"),
        new Encoded(Value.of(true), "true"),
        new Encoded(Value.of(false), "false"),
        new Encoded(Value.of(""), "\"\""),
        new Encoded(Value.of("3"), "\"3\""),
        new Encoded(
            Value.of("\"\\\n\u0000 é \uD83D\uDE00"), "\"\\\"\\\\\\u000a\\u0000 é \uD83D\uDE00\""),
        new Encoded(Value.tuple(), "{\"#tup\": []}"),
        new Encoded(
            Value.tuple(Value.of("a"), Value.of(1)), "{\"#tup\": [\"a\", {\"#bigint\": \"1\"}]}"),
        new Encoded(Value.list(List.of()), "[]"),
        new Encoded(
            Value.list(List.of(Value.list(List.of()), Value.list(List.of(Value.of("a"), Value.of("a"))))),
            "[[], [\"a\", \"a\"]]"),
        new Encoded(Value.tuple(Value.list(List.of())), "{\"#tup\": [[]]}"),
        new Encoded(Value.set(Set.of(Value.list(List.of()))), "{\"#set\": [[]]}"),
        new Encoded(
            Value.map(Map.of(Value.list(List.of()), Value.list(List.of()))), "{\"#map\": [[[], []]]}"),
        new Encoded(Value.record(Map.of("xs", Value.list(List.of()))), "{\"xs\": []}"),
        new Encoded(
            Value.variant("Bag", Value.list(List.of())), "{\"tag\": \"Bag\", \"value\": []}"),
        new Encoded(Value.set(Set.of()), "{\"#set\": []}"),
        new Encoded(Value.set(Set.of(Value.tuple())), "{\"#set\": [{\"#tup\": []}]}"),
        new Encoded(Value.map(Map.of()), "{\"#map\": []}"),
        new Encoded(
            Value.map(Map.of(Value.of(1), Value.of("a"))),
            "{\"#map\": [[{\"#bigint\": \"1\"}, \"a\"]]}"),
        new Encoded(Value.record(Map.of()), "{}"),
        new Encoded(Value.record(Map.of("value", Value.of(true))), "{\"value\": true}"),
        new Encoded(Value.none(), "{\"tag\": \"None\", \"value\": {\"#tup\": []}}"),
        new Encoded(
            Value.some(Value.of(3)), "{\"tag\": \"Some\", \"value\": {\"#bigint\": \"3\"}}"),
        new Encoded(Value.record(Map.of("tag", Value.of("a"))), "{\"tag\": \"a\"}"),
        new Encoded(
            Value.record(
                ordered(Map.entry("tag", Value.of("a")), Map.entry("other", Value.of(1)))),
            "{\"tag\": \"a\", \"other\": {\"#bigint\": \"1\"}}"),
        new Encoded(
            Value.record(
                ordered(Map.entry("tag", Value.of(true)), Map.entry("value", Value.of(true)))),
            "{\"tag\": true, \"value\": true}"));
  }

  @ParameterizedTest
  @MethodSource("encodings")
  void encodesAndDecodesEveryType(Encoded example) {
    assertEquals(example.json(), ValueCodec.toJson(example.value()).write());
    assertEquals(example.value(), decode(example.json()));
  }

  @ParameterizedTest
  @ValueSource(
      strings = {
        "null",
        "3",
        "[3]",
        "[null]",
        "{\"#set\": [[], []]}",
        "{\"#map\": [[]]}",
        "{\"a\": null}",
        "{\"#tup\": [3]}",
        "{\"#unknown\": []}",
        "{\"#meta\": {}}",
        "{\"a\": true, \"#b\": true}",
        "{\"#bigint\": \"1\", \"#tup\": []}",
        "{\"#bigint\": 1}",
        "{\"#bigint\": \"\"}",
        "{\"#bigint\": \"-\"}",
        "{\"#bigint\": \"+1\"}",
        "{\"#bigint\": \"01\"}",
        "{\"#bigint\": \"-0\"}",
        "{\"#bigint\": \"1.0\"}",
        "{\"#bigint\": \" 1\"}",
        "{\"#bigint\": \"\u0661\"}",
        "{\"#tup\": {}}",
        "{\"#set\": [{\"#set\": [\"a\", \"b\"]}, {\"#set\": [\"b\", \"a\"]}]}",
        "{\"#map\": [[\"a\"]]}",
        "{\"#map\": [[\"a\", true, true]]}",
        "{\"#map\": [[\"a\", true], [\"a\", true]]}",
        "{\"tag\": \"Some\", \"#b\": true}",
        "{\"tag\": \"Some\", \"value\": null}",
      })
  void rejectsWhatIsNotAValue(String json) {
    assertThrows(InvalidValueException.class, () -> decode(json));
  }

  @Test
  void theTextOfAStringShowsInvisibleCharacters() {
    assertEquals(
        "\"\\\"\\\\\\n\\r\\t\\0\\u{7f}\\u{a0}\\u{200b}'é \uD83D\uDE00\"",
        ValueText.of(Value.of("\"\\\n\r\t\0\u007f\u00a0\u200b'é \uD83D\uDE00")));
  }

  @Test
  void theTextOfAStringShowsWhatJoinsTheCharacterBeforeIt() {
    assertEquals("\"\u00e9 e\\u{301}\"", ValueText.of(Value.of("\u00e9 e\u0301")));
    assertEquals(
        "\"\u0bca \u0bc6\\u{bbe}\"", ValueText.of(Value.of("\u0bca \u0bc6\u0bbe")));
    assertEquals(
        "\"\u2764\\u{fe0f} a\\u{20dd} \\u{3164}\"",
        ValueText.of(Value.of("\u2764\ufe0f a\u20dd \u3164")));
  }

  @Test
  void aListAndATupleWithEqualElementsDiffer() {
    Value list = decode("[true]");
    Value tuple = decode("{\"#tup\": [true]}");
    assertNotEquals(list, tuple);
    assertEquals(2, decode("{\"#set\": [[true], {\"#tup\": [true]}]}").asSet().size());
    assertEquals(List.of(Value.of(true)), list.asList());
    assertThrows(InvalidValueException.class, list::asTuple);
    assertThrows(InvalidValueException.class, tuple::asList);
    assertEquals("[true]", ValueText.of(list));
    assertEquals("(true)", ValueText.of(tuple));
    assertEquals("[[], [\"a\", 1]]", ValueText.of(decode("[[], [\"a\", {\"#bigint\": \"1\"}]]")));
  }

  @Test
  void ignoresTheOrderOfSetsAndMapsButNotOfTuplesAndLists() {
    assertNotEquals(decode("[\"a\", \"b\"]"), decode("[\"b\", \"a\"]"));
    assertEquals(decode("{\"#set\": [\"a\", \"b\"]}"), decode("{\"#set\": [\"b\", \"a\"]}"));
    assertEquals(
        decode("{\"#map\": [[\"a\", true], [\"b\", true]]}"),
        decode("{\"#map\": [[\"b\", true], [\"a\", true]]}"));
    assertNotEquals(decode("{\"#tup\": [\"a\", \"b\"]}"), decode("{\"#tup\": [\"b\", \"a\"]}"));
  }

  @Test
  void narrowsAnIntegerOnlyIfItFits() {
    BigInteger one = BigInteger.ONE;
    for (int limit : new int[] {Integer.MIN_VALUE, Integer.MAX_VALUE}) {
      BigInteger beyond = BigInteger.valueOf(limit).add(BigInteger.valueOf(Integer.signum(limit)));
      assertEquals(limit, Value.of(limit).asIntExact());
      assertThrows(InvalidValueException.class, () -> Value.of(beyond).asIntExact());
    }
    assertEquals(Long.MIN_VALUE, Value.of(Long.MIN_VALUE).asLongExact());
    assertEquals(Long.MAX_VALUE, Value.of(Long.MAX_VALUE).asLongExact());
    Value below = Value.of(BigInteger.valueOf(Long.MIN_VALUE).subtract(one));
    Value above = Value.of(BigInteger.valueOf(Long.MAX_VALUE).add(one));
    assertThrows(InvalidValueException.class, below::asLongExact);
    assertThrows(InvalidValueException.class, above::asLongExact);
  }

  static List<Function<Value, Object>> accessors() {
    return List.of(
        Value::asInteger,
        Value::asIntExact,
        Value::asLongExact,
        Value::asBoolean,
        Value::asTuple,
        Value::asList,
        Value::asSet,
        Value::asMap,
        Value::asRecord,
        Value::asVariant,
        value -> value.field("a"));
  }

  @ParameterizedTest
  @MethodSource("accessors")
  void neverConvertsBetweenTypes(Function<Value, Object> accessor) {
    assertThrows(InvalidValueException.class, () -> accessor.apply(Value.of("3")));
  }

  @Test
  void rejectsValuesThatCannotBeWritten() {
    assertThrows(InvalidValueException.class, () -> Value.of(3).asString());
    assertThrows(InvalidValueException.class, () -> Value.record(Map.of()).field("a"));
    assertThrows(InvalidValueException.class, () -> Value.record(Map.of("#a", Value.of(true))));
    assertThrows(NullPointerException.class, () -> new Value.TupleValue(Arrays.asList((Value) null)));
  }

  @Test
  void rejectsARecordThatLooksLikeAVariant() {
    Map<String, Value> fields = Map.of("tag", Value.of("a"), "value", Value.of(true));
    Value ambiguous = Value.record(fields);
    for (Value value :
        List.of(
            ambiguous,
            Value.tuple(ambiguous),
            Value.list(List.of(ambiguous)),
            Value.set(Set.of(ambiguous)),
            Value.map(Map.of(ambiguous, Value.of(true))),
            Value.map(Map.of(Value.of(true), ambiguous)),
            Value.some(ambiguous),
            Value.record(Map.of("a", ambiguous)))) {
      assertThrows(InvalidValueException.class, () -> ValueCodec.toJson(value));
    }
    // Two variables can have these names, because a state is never a variant.
    assertEquals(fields, ValueCodec.namedValues(ValueCodec.toJson(fields)));
  }

  @ParameterizedTest
  @ValueSource(
      strings = {
        "{\"tag\": \"Some\"}",
        "{\"value\": true}",
        "{\"tag\": \"Some\", \"value\": true, \"other\": true}",
      })
  void aDamagedVariantIsARecordAndDiffersFromTheVariant(String json) {
    Value damaged = decode(json);
    assertInstanceOf(Value.RecordValue.class, damaged);
    assertNotEquals(Value.some(Value.of(true)), damaged);
    assertThrows(
        InvalidValueException.class, () -> Picks.fromJson(Json.parse("{\"p\": " + json + "}")));
  }

  @SafeVarargs
  private static Map<String, Value> ordered(Map.Entry<String, Value>... fields) {
    Map<String, Value> ordered = new LinkedHashMap<>();
    for (Map.Entry<String, Value> field : fields) {
      ordered.put(field.getKey(), field.getValue());
    }
    return ordered;
  }

  private static Value decode(String json) {
    return ValueCodec.fromJson(Json.parse(json));
  }
}
