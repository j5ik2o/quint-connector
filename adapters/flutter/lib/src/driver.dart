// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'dart:async';
import 'dart:io';

import 'picks.dart';
import 'request_loop.dart';
import 'standard_output.dart';
import 'value.dart';

/// Connects one implementation to the specification, for one trace.
///
/// The driver decides nothing. It calls the implementation, and it shows the
/// state of the implementation in the shape of the specification.
abstract class Driver {
  /// Executes one action. Complete only when its effect is complete.
  ///
  /// Throw for anything that goes wrong. The core then fails the replay and
  /// reports the text of the exception.
  FutureOr<void> step(String action, Picks picks);

  /// The state of the implementation, with a value for each compared field.
  FutureOr<Map<String, QuintValue>> project();

  /// Releases the resources of this trace. The default does nothing.
  FutureOr<void> close() {}
}

/// Answers the requests of the core until it sends `shutdown`, and then ends the
/// process. The future never completes with a value.
///
/// Call it as the first statement of `main`:
///
/// ```dart
/// Future<void> main() => runDriver(
///   compareFields: ['count'],
///   knownActions: ['Increment', 'Decrement'],
///   init: (picks) => CounterDriver(),
/// );
/// ```
///
/// [compareFields] are the state variables that must match after every step, and
/// [knownActions] are the actions that [Driver.step] accepts. [init] runs at the
/// start of every trace, with the picks of state 0. It must create a new driver
/// and a new implementation.
///
/// Standard output belongs to the core. From this call on, what the program
/// prints goes to standard error, and reading [stdin] throws.
Future<void> runDriver({
  required List<String> compareFields,
  required List<String> knownActions,
  required FutureOr<Driver> Function(Picks picks) init,
}) async {
  final loop = RequestLoop(compareFields: compareFields, knownActions: knownActions, init: init);
  final requests = stdin;
  final log = stderr;
  final replies = takeStandardOutput();
  final exitCode = await IOOverrides.runZoned(
    () => runZoned(
      () => loop.run(requests, replies, log),
      zoneSpecification: ZoneSpecification(print: (_, _, _, line) => log.writeln(line)),
    ),
    stdout: () => log,
    stdin: () => throw UnsupportedError('standard input belongs to quint-connector'),
  );
  await log.flush();
  // A timer or a port that the implementation left open must not keep the process alive.
  exit(exitCode);
}
