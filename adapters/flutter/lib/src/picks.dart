// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'invalid_value_exception.dart';
import 'value.dart';
import 'value_codec.dart';

/// The values that Quint picked for one state.
final class Picks {
  Picks._(this._bindings);

  final Map<String, QuintValue?> _bindings;

  /// The value of a pick that the driver needs.
  ///
  /// Throws an [InvalidValueException] if the pick is absent or `None`.
  QuintValue operator [](String name) =>
      optional(name) ?? (throw InvalidValueException('pick $name is None'));

  /// The value of a pick that the action does not always use, or null for `None`.
  ///
  /// Throws an [InvalidValueException] if the pick is absent, because every state
  /// lists every pick.
  QuintValue? optional(String name) {
    if (!_bindings.containsKey(name)) {
      throw InvalidValueException('pick $name is absent, the picks are ${_bindings.keys}');
    }
    return _bindings[name];
  }
}

final _none = QuintVariant('None');

/// Reads the `picks` of a request.
Picks picksFromJson(Object? json) => Picks._(
  namedValuesFromJson(json).map(
    (name, value) => MapEntry(name, switch (value) {
      QuintVariant(tag: 'Some', value: final picked) => picked,
      _ when value == _none => null,
      _ => throw InvalidValueException('pick $name is neither Some nor None: $value'),
    }),
  ),
);
