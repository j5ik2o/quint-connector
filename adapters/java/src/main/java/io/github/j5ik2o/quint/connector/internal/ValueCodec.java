// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.internal;

import io.github.j5ik2o.quint.connector.InvalidValueException;
import io.github.j5ik2o.quint.connector.Value;
import java.math.BigInteger;
import java.util.ArrayList;
import java.util.Collection;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Pattern;

/** The value encoding of {@code spec/itf.md} section 3, in both directions. */
public final class ValueCodec {
  // BigInteger also accepts a plus sign, leading zeros, and digits of other scripts.
  private static final Pattern DECIMAL = Pattern.compile("0|-?[1-9][0-9]*");

  private static final Set<String> VARIANT_KEYS = Set.of("tag", "value");

  private ValueCodec() {}

  public static Value fromJson(Json json) {
    if (json instanceof Json.Bool bool) {
      return Value.of(bool.value());
    }
    if (json instanceof Json.Str string) {
      return Value.of(string.value());
    }
    if (json instanceof Json.Arr array) {
      return Value.list(values(array));
    }
    if (json instanceof Json.Obj object) {
      return fromObject(object);
    }
    throw new InvalidValueException("not a Quint value: " + json.write());
  }

  private static Value fromObject(Json.Obj object) {
    Map<String, Json> members = object.members();
    if (members.keySet().equals(VARIANT_KEYS) && members.get("tag") instanceof Json.Str tag) {
      return Value.variant(tag.value(), fromJson(members.get("value")));
    }
    if (members.keySet().stream().noneMatch(name -> name.startsWith("#"))) {
      return Value.record(namedValues(object));
    }
    if (members.size() != 1) {
      throw new InvalidValueException("a # key must be the only key: " + object.write());
    }
    Map.Entry<String, Json> member = members.entrySet().iterator().next();
    return switch (member.getKey()) {
      case "#bigint" -> integer(member.getValue());
      case "#tup" -> new Value.TupleValue(values(member.getValue()));
      case "#set" -> set(elements(member.getValue()));
      case "#map" -> map(elements(member.getValue()));
      default -> throw new InvalidValueException("unknown key " + member.getKey());
    };
  }

  private static Value integer(Json json) {
    if (json instanceof Json.Str digits && DECIMAL.matcher(digits.value()).matches()) {
      return Value.of(new BigInteger(digits.value()));
    }
    throw new InvalidValueException("not a decimal integer: " + json.write());
  }

  private static Value set(List<Json> elements) {
    Set<Value> values = new LinkedHashSet<>();
    for (Json element : elements) {
      if (!values.add(fromJson(element))) {
        throw new InvalidValueException("duplicate set element: " + element.write());
      }
    }
    return Value.set(values);
  }

  private static Value map(List<Json> pairs) {
    Map<Value, Value> entries = new LinkedHashMap<>();
    for (Json pair : pairs) {
      List<Json> entry = elements(pair);
      if (entry.size() != 2) {
        throw new InvalidValueException("not a key and a value: " + pair.write());
      }
      if (entries.put(fromJson(entry.get(0)), fromJson(entry.get(1))) != null) {
        throw new InvalidValueException("duplicate map key: " + entry.get(0).write());
      }
    }
    return Value.map(entries);
  }

  private static List<Value> values(Json json) {
    return elements(json).stream().map(ValueCodec::fromJson).toList();
  }

  private static List<Json> elements(Json json) {
    if (json instanceof Json.Arr array) {
      return array.elements();
    }
    throw new InvalidValueException("not an array: " + json.write());
  }

  /** Reads the object that {@code picks}, {@code state}, and a record have in common. */
  public static Map<String, Value> namedValues(Json json) {
    if (!(json instanceof Json.Obj object)) {
      throw new InvalidValueException("not an object: " + json.write());
    }
    Map<String, Value> values = new LinkedHashMap<>();
    object.members().forEach((name, value) -> values.put(requireName(name), fromJson(value)));
    return values;
  }

  public static Json.Obj toJson(Map<String, Value> namedValues) {
    Map<String, Json> members = new LinkedHashMap<>();
    namedValues.forEach(
        (name, value) -> {
          if (value == null) {
            throw new InvalidValueException("the value of " + name + " is null");
          }
          members.put(requireName(name), toJson(value));
        });
    return new Json.Obj(members);
  }

  private static String requireName(String name) {
    if (name == null || name.startsWith("#")) {
      throw new InvalidValueException("not a name: " + name);
    }
    return name;
  }

  public static Json toJson(Value value) {
    if (value instanceof Value.IntegerValue integer) {
      return tagged("#bigint", new Json.Str(integer.value().toString()));
    }
    if (value instanceof Value.BooleanValue bool) {
      return new Json.Bool(bool.value());
    }
    if (value instanceof Value.StringValue string) {
      return new Json.Str(string.value());
    }
    if (value instanceof Value.TupleValue tuple) {
      return tagged("#tup", array(tuple.elements()));
    }
    if (value instanceof Value.ListValue list) {
      return array(list.elements());
    }
    if (value instanceof Value.SetValue set) {
      return tagged("#set", array(set.elements()));
    }
    if (value instanceof Value.MapValue map) {
      List<Json> pairs = new ArrayList<>();
      map.entries().forEach((key, entry) -> pairs.add(new Json.Arr(List.of(toJson(key), toJson(entry)))));
      return tagged("#map", new Json.Arr(pairs));
    }
    if (value instanceof Value.RecordValue record) {
      Map<String, Value> fields = record.fields();
      if (fields.keySet().equals(VARIANT_KEYS) && fields.get("tag") instanceof Value.StringValue) {
        throw new InvalidValueException(
            "a record with exactly the fields tag (a string) and value has the same JSON as a variant");
      }
      return toJson(fields);
    }
    if (value instanceof Value.VariantValue variant) {
      return Json.object("tag", new Json.Str(variant.tag()), "value", toJson(variant.value()));
    }
    throw new AssertionError(value);
  }

  private static Json array(Collection<Value> values) {
    return new Json.Arr(values.stream().map(ValueCodec::toJson).toList());
  }

  private static Json tagged(String key, Json payload) {
    return new Json.Obj(Map.of(key, payload));
  }
}
