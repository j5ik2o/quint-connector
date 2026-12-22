// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'dart:io';

/// Stands in for Quint. It starts a trace, connects to the port that `--main` names, and
/// never ends.
Future<void> main(List<String> arguments) async {
  if (arguments.first == '--version') {
    print(File.fromUri(Platform.script.resolve('../../../../QUINT_VERSION')).readAsStringSync());
    return;
  }
  String option(String name) => arguments[arguments.indexOf(name) + 1];
  // The file stays open, because Windows does not remove an open file.
  final trace = File(option('--out-itf').replaceFirst('{seq}', '0')).openSync(mode: FileMode.write);
  trace.writeStringSync('{');
  await Socket.connect(InternetAddress.loopbackIPv4, int.parse(option('--main')));
  await Future<void>.delayed(const Duration(days: 1));
  trace.closeSync();
}
