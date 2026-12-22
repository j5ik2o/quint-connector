// SPDX-License-Identifier: Apache-2.0 OR MIT

import '../invalid_value_exception.dart';
import '../json.dart';
import '../value.dart';
import '../value_codec.dart';

/// The report of a replay that passed.
final class ReplayReport {
  /// Creates the report.
  ReplayReport(List<TraceReport> traces, {this.seed}) : traces = List.unmodifiable(traces);

  /// One element for each trace, in replay order. It is never empty.
  final List<TraceReport> traces;

  /// The seed of the traces, if it is known.
  final String? seed;
}

/// One trace that passed: its position in the run, and the number of compared
/// states without the initial state.
typedef TraceReport = ({int index, int stepsChecked});

/// The report of a replay that failed (`spec/sidecar-protocol.md` section 5.2).
///
/// A part that does not apply to the failure is null.
final class ReplayFailure {
  /// Creates the report.
  ReplayFailure({
    required this.kind,
    this.traceIndex,
    this.stepIndex,
    this.action,
    this.field,
    this.expected,
    this.actual,
    this.missingFrom,
    this.reason,
    this.seed,
  });

  /// For example `Divergence`, `MissingField`, or `DriverError`.
  final String kind;

  /// The position of the trace in the run, from 0.
  final int? traceIndex;

  /// The state of the trace. State 0 is the initial state.
  final int? stepIndex;

  /// The action of that state.
  final String? action;

  /// The compared field that differs or is missing.
  final String? field;

  /// The value of the field in the specification.
  final QuintValue? expected;

  /// The value of the field in the implementation.
  final QuintValue? actual;

  /// `Specification`, `Implementation`, or `Both`.
  final String? missingFrom;

  /// The reason that the core or the driver gave.
  final String? reason;

  /// The seed of the traces, if it is known.
  final String? seed;

  /// Describes the failure in one line.
  @override
  String toString() {
    final position = [
      if (traceIndex != null) 'trace $traceIndex',
      if (stepIndex != null) 'step $stepIndex',
      if (action != null) 'action $action',
    ].join(' ');
    return [
      if (position.isNotEmpty) '$position:',
      if (field != null) 'field $field',
      switch (kind) {
        'Divergence' => 'diverged: expected $expected, actual $actual',
        'MissingField' => switch (missingFrom) {
          'Specification' => 'is missing from the specification state',
          'Implementation' => 'is missing from the implementation state',
          _ => 'is missing from both states',
        },
        'UnknownAction' => 'the action is not in the known actions of the driver',
        'EmptyTrace' => 'the trace has no states',
        'UnreadableStep' => 'the state is unreadable: $reason',
        'InvalidConfig' => 'invalid config: $reason',
        _ => 'driver error: $reason',
      },
      if (seed != null) '(seed $seed)',
    ].join(' ');
  }
}

/// The core found a problem: a state that differs, or a driver that failed.
final class ReplayFailedException implements Exception {
  /// Creates the exception.
  ReplayFailedException(this.failure);

  /// The parts of the report, for a test that expects a failure.
  final ReplayFailure failure;

  @override
  String toString() => '$failure';
}

/// There is no result, for example because the core or a trace is missing.
///
/// It is not a [ReplayFailedException], so a test that expects a broken
/// implementation to fail does not accept it.
final class ReplayNotRunException implements Exception {
  /// Creates the exception.
  ReplayNotRunException(this.message);

  /// What prevented the replay.
  final String message;

  @override
  String toString() => message;
}

/// Reads the `--json` report. Only a pass with exit code 0 returns.
ReplayReport readReport(int exitCode, List<int> output, String errors) {
  if (output.every((byte) => byte <= 0x20)) {
    throw ReplayNotRunException(
      'quint-connector stopped before the replay, with exit code $exitCode.\n$errors',
    );
  }
  final ReplayFailure failure;
  try {
    final report = _object(parseJson(output));
    final seed = _optional(report, 'seed', _string);
    switch (report['outcome']) {
      case 'pass' when exitCode == 0:
        return ReplayReport(_traces(report['traces']), seed: seed);
      case 'fail' when exitCode != 0:
        failure = _failure(_object(report['failure']), seed);
      default:
        throw InvalidValueException('the outcome does not fit the exit code');
    }
  } on InvalidValueException catch (error) {
    throw ReplayNotRunException(
      'the report of quint-connector is unreadable: $error. '
      'Install the version of quint-connector that belongs to this library.\n'
      'Exit code $exitCode, report: ${String.fromCharCodes(output).trim()}\n$errors',
    );
  }
  throw ReplayFailedException(failure);
}

List<TraceReport> _traces(Object? json) {
  if (json is! List || json.isEmpty) {
    throw InvalidValueException('a pass without a trace');
  }
  return [
    for (final trace in json.map(_object))
      (index: _position(trace['trace_index']), stepsChecked: _position(trace['steps_checked'])),
  ];
}

const _requiredParts = {
  'Divergence': ['trace_index', 'step_index', 'action', 'field', 'expected', 'actual'],
  'MissingField': ['trace_index', 'step_index', 'action', 'field', 'missing_from'],
  'UnknownAction': ['trace_index', 'step_index', 'action'],
  'UnreadableStep': ['trace_index', 'step_index', 'reason'],
  'EmptyTrace': ['trace_index'],
  'InvalidConfig': ['reason'],
  'DriverError': ['reason'],
};

ReplayFailure _failure(JsonObject json, String? seed) {
  final kind = _string(json['kind']);
  final required = _requiredParts[kind];
  if (required == null || !required.every(json.containsKey)) {
    throw InvalidValueException('not a failure that this library knows: ${showJson(json)}');
  }
  return ReplayFailure(
    kind: kind,
    traceIndex: _optional(json, 'trace_index', _position),
    stepIndex: _optional(json, 'step_index', _position),
    action: _optional(json, 'action', _string),
    field: _optional(json, 'field', _string),
    expected: _optional(json, 'expected', valueFromJson),
    actual: _optional(json, 'actual', valueFromJson),
    missingFrom: _optional(json, 'missing_from', _string),
    reason: _optional(json, 'reason', _string),
    seed: seed,
  );
}

T? _optional<T>(JsonObject json, String key, T Function(Object?) read) =>
    json.containsKey(key) ? read(json[key]) : null;

JsonObject _object(Object? json) =>
    json is JsonObject ? json : throw InvalidValueException('not an object: ${showJson(json)}');

String _string(Object? json) =>
    json is String ? json : throw InvalidValueException('not a string: ${showJson(json)}');

int _position(Object? json) {
  final position = json is JsonNumber ? int.tryParse(json.text) : null;
  if (position == null || position < 0) {
    throw InvalidValueException('not a position: ${showJson(json)}');
  }
  return position;
}
