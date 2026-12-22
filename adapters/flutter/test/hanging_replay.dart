// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'package:quint_connector/replay.dart';
import 'package:test/test.dart';

import 'replays.dart';

/// Tests that `stop_test.dart` stops. The arguments are the port that the driver
/// connects to, and the time limit of the replay in seconds. With a third one, the path of
/// a stand-in for Quint, Quint hangs and not the driver.
void main(List<String> arguments) {
  test('hangs', () async {
    if (arguments.length == 3) {
      await replayGenerated(
        'pubspec.yaml',
        main: arguments[0],
        driver: DriverCommand.dart(counterDriver),
        quint: arguments[2],
      );
    }
    await replayFiles(
      ['$conformance/counter_0.itf.json'],
      driver: DriverCommand.dart('test/drivers/faulty_driver.dart', [
        'connect-and-hang',
        arguments[0],
      ]),
      options: const ReplayOptions(stepTimeout: Duration(minutes: 1)),
    );
  }, timeout: Timeout(Duration(seconds: int.parse(arguments[1]))));

  test('keeps the process alive', () => Future<void>.delayed(const Duration(minutes: 1)));
}
