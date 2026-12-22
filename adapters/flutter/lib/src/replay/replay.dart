// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'dart:io';

import 'core_program.dart';
import 'driver_command.dart';
import 'report.dart';

/// Settings of a replay. A setting that is null has the default of the core.
final class ReplayOptions {
  /// Creates the settings.
  const ReplayOptions({
    this.cli,
    this.seed,
    this.initTimeout,
    this.stepTimeout,
    this.restartPerTrace = false,
  });

  /// The path of the `quint-connector` program. Without it, the environment
  /// variable `QUINT_CONNECTOR_CLI` names the program, and otherwise it is looked
  /// up on `PATH`.
  final String? cli;

  /// The seed, for example `0x51ab`. [replayGenerated] creates the traces from it.
  /// [replayFiles] only shows it in the report.
  final String? seed;

  /// Limits the start of the driver, and each `init`. The default is 30 seconds.
  final Duration? initTimeout;

  /// Limits each step, and the shutdown of the driver. The default is 10 seconds.
  final Duration? stepTimeout;

  /// Starts a new driver process for every trace. Use this if the implementation
  /// cannot be reset within a process.
  final bool restartPerTrace;
}

/// Replays recorded traces against a driver. This does not need Quint.
///
/// ```dart
/// test('the counter follows the specification', () async {
///   await replayFiles(['test/traces'], driver: DriverCommand.dart('test/counter_driver.dart'));
/// });
/// ```
///
/// [traces] are files, or directories with files that end in `.itf.json`. A
/// relative path starts at the working directory, which is the root of the package
/// in `dart test` and `flutter test`.
///
/// The future completes only if the core exits with code 0 and reports a pass of at
/// least one trace. It fails with a [ReplayFailedException] if the core found a
/// problem, and with a [ReplayNotRunException] if there is no result.
///
/// Call this only from a test, `setUp`, or `setUpAll`. When the test ends before the
/// replay, for example at its time limit, the replay stops.
Future<ReplayReport> replayFiles(
  Iterable<String> traces, {
  required DriverCommand driver,
  ReplayOptions options = const ReplayOptions(),
}) => _replay(
  'replay-file',
  [
    for (final trace in traces) ...['--trace', trace],
  ],
  driver,
  options,
);

/// Generates new traces with Quint, and replays them against a driver.
///
/// This needs the pinned version of Quint. [spec] is a `.qnt` file, and [main] is
/// its main module. [quint] is the Quint program, if it is not `quint` on `PATH`.
/// The result is the same as for [replayFiles].
Future<ReplayReport> replayGenerated(
  String spec, {
  required String main,
  required DriverCommand driver,
  int? maxSamples,
  int? maxSteps,
  int? traceCount,
  String? quint,
  ReplayOptions options = const ReplayOptions(),
}) => _replay(
  'run',
  [
    ...['--spec', spec],
    ...['--main', main],
    ..._option('--max-samples', maxSamples),
    ..._option('--max-steps', maxSteps),
    ..._option('--n-traces', traceCount),
    ..._option('--quint', quint),
  ],
  driver,
  options,
);

Future<ReplayReport> _replay(
  String command,
  List<String> arguments,
  DriverCommand driver,
  ReplayOptions options,
) async => runCore(findCore(options.cli, Platform.environment), [
  command,
  ...arguments,
  ...['--driver-cmd', '$driver'],
  '--json',
  ..._option('--seed', options.seed),
  ..._option('--init-timeout-ms', options.initTimeout?.inMilliseconds),
  ..._option('--step-timeout-ms', options.stepTimeout?.inMilliseconds),
  if (options.restartPerTrace) '--restart-per-trace',
]);

List<String> _option(String name, Object? value) => value == null ? const [] : [name, '$value'];
