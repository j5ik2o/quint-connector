// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'dart:ffi';
import 'dart:io';

@Native<Int Function(Int, Int, VarArgs<(Int,)>)>(symbol: 'fcntl')
external int _fcntl(int descriptor, int command, int argument);

@Native<Int Function(Int, Int)>(symbol: 'dup2')
external int _dup2(int from, int to);

const _stdout = 1;
const _stderr = 2;

/// Returns a sink for the replies, and sends everything else that writes to
/// standard output to standard error.
///
/// On Linux and macOS this happens in the operating system. It therefore also
/// covers other isolates, native code, and child processes, which no zone can
/// reach. On other systems the caller can only redirect the code of its zone.
IOSink takeStandardOutput() {
  // F_DUPFD_CLOEXEC: a child process must not keep the pipe to the core open.
  final int duplicate;
  if (Platform.isLinux) {
    duplicate = 1030;
  } else if (Platform.isMacOS) {
    duplicate = 67;
  } else {
    return stdout;
  }
  final descriptor = _fcntl(_stdout, duplicate, _stderr + 1);
  if (descriptor < 0 || _dup2(_stderr, _stdout) < 0) {
    throw StateError('cannot redirect standard output');
  }
  return File('/dev/fd/$descriptor').openWrite(mode: FileMode.writeOnly);
}
