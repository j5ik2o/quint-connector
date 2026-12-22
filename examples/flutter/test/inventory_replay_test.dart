// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'package:flutter_test/flutter_test.dart';
import 'package:quint_connector/replay.dart';

const traces = ['../inventory/traces'];
const driver = 'test/inventory_driver.dart';

/// Replays the shared inventory traces against the Dart inventory.
void main() {
  test('the inventory follows the specification', () async {
    final report = await replayFiles(traces, driver: DriverCommand.dart(driver));

    // The call above fails the test if a state differs. This makes sure that no trace is missing.
    expect(report.traces, [
      (index: 0, stepsChecked: 20),
      (index: 1, stepsChecked: 20),
      (index: 2, stepsChecked: 20),
    ]);
  });

  test('cancelling twice is caught when it returns the units twice', () async {
    final replay = replayFiles(traces, driver: DriverCommand.dart(driver, ['--broken']));

    await expectLater(
      replay,
      throwsA(
        isA<ReplayFailedException>().having(
          (exception) => '$exception',
          'message',
          'trace 0 step 15 action Cancel: field available diverged: '
              'expected Map("keyboard" -> 3, "mouse" -> 8), '
              'actual Map("keyboard" -> 3, "mouse" -> 9)',
        ),
      ),
    );
  });
}
