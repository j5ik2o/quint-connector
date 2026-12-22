// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'dart:ffi';
import 'dart:io';

@Native<Int32 Function()>(symbol: 'FreeConsole')
external int _freeConsole();

@Native<Int32 Function()>(symbol: 'AllocConsole')
external int _allocConsole();

@Native<Int32 Function(Pointer<Void>, Int32)>(symbol: 'SetConsoleCtrlHandler')
external int _setConsoleCtrlHandler(Pointer<Void> handler, int add);

@Native<Int32 Function(Uint32, Uint32)>(symbol: 'GenerateConsoleCtrlEvent')
external int _generateConsoleCtrlEvent(int event, int group);

/// Stands in for a terminal on Windows: runs the arguments as a command in a console of
/// its own, and presses Ctrl+C there for each line that it reads.
Future<void> main(List<String> command) async {
  _freeConsole();
  _allocConsole();
  // A process passes on whether it ignores Ctrl+C, and the parent of this one can ignore it.
  _setConsoleCtrlHandler(nullptr, 0);
  final program = await Process.start(
    command.first,
    command.skip(1).toList(),
    mode: ProcessStartMode.inheritStdio,
  );
  _setConsoleCtrlHandler(nullptr, 1);
  stdin.listen((_) {
    if (_generateConsoleCtrlEvent(0, 0) == 0) stderr.writeln('cannot press Ctrl+C');
  });
  final exitCode = await program.exitCode;
  stderr.writeln('the program ended with $exitCode');
  exit(0);
}
