// SPDX-License-Identifier: Apache-2.0 OR MIT

@Timeout(Duration(minutes: 1))
library;

import 'dart:io';

import 'package:quint_connector/replay.dart';
import 'package:test/test.dart';

/// Runs a replay that hangs in a process of its own, and expects that the driver, or
/// [quint] if there is one, ends after [stop], long before the time limit of the core.
Future<void> expectStopped({
  required int timeLimit,
  required void Function(Process test) stop,
  List<String> terminal = const [],
  String? quint,
  Map<String, String> environment = const {},
}) async {
  final server = await ServerSocket.bind(InternetAddress.loopbackIPv4, 0);
  addTearDown(server.close);
  final dart = DriverCommand.dart('test/hanging_replay.dart', [
    '${server.port}',
    '$timeLimit',
    if (quint != null) quint,
  ]);
  final command = [
    if (terminal.isNotEmpty) ...[dart.program, ...terminal],
    dart.program,
    ...dart.arguments,
  ];
  final test = await Process.start(command.first, command.sublist(1), environment: environment);
  addTearDown(() => test.kill(ProcessSignal.sigkill));
  final output = StringBuffer();
  test.stdout.transform(systemEncoding.decoder).listen(output.write);
  test.stderr.transform(systemEncoding.decoder).listen(output.write);

  final driver = await server.first.timeout(
    const Duration(seconds: 40),
    onTimeout: () => fail('the driver did not start:\n$output'),
  );
  stop(test);
  // The driver never writes, so the stream ends when its process ends.
  await driver
      .drain<void>()
      .catchError((Object _) {}, test: (error) => error is SocketException)
      .timeout(
        Duration(seconds: timeLimit.clamp(0, 15) + 5),
        onTimeout: () => fail('the driver still runs:\n$output'),
      );
}

/// Creates a program that runs `hanging_quint.dart`.
Future<String> _hangingQuint(Directory directory) async {
  final dart = DriverCommand.dart('x').program;
  final script = File('test/drivers/hanging_quint.dart').absolute.path;
  final program = File('${directory.path}/${Platform.isWindows ? 'quint.cmd' : 'quint'}');
  await program.writeAsString(
    Platform.isWindows ? '@"$dart" "$script" %*\r\n' : '#!/bin/sh\nexec "$dart" "$script" "\$@"\n',
  );
  if (!Platform.isWindows) {
    await Process.run('chmod', ['+x', program.path]);
  }
  return program.path;
}

void main() {
  test('a test that reaches its time limit stops the driver', () async {
    await expectStopped(timeLimit: 12, stop: (_) {});
  });

  test('a test that reaches its time limit stops Quint and leaves no trace', () async {
    final directory = await Directory.systemTemp.createTemp('stop test ');
    addTearDown(() => directory.delete(recursive: true));
    int traces() =>
        directory.listSync().where((entry) => entry.path.contains('quint-connector-')).length;

    await expectStopped(
      timeLimit: 15,
      stop: (_) => expect(traces(), 1),
      quint: await _hangingQuint(directory),
      environment: {
        for (final name in ['TMPDIR', 'TMP', 'TEMP']) name: directory.path,
      },
    );
    for (var i = 0; i < 50 && traces() > 0; i++) {
      await Future<void>.delayed(const Duration(milliseconds: 100));
    }
    expect(traces(), 0);
  });

  test('Ctrl+C stops the driver', () async {
    await expectStopped(
      timeLimit: 600,
      stop: (terminal) => terminal.stdin.writeln(),
      terminal: ['test/ctrl_c.dart'],
    );
  }, skip: Platform.isWindows ? null : 'SIGINT stands for Ctrl+C');

  // Windows has no signals. There, each of them ends the process at once.
  for (final signal in [
    if (!Platform.isWindows) ...[ProcessSignal.sigint, ProcessSignal.sigterm],
    ProcessSignal.sigkill,
  ]) {
    test('the end of the test process by $signal stops the driver', () async {
      await expectStopped(timeLimit: 600, stop: (test) => test.kill(signal));
    });
  }
}
