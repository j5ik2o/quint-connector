// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'package:quint_connector/replay.dart';

const conformance = '../../spec/conformance';
const counterDriver = 'test/drivers/counter_driver.dart';

Future<ReplayFailure> failureOf(Future<ReplayReport> replay) async {
  try {
    await replay;
  } on ReplayFailedException catch (exception) {
    return exception.failure;
  }
  throw StateError('the replay passed');
}
