// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'dart:async';
import 'dart:io';

import 'package:quint_connector/replay.dart';
import 'package:quint_connector/src/replay/core_program.dart' show findCore, runCore;
import 'package:quint_connector/src/replay/driver_command.dart' show findDart;
import 'package:test/test.dart';

import 'replays.dart';

const trace = '$conformance/counter_0.itf.json';

Matcher throwsNotRun(String text) =>
    throwsA(isA<ReplayNotRunException>().having((e) => e.message, 'message', contains(text)));

Future<ReplayReport> replayFaulty(List<String> arguments, [ReplayOptions? options]) => replayFiles(
  [trace],
  driver: DriverCommand.dart('test/drivers/faulty_driver.dart', arguments),
  options: options ?? const ReplayOptions(),
);

void main() {
  final cli = findCore(null, Platform.environment);
  final onlyPosix = Platform.isWindows ? 'the operating system has no protection for this' : null;
  late Directory directory;
  setUp(() => directory = Directory.systemTemp.createTempSync('quint connector '));
  tearDown(() => directory.deleteSync(recursive: true));

  group('the driver process', () {
    test('keeps print and stdout away from the replies, and ends in spite of a timer', () async {
      expect((await replayFaulty(['print'])).traces, hasLength(1));
    });

    test('keeps isolates and child processes away from the replies', () async {
      expect((await replayFaulty(['print-elsewhere'])).traces, hasLength(1));
    }, skip: onlyPosix);

    // Otherwise the core waits for the end of the replies until the time limit.
    test('does not pass the replies on to a child process that keeps running', () async {
      final report = await replayFaulty([
        'leave-child',
      ], const ReplayOptions(stepTimeout: Duration(seconds: 3)));
      expect(report.traces, hasLength(1));
    }, skip: onlyPosix);

    test('can write a lot to standard error', () async {
      expect((await replayFaulty(['flood'])).traces, hasLength(1));
    });

    for (final behaviour in ['stream', 'stream-to-stderr']) {
      test('passes while the implementation still writes: $behaviour', () async {
        expect((await replayFaulty([behaviour])).traces, hasLength(1));
      });
    }

    test('reports what the implementation throws while it still writes', () async {
      final failure = await failureOf(replayFaulty(['stream-and-throw']));
      expect('$failure', 'trace 0 step 1 action Decrement: driver error: the reason');
    });

    test('does not give the requests to the implementation', () async {
      final failure = await failureOf(replayFaulty(['read']));
      expect(failure.reason, contains('standard input belongs to quint-connector'));
    });

    test('reports what the implementation throws', () async {
      final failure = await failureOf(replayFaulty(['throw', 'no more "stock"']));
      expect('$failure', 'trace 0 step 1 action Decrement: driver error: no more "stock"');
    });

    test('reports a set with a repeated element in the state', () async {
      final failure = await failureOf(replayFaulty(['repeat-element']));
      expect(
        '$failure',
        'trace 0 step 0 action init: driver error: '
            'Invalid argument(s) (elements): a set must not contain 7 twice',
      );
    });

    test('ends after an asynchronous error that nobody handles', () async {
      final failure = await failureOf(
        replayFaulty(['throw-later'], const ReplayOptions(stepTimeout: Duration(minutes: 5))),
      );
      expect((failure.kind, failure.stepIndex), ('DriverError', 1));
    });

    test('is stopped by the core after the time limit', () async {
      final failure = await failureOf(
        replayFaulty(['hang'], const ReplayOptions(stepTimeout: Duration(milliseconds: 200))),
      );
      expect((failure.kind, failure.stepIndex), ('DriverError', 1));
    });
  });

  test('a replay outside a test is an error, because nothing would stop it', () async {
    // The error is caught in the root zone, because it cannot leave its error zone.
    final error = await Zone.root.run(
      () => replayFiles(
        [trace],
        driver: DriverCommand.dart(counterDriver),
      ).then<Object?>((_) => null, onError: (Object error) => error),
    );
    expect(error, isStateError);
  });

  test('the options reach the core', () async {
    final report = await replayFiles(
      [trace, trace],
      driver: DriverCommand.dart(counterDriver),
      options: const ReplayOptions(
        seed: '0x51ab',
        initTimeout: Duration(seconds: 20),
        restartPerTrace: true,
      ),
    );
    expect(report.seed, '0x51ab');
    expect(report.traces, hasLength(2));
    await expectLater(
      replayFaulty([], const ReplayOptions(initTimeout: Duration.zero)),
      throwsNotRun('--init-timeout-ms'),
    );
  });

  test('without a trace there is no pass', () async {
    final driver = DriverCommand.dart(counterDriver);
    await expectLater(replayFiles([], driver: driver), throwsNotRun('--trace is required'));
    await expectLater(replayFiles([directory.path], driver: driver), throwsNotRun('.itf.json'));
    await expectLater(
      replayFiles(['${directory.path}/missing.itf.json'], driver: driver),
      throwsNotRun('missing.itf.json'),
    );
  });

  test('a replay ends with the core, without the wait for a process that is left', () async {
    final time = Stopwatch()..start();
    await expectLater(runCore(cli, ['replay-file']), throwsNotRun('--driver-cmd is required'));
    expect(time.elapsed, lessThan(const Duration(seconds: 4)));
  });

  test('every path can contain spaces and quotes', () async {
    final odd = Directory("${directory.path}/it's a directory")..createSync();
    final program = File(cli).copySync('${odd.path}/${File(cli).uri.pathSegments.last}');
    final oddTrace = File(trace).copySync('${odd.path}/a trace.itf.json');
    final driver = File('${odd.path}/driver.dart')
      ..writeAsStringSync("export '${File(counterDriver).absolute.uri}';");
    // A copy outside of the package does not find its dependencies by itself.
    final packages = File('.dart_tool/package_config.json').absolute.path;
    final dart = DriverCommand.dart('');
    final report = await replayFiles(
      [oddTrace.path],
      driver: DriverCommand(dart.program, ['--packages=$packages', driver.path]),
      options: ReplayOptions(cli: program.path),
    );
    expect(report.traces, [(index: 0, stepsChecked: 10)]);
  });

  test('the driver command follows the quoting rules of the protocol', () {
    const command = DriverCommand(r'C:\Program Files\dart.exe', ['', "it's", 'say "hi"']);
    expect('$command', '\'C:\\Program Files\\dart.exe\' \'\' \'it\'"\'"\'s\' \'say "hi"\'');
  });

  group('the core', () {
    File program(String name) {
      final parent = Directory('${directory.path}/$name')..createSync();
      return File(cli).copySync('${parent.path}/${File(cli).uri.pathSegments.last}');
    }

    test('comes from the option, then the variable, then PATH', () {
      final option = program('option').path;
      final variable = program('variable').path;
      final onPath = program('path');
      final separator = Platform.isWindows ? ';' : ':';
      final path = '${directory.path}$separator${onPath.parent.path}';
      String same(String path) => File(path).resolveSymbolicLinksSync();
      final environment = {'QUINT_CONNECTOR_CLI': variable, 'PATH': path};
      expect(same(findCore(option, environment)), same(option));
      expect(same(findCore(null, environment)), same(variable));
      expect(same(findCore(null, {'PATH': path})), same(onPath.path));
    });

    test('is never replaced by another one if a setting is wrong', () {
      final path = {'PATH': program('path').parent.path};
      expect(() => findCore('missing', path), throwsNotRun('ReplayOptions.cli names'));
      expect(
        () => findCore(null, {...path, 'QUINT_CONNECTOR_CLI': directory.path}),
        throwsNotRun('QUINT_CONNECTOR_CLI names'),
      );
      expect(() => findCore(null, {}), throwsNotRun('cargo install'));
    });
  });

  test('a program that cannot run Dart files is not used as dart', () {
    expect(() => findDart('/build/my_test', {}), throwsUnsupportedError);
    expect(() => findDart('/engine/flutter_tester', {}), throwsUnsupportedError);
  });
}
