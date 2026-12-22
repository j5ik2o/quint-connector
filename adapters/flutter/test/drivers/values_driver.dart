// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'package:quint_connector/quint_connector.dart';

/// The driver of the `values` suite in `spec/conformance/README.md`.
Future<void> main(List<String> arguments) => runDriver(
  compareFields: [
    'number',
    'flag',
    'text',
    'pair',
    'members',
    'labels',
    'profile',
    'shape',
    'rows',
  ],
  knownActions: [
    'SetNumber',
    'SetFlag',
    'SetText',
    'SwapPair',
    'AddMembers',
    'MergeLabels',
    'InvertProfile',
    'RotateShape',
    'AppendRows',
  ],
  init:
      (picks) => ValuesDriver(
        Store(arguments.contains('--broken') ? BigInt.zero : picks['firstNumber'].asInteger()),
      ),
);

sealed class Shape {}

class Empty extends Shape {}

class Circle extends Shape {
  Circle(this.radius);

  final BigInt radius;
}

class Rect extends Shape {
  Rect(this.width, this.height);

  final BigInt width;
  final BigInt height;
}

/// The implementation under test.
class Store {
  Store(this.number);

  BigInt number;
  bool flag = false;
  String text = '';
  (String, BigInt) pair = ('', BigInt.zero);
  final Set<BigInt> members = {};
  final Map<BigInt, String> labels = {};
  ({String name, bool active}) profile = (name: '', active: false);
  Shape shape = Empty();
  final List<List<BigInt>> rows = [];

  void swapPair(BigInt first, String second) => pair = (second, first);

  void invertProfile(String name, {required bool active}) =>
      profile = (name: name, active: !active);

  void rotateShape(Shape source) =>
      shape = switch (source) {
        Rect(:final width, :final height) => Rect(height, width),
        _ => source,
      };
}

class ValuesDriver extends Driver {
  ValuesDriver(this._store);

  final Store _store;

  @override
  void step(String action, Picks picks) {
    switch (action) {
      case 'SetNumber':
        _store.number = picks['newNumber'].asInteger();
      case 'SetFlag':
        _store.flag = picks['newFlag'].asBool();
      case 'SetText':
        _store.text = picks['newText'].asString();
      case 'SwapPair':
        final [first, second] = picks['newPair'].asTuple();
        _store.swapPair(first.asInteger(), second.asString());
      case 'AddMembers':
        _store.members.addAll(picks['newMembers'].asSet().map((member) => member.asInteger()));
      case 'MergeLabels':
        picks['newLabels'].asMap().forEach(
          (key, label) => _store.labels[key.asInteger()] = label.asString(),
        );
      case 'InvertProfile':
        final profile = picks['newProfile'].asRecord();
        _store.invertProfile(profile['name'].asString(), active: profile['active'].asBool());
      case 'RotateShape':
        _store.rotateShape(_shape(picks['newShape'].asVariant()));
      case 'AppendRows':
        for (final row in picks['newRows'].asList()) {
          _store.rows.add([for (final number in row.asList()) number.asInteger()]);
        }
      default:
        throw ArgumentError.value(action, 'action');
    }
  }

  static Shape _shape(QuintVariant variant) {
    switch (variant.tag) {
      case 'Empty':
        return Empty();
      case 'Circle':
        return Circle(variant.value.asInteger());
      case 'Rect':
        final size = variant.value.asRecord();
        return Rect(size['width'].asInteger(), size['height'].asInteger());
      default:
        throw ArgumentError.value(variant, 'newShape');
    }
  }

  @override
  Map<String, QuintValue> project() => {
    'number': QuintInteger(_store.number),
    'flag': QuintBool(_store.flag),
    'text': QuintString(_store.text),
    'pair': QuintTuple([QuintString(_store.pair.$1), QuintInteger(_store.pair.$2)]),
    'members': QuintSet(_store.members.map(QuintInteger.new)),
    'labels': QuintMap(
      _store.labels.map((key, label) => MapEntry(QuintInteger(key), QuintString(label))),
    ),
    'profile': QuintRecord({
      'name': QuintString(_store.profile.name),
      'active': QuintBool(_store.profile.active),
    }),
    'shape': switch (_store.shape) {
      Empty() => QuintVariant('Empty'),
      Circle(:final radius) => QuintVariant('Circle', QuintInteger(radius)),
      Rect(:final width, :final height) => QuintVariant(
        'Rect',
        QuintRecord({'width': QuintInteger(width), 'height': QuintInteger(height)}),
      ),
    },
    'rows': QuintList(_store.rows.map((row) => QuintList(row.map(QuintInteger.new)))),
  };
}
