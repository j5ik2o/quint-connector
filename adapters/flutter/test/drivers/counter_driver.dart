// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'package:quint_connector/quint_connector.dart';

/// The driver of the `counter` suite in `spec/conformance/README.md`.
Future<void> main(List<String> arguments) => runDriver(
  compareFields: ['count'],
  knownActions: ['Increment', 'Decrement'],
  init: (picks) => CounterDriver(broken: arguments.contains('--broken')),
);

class Counter {
  BigInt count = BigInt.zero;

  void add(BigInt amount) => count += amount;
}

class CounterDriver extends Driver {
  CounterDriver({required this.broken});

  final bool broken;
  final _counter = Counter();

  @override
  void step(String action, Picks picks) {
    final amount = picks['amount'].asInteger();
    switch (action) {
      case 'Increment':
        _counter.add(broken ? amount + BigInt.one : amount);
      case 'Decrement':
        _counter.add(-amount);
      default:
        throw ArgumentError.value(action, 'action');
    }
  }

  @override
  Map<String, QuintValue> project() => {'count': QuintInteger(_counter.count)};
}
