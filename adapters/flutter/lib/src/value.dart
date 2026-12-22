// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'invalid_value_exception.dart';

/// A value of the Quint language.
///
/// Values with the same content are equal, and the order in a set or a map is
/// not significant. The `as` methods throw an [InvalidValueException] if the
/// value has another type.
sealed class QuintValue {
  const QuintValue();

  /// The integer. It has no size limit.
  BigInt asInteger() => _as<QuintInteger>('an integer').value;

  /// The integer as an [int]. Throws if it does not fit into 64 bits.
  int asInt() {
    final value = asInteger();
    // toInt() would silently change a value that does not fit.
    if (!value.isValidInt) {
      throw InvalidValueException('$value does not fit into an int');
    }
    return value.toInt();
  }

  /// The boolean.
  bool asBool() => _as<QuintBool>('a boolean').value;

  /// The string.
  String asString() => _as<QuintString>('a string').value;

  /// The elements of the tuple.
  List<QuintValue> asTuple() => _as<QuintTuple>('a tuple').elements;

  /// The elements of the list.
  List<QuintValue> asList() => _as<QuintList>('a list').elements;

  /// The elements of the set.
  Set<QuintValue> asSet() => _as<QuintSet>('a set').elements;

  /// The entries of the map.
  Map<QuintValue, QuintValue> asMap() => _as<QuintMap>('a map').entries;

  /// The record.
  QuintRecord asRecord() => _as<QuintRecord>('a record');

  /// The value of a sum type.
  QuintVariant asVariant() => _as<QuintVariant>('a variant of a sum type');

  T _as<T extends QuintValue>(String type) {
    final value = this;
    return value is T ? value : throw InvalidValueException('$value is not $type');
  }

  /// Writes the value in the form that the core uses in its messages.
  @override
  String toString();
}

/// An integer, of any size.
final class QuintInteger extends QuintValue {
  /// Creates the value from a [BigInt].
  const QuintInteger(this.value);

  /// Creates the value from an [int].
  QuintInteger.fromInt(int value) : this(BigInt.from(value));

  /// The content.
  final BigInt value;

  @override
  bool operator ==(Object other) => other is QuintInteger && other.value == value;

  @override
  int get hashCode => value.hashCode;

  @override
  String toString() => '$value';
}

/// A boolean.
final class QuintBool extends QuintValue {
  /// Creates the value.
  const QuintBool(this.value);

  /// The content.
  final bool value;

  @override
  bool operator ==(Object other) => other is QuintBool && other.value == value;

  @override
  int get hashCode => value.hashCode;

  @override
  String toString() => '$value';
}

/// A string.
final class QuintString extends QuintValue {
  /// Creates the value.
  const QuintString(this.value);

  /// The content.
  final String value;

  @override
  bool operator ==(Object other) => other is QuintString && other.value == value;

  @override
  int get hashCode => value.hashCode;

  @override
  String toString() => '"${value.replaceAllMapped(_needsEscape, (match) => _escape(match[0]!))}"';

  // Two texts that differ only in an invisible character, or in a mark that joins the
  // character before it, must not look the same. The first four letters in the pattern are
  // Hangul letters without a shape. The last two are the voice marks of halfwidth Katakana,
  // which the core shows, because they have a shape of their own.
  static final _needsEscape = RegExp(
    r'["\\\u115f\u1160\u3164\uffa0]|(?![ \uff9e\uff9f])[\p{C}\p{Z}\p{Grapheme_Extend}]',
    unicode: true,
  );

  static String _escape(String character) => switch (character) {
    '"' || r'\' => '\\$character',
    '\n' => r'\n',
    '\r' => r'\r',
    '\t' => r'\t',
    '\x00' => r'\0',
    _ => '\\u{${character.runes.single.toRadixString(16)}}',
  };
}

/// A tuple. It is never equal to a list.
final class QuintTuple extends QuintValue {
  /// Creates the value.
  QuintTuple(Iterable<QuintValue> elements) : elements = List.unmodifiable(elements);

  /// The content.
  final List<QuintValue> elements;

  @override
  bool operator ==(Object other) => other is QuintTuple && _sameList(other.elements, elements);

  @override
  int get hashCode => Object.hash(QuintTuple, Object.hashAll(elements));

  @override
  String toString() => '(${elements.join(', ')})';
}

/// A list. It is never equal to a tuple.
final class QuintList extends QuintValue {
  /// Creates the value.
  QuintList(Iterable<QuintValue> elements) : elements = List.unmodifiable(elements);

