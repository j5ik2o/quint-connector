// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'dart:convert';
import 'dart:io';

import 'package:quint_connector/replay.dart';
import 'package:quint_connector/src/value_codec.dart';
import 'package:test/test.dart';

import 'replays.dart';

/// Both suites of `spec/conformance/README.md`, through the real core.
void main() {
  for (final (name, directory, size) in [
    ('counter', conformance, 10),
    ('values', '$conformance/values', 3),
  ]) {
    group(name, () {
      final expected =
          jsonDecode(File('$directory/expected.json').readAsStringSync()) as Map<String, dynamic>;
      final records = (expected['traces'] as List).cast<Map<String, dynamic>>();
      final driver = 'test/drivers/${name}_driver.dart';

      test('the driver declares the scope and the actions of the suite', () async {
        final dart = DriverCommand.dart(driver);
        final process = await Process.start(dart.program, dart.arguments);
        process.stdin.writeln('{"op": "hello", "protocol_version": 1}\n{"op": "shutdown"}');
        final replies = await process.stdout.transform(utf8.decoder).join();
        expect(jsonDecode(replies.split('\n').first), {
          'ok': true,
          'protocol_version': 1,
          'compare_fields': expected['compare_fields'],
          'known_actions': expected['known_actions'],
        });
        expect(await process.exitCode, 0);
      });

      test('the correct driver passes every trace in one run', () async {
        final report = await replayFiles([
          for (final record in records) '$directory/${record['file']}',
        ], driver: DriverCommand.dart(driver));
        expect(records, hasLength(size));
        expect(report.traces, [
          for (final (index, record) in records.indexed)
            (index: index, stepsChecked: (record['correct'] as Map)['steps_checked']),
        ]);
      });

      // Every record needs a run of its own, because a run ends at the first failure.
      for (final (index, record) in records.indexed) {
        test('the broken driver fails as recorded for ${record['file']}', () async {
          final broken = record['broken'] as Map<String, dynamic>;
          expect(broken['outcome'], 'fail');
          expect(broken['trace_index'], index);
          final failure = await failureOf(
            replayFiles([
              '$directory/${record['file']}',
            ], driver: DriverCommand.dart(driver, ['--broken'])),
          );
          expect(
            {
              'outcome': 'fail',
              'kind': failure.kind,
              'trace_index': index + failure.traceIndex!,
              'step_index': failure.stepIndex,
              'action': failure.action,
              'field': failure.field,
              'expected': valueToJson(failure.expected!),
              'actual': valueToJson(failure.actual!),
            },
            // Every recorded value is an integer, which has only one spelling.
            broken,
          );
        });
      }
    });
  }

  test('new traces of the counter pass, and the broken counter fails with the seed', () async {
    Future<ReplayReport> replay(List<String> arguments) => replayGenerated(
      '$conformance/counter.qnt',
      main: 'counter',
      traceCount: 4,
      driver: DriverCommand.dart(counterDriver, arguments),
      options: const ReplayOptions(seed: '0x51ab'),
    );
    final report = await replay([]);
    expect(report.traces, hasLength(4));
    expect(report.seed, '0x51ab');
    final failure = await failureOf(replay(['--broken']));
    expect((failure.kind, failure.seed), ('Divergence', '0x51ab'));
  }, tags: 'quint');
}
