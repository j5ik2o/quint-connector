// SPDX-License-Identifier: Apache-2.0 OR MIT

@Timeout(Duration(minutes: 1))
library;

import 'dart:io';

import 'package:quint_connector/replay.dart';
import 'package:test/test.dart';

/// Runs a replay that hangs in a process of its own, and expects that the driver ends
/// after [stop], long before the time limit of the core.
Future<void> expectStopped({
  required int timeLimit,
  required void Function(Process test) stop,
  List<String> terminal = const [],
}) async {
  final server = await ServerSocket.bind(InternetAddress.loopbackIPv4, 0);
  addTearDown(server.close);
  final dart = DriverCommand.dart('test/hanging_replay.dart', ['${server.port}', '$timeLimit']);
  final command = [
    if (terminal.isNotEmpty) ...[dart.program, ...terminal],
    dart.program,
    ...dart.arguments,
  ];
  final test = await Process.start(command.first, command.sublist(1));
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

void main() {
  test('a test that reaches its time limit stops the driver', () async {
    await expectStopped(timeLimit: 12, stop: (_) {});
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