  /// The content.
  final List<QuintValue> elements;

  @override
  bool operator ==(Object other) => other is QuintList && _sameList(other.elements, elements);

  @override
  int get hashCode => Object.hash(QuintList, Object.hashAll(elements));

  @override
  String toString() => '[${elements.join(', ')}]';
}

/// A set.
final class QuintSet extends QuintValue {
  /// Creates the value.
  ///
  /// Throws an [ArgumentError] if an element occurs twice, because that can hide a
  /// defect of the implementation. Elements with the same content are equal.
  QuintSet(Iterable<QuintValue> elements) : elements = Set.unmodifiable(_distinct(elements));

  /// The content.
  final Set<QuintValue> elements;

  static Set<QuintValue> _distinct(Iterable<QuintValue> elements) {
    final distinct = <QuintValue>{};
    for (final element in elements) {
      if (!distinct.add(element)) {
        throw ArgumentError('a set must not contain $element twice', 'elements');
      }
    }
    return distinct;
  }

  @override
  bool operator ==(Object other) =>
      other is QuintSet &&
      other.elements.length == elements.length &&
      other.elements.containsAll(elements);

  @override
  int get hashCode => Object.hash(QuintSet, Object.hashAllUnordered(elements));

  @override
  String toString() => 'Set(${elements.join(', ')})';
}

/// A map, which is a function with a finite domain in Quint.
final class QuintMap extends QuintValue {
  /// Creates the value.
  QuintMap(Map<QuintValue, QuintValue> entries) : entries = Map.unmodifiable(entries);

  /// The content.
  final Map<QuintValue, QuintValue> entries;

  @override
  bool operator ==(Object other) => other is QuintMap && _sameMap(other.entries, entries);

  @override
  int get hashCode => Object.hash(QuintMap, _hashMap(entries));

  @override
  String toString() => 'Map(${entries.entries.map((e) => '${e.key} -> ${e.value}').join(', ')})';
}

/// A record.
final class QuintRecord extends QuintValue {
  /// Creates the value.
  ///
  /// Throws an [InvalidValueException] for what the encoding cannot represent: a field
  /// that starts with `#`, and a record that looks like a variant, because it has
  /// exactly the fields `tag`, a string, and `value`.
  QuintRecord(Map<String, QuintValue> fields) : fields = Map.unmodifiable(fields) {
    for (final name in fields.keys) {
      if (name.startsWith('#')) {
        throw InvalidValueException('a record cannot have a field with the name $name');
      }
    }
    if (fields case {'tag': QuintString(), 'value': _} when fields.length == 2) {
      throw InvalidValueException('a record with only a string tag and a value reads as a variant');
    }
  }

  /// The content.
  final Map<String, QuintValue> fields;

  /// The value of a field. Throws an [InvalidValueException] if it is absent.
  QuintValue operator [](String name) =>
      fields[name] ?? (throw InvalidValueException('$this has no field $name'));

  @override
  bool operator ==(Object other) => other is QuintRecord && _sameMap(other.fields, fields);

  @override
  int get hashCode => Object.hash(QuintRecord, _hashMap(fields));

  @override
  String toString() => '{${fields.entries.map((e) => '${e.key}: ${e.value}').join(', ')}}';
}

/// A value of a sum type, for example `Some(3)`.
final class QuintVariant extends QuintValue {
  /// Creates the value. Leave out [value] for a variant without a payload.
  QuintVariant(this.tag, [QuintValue? value]) : value = value ?? QuintTuple(const []);

  /// The name of the variant.
  final String tag;

  /// The payload, or the empty tuple.
  final QuintValue value;

  @override
  bool operator ==(Object other) =>
      other is QuintVariant && other.tag == tag && other.value == value;

  @override
  int get hashCode => Object.hash(QuintVariant, tag, value);

  @override
  String toString() => '$tag($value)';
}

bool _sameList(List<QuintValue> a, List<QuintValue> b) {
  if (a.length != b.length) return false;
  for (var i = 0; i < a.length; i++) {
    if (a[i] != b[i]) return false;
  }
  return true;
}

bool _sameMap<K>(Map<K, QuintValue> a, Map<K, QuintValue> b) =>
    a.length == b.length && a.entries.every((entry) => b[entry.key] == entry.value);

int _hashMap<K>(Map<K, QuintValue> map) =>
    Object.hashAllUnordered(map.entries.map((entry) => Object.hash(entry.key, entry.value)));
