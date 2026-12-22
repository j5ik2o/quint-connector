// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'invalid_value_exception.dart';
import 'json.dart';
import 'value.dart';

// BigInt.parse also accepts a plus sign, leading zeros, and hexadecimal digits.
final _decimal = RegExp(r'^(0|-?[1-9][0-9]*)$');

/// Reads the encoding of `spec/itf.md` section 3.
QuintValue valueFromJson(Object? json) => switch (json) {
  bool() => QuintBool(json),
  String() => QuintString(json),
  List() => QuintList(json.map(valueFromJson)),
  JsonObject() => _fromObject(json),
  _ => throw InvalidValueException('not a Quint value: ${showJson(json)}'),
};

QuintValue _fromObject(JsonObject object) {
  // Every other object with a key `tag` is a record.
  if (object case {'tag': final String tag, 'value': final payload} when object.length == 2) {
    return QuintVariant(tag, valueFromJson(payload));
  }
  if (!object.keys.any((name) => name.startsWith('#'))) {
    return QuintRecord(namedValuesFromJson(object));
  }
  if (object.length != 1) {
    throw InvalidValueException('a # key must be the only key: ${showJson(object)}');
  }
  final MapEntry(key: name, value: content) = object.entries.single;
  return switch (name) {
    '#bigint' => _integer(content),
    '#tup' => QuintTuple(_array(content).map(valueFromJson)),
    '#set' => _set(_array(content)),
    '#map' => _map(_array(content)),
    _ => throw InvalidValueException('unknown key $name'),
  };
}

QuintValue _integer(Object? json) {
  if (json is String && _decimal.hasMatch(json)) {
    return QuintInteger(BigInt.parse(json));
  }
  throw InvalidValueException('not a decimal integer: ${showJson(json)}');
}

QuintValue _set(List<Object?> elements) {
  final values = <QuintValue>{};
  for (final element in elements) {
    if (!values.add(valueFromJson(element))) {
      throw InvalidValueException('duplicate set element: ${showJson(element)}');
    }
  }
  return QuintSet(values);
}

QuintValue _map(List<Object?> pairs) {
  final entries = <QuintValue, QuintValue>{};
  for (final pair in pairs) {
    if (pair case [final keyJson, final valueJson]) {
      final key = valueFromJson(keyJson);
      if (entries.containsKey(key)) {
        throw InvalidValueException('duplicate map key: ${showJson(keyJson)}');
      }
      entries[key] = valueFromJson(valueJson);
    } else {
      throw InvalidValueException('not a key and a value: ${showJson(pair)}');
    }
  }
  return QuintMap(entries);
}

List<Object?> _array(Object? json) =>
    json is List ? json : throw InvalidValueException('not an array: ${showJson(json)}');

/// Reads the object that the picks, the state, and a record have in common.
Map<String, QuintValue> namedValuesFromJson(Object? json) {
  if (json is! JsonObject) {
    throw InvalidValueException('not an object: ${showJson(json)}');
  }
  return json.map((name, value) => MapEntry(_requireName(name), valueFromJson(value)));
}

/// Writes the encoding of `spec/itf.md` section 3.
Object valueToJson(QuintValue value) => switch (value) {
  QuintInteger() => {'#bigint': '${value.value}'},
  QuintBool() => value.value,
  QuintString() => value.value,
  QuintTuple() => {'#tup': _toArray(value.elements)},
  QuintList() => _toArray(value.elements),
  QuintSet() => {'#set': _toArray(value.elements)},
  QuintMap() => {
    '#map': [
      for (final MapEntry(:key, value: entry) in value.entries.entries)
        [valueToJson(key), valueToJson(entry)],
    ],
  },
  QuintRecord() => namedValuesToJson(value.fields),
  QuintVariant() => {'tag': value.tag, 'value': valueToJson(value.value)},
};

List<Object?> _toArray(Iterable<QuintValue> values) => [for (final v in values) valueToJson(v)];

/// Writes the object that the state and a record have in common.
JsonObject namedValuesToJson(Map<String, QuintValue> values) =>
    values.map((name, value) => MapEntry(_requireName(name), valueToJson(value)));

String _requireName(String name) =>
    name.startsWith('#') ? throw InvalidValueException('not a name: $name') : name;
