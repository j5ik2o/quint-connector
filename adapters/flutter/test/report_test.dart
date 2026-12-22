// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'dart:convert';

import 'package:quint_connector/replay.dart';
import 'package:quint_connector/src/replay/report.dart' show readReport;
import 'package:test/test.dart';

const pass =
    '{"outcome": "pass", "seed": "0x51ab", "traces": [{"trace_index": 0, "steps_checked": 1}]}';

ReplayReport read(int exitCode, String report) =>
    readReport(exitCode, utf8.encode(report), 'the last message');

Matcher throwsNotRun(String text) =>
    throwsA(isA<ReplayNotRunException>().having((e) => e.message, 'message', contains(text)));

void main() {
  test('reads a pass', () {
    final report = read(0, pass);
    expect(report.traces, [(index: 0, stepsChecked: 1)]);
    expect(report.seed, '0x51ab');
  });

  test('a run without a report shows what the core said', () {
    for (final exitCode in [0, 1, 2]) {
      expect(() => read(exitCode, '\n'), throwsNotRun('the last message'));
    }
  });

  group('a report that does not fit the exit code, or is not a report, is no result:', () {
    for (final (exitCode, report) in [
      (0, 'trace 0: pass (1 steps checked)'),
      (0, '{}'),
      (0, '[]'),
      (0, '{"outcome": "other"}'),
      (0, '{"outcome": "pass"}'),
      (0, '{"outcome": "pass", "traces": []}'),
      (0, '{"outcome": "pass", "traces": [{"trace_index": 0}]}'),
      (0, '{"outcome": "pass", "traces": [{"trace_index": 0, "steps_checked": -1}]}'),
      (0, '{"outcome": "fail", "failure": {"kind": "DriverError", "reason": "x"}}'),
      (0, '$pass$pass'),
      (1, pass),
      (-9, pass),
      (1, '{"outcome": "fail"}'),
      (1, '{"outcome": "fail", "failure": {"kind": "Other", "reason": "x"}}'),
      (1, '{"outcome": "fail", "failure": {"kind": "DriverError"}}'),
      (1, '{"outcome": "fail", "failure": {"kind": "DriverError", "reason": 1}}'),
    ]) {
      test('$exitCode $report', () => expect(() => read(exitCode, report), throwsNotRun(report)));
    }
  });

  group('describes', () {
    for (final (failure, message) in [
      (
        '"kind": "Divergence", "trace_index": 0, "step_index": 3, "action": "Add", "field": "a", '
            '"expected": {"#map": [["k", {"#bigint": "1"}]]}, "actual": [true]',
        'trace 0 step 3 action Add: field a diverged: expected Map("k" -> 1), actual [true]',
      ),
      (
        '"kind": "MissingField", "trace_index": 0, "step_index": 3, "action": "Add", '
            '"field": "a", "missing_from": "Implementation"',
        'trace 0 step 3 action Add: field a is missing from the implementation state',
      ),
      (
        '"kind": "UnknownAction", "trace_index": 0, "step_index": 3, "action": "Add"',
        'trace 0 step 3 action Add: the action is not in the known actions of the driver',
      ),
      (
        '"kind": "UnreadableStep", "trace_index": 0, "step_index": 3, "reason": "no action"',
        'trace 0 step 3: the state is unreadable: no action',
      ),
      ('"kind": "EmptyTrace", "trace_index": 0', 'trace 0: the trace has no states'),
      ('"kind": "InvalidConfig", "reason": "no fields"', 'invalid config: no fields'),
      ('"kind": "DriverError", "reason": "no start"', 'driver error: no start'),
    ]) {
      test(message, () {
        final report = '{"outcome": "fail", "seed": "0x1", "failure": {$failure}}';
        expect(
          () => read(1, report),
          throwsA(isA<ReplayFailedException>().having((e) => '$e', 'text', '$message (seed 0x1)')),
        );
      });
    }
  });
}
