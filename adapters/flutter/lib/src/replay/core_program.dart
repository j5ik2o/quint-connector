// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'dart:async';
import 'dart:collection';
import 'dart:convert';
import 'dart:io';

import 'package:test_api/scaffolding.dart';

import 'report.dart';
import 'windows_job.dart';

/// The environment variable that names the `quint-connector` program.
const cliVariable = 'QUINT_CONNECTOR_CLI';

const _howToFix =
    'Install it with\n'
    '  cargo install --git https://github.com/j5ik2o/quint-connector quint-connector-cli\n'
    'and put it on PATH, or set the environment variable $cliVariable or ReplayOptions.cli '
    'to its path.';

/// Finds the `quint-connector` program.
///
/// A setting that names no program is an error. It never falls back to the next place.
String findCore(String? setting, Map<String, String> environment) {
  if (setting != null) {
    return _require(setting, 'ReplayOptions.cli');
  }
  final variable = environment[cliVariable] ?? '';
  if (variable.isNotEmpty) {
    return _require(variable, 'the environment variable $cliVariable');
  }
  final name = Platform.isWindows ? 'quint-connector.exe' : 'quint-connector';
  for (var directory in (environment['PATH'] ?? '').split(Platform.isWindows ? ';' : ':')) {
    if (Platform.isWindows) {
      // Windows allows quotes around an entry.
      directory = directory.replaceAll('"', '');
    }
    final program = File('${directory.isEmpty ? '.' : directory}/$name');
    if (_isProgram(program)) {
      return program.absolute.path;
    }
  }
  throw ReplayNotRunException('cannot find quint-connector. $_howToFix');
}

String _require(String path, String source) {
  final program = File(path).absolute;
  return _isProgram(program)
      ? program.path
      : throw ReplayNotRunException(
        '$source names ${program.path}, which is not a program. $_howToFix',
      );
}

bool _isProgram(File file) {
  final stat = file.statSync();
  const execute = 0x49;
  return stat.type == FileSystemEntityType.file && (Platform.isWindows || stat.mode & execute != 0);
}

/// Runs the core to its end, and reads its report.
///
/// If the test ends first, for example at its time limit, this stops the core. The core
/// then stops Quint and the driver.
Future<ReplayReport> runCore(String program, List<String> arguments) async {
  final started = Completer<Process?>();
  var ended = false;
  var stopped = false;
  // Before the start, because this throws if the test has already been closed.
  addTearDown(() async {
    if (!ended) {
      stopped = true;
      final process = await started.future;
      if (process != null) {
        await _stop(process);
      }
    }
  });
  final Process process;
  try {
    process = await Process.start(program, arguments);
  } on ProcessException catch (error) {
    ended = true;
    started.complete(null);
    throw ReplayNotRunException('quint-connector does not start: $error');
  }
  started.complete(process);
  // At once, so that the processes that the core starts are in the job too.
  final job = Platform.isWindows ? WindowsJob.around(process.pid) : null;
  final watcher = Platform.isWindows ? null : await _stopWithThisProcess(process);
  await process.stdin.close();
  // Both pipes are read at the same time, because a full pipe stops the program.
  final report = process.stdout.expand((chunk) => chunk).toList();
  final errors = ListQueue<String>();
  final log = process.stderr
      .transform(const Utf8Decoder(allowMalformed: true))
      .transform(const LineSplitter())
      .listen((line) {
        print(line);
        if (errors.length == 50) {
          errors.removeFirst();
        }
        errors.add(line);
      });
  // Before the first wait, because a stream that has ended never completes this future.
  final logEnd = log.asFuture<void>();
  final exitCode = await process.exitCode;
  ended = true;
  // SIGKILL, because the watcher must not outlive the core. The system can reuse its ID.
  watcher?.kill(ProcessSignal.sigkill);
  job?.release();
  final output = await report;
  // A process that the driver left running on purpose can hold standard error.
  await logEnd.timeout(const Duration(seconds: 5), onTimeout: log.cancel);
  if (stopped) {
    throw ReplayNotRunException('the test ended before the replay, which was stopped.');
  }
  return readReport(exitCode, output, errors.join('\n'));
}

/// Stops [core], Quint, and the driver.
Future<void> _stop(Process core) async {
  if (Platform.isWindows) {
    // Windows has no signal that lets the core stop Quint and the driver itself.
    await Process.run('taskkill', ['/pid', '${core.pid}', '/t', '/f']);
    await _removeTracesOf(core.pid);
  } else {
    core.kill();
  }
  await core.exitCode;
}

/// Removes the traces that Quint was generating for a core that was just killed. The core
/// names their directory after its process ID.
Future<void> _removeTracesOf(int corePid) async {
  try {
    final name = RegExp('[/\\\\]quint-connector-$corePid-[^/\\\\]*\$');
    // All at once, because the system can give the ID to another process later.
    final directories = [
      for (final entry in Directory.systemTemp.listSync(followLinks: false))
        if (entry is Directory && name.hasMatch(entry.path)) entry,
    ];
    for (final directory in directories) {
      await _remove(directory);
    }
  } on FileSystemException catch (error) {
    print('quint-connector: cannot remove the generated traces: $error');
  }
}

/// Windows can need a moment to close the files of a killed process.
Future<void> _remove(Directory directory) async {
  for (var attempt = 1; ; attempt++) {
    try {
      return directory.deleteSync(recursive: true);
    } on FileSystemException {
      if (attempt == 20) rethrow;
      await Future<void>.delayed(const Duration(milliseconds: 100));
    }
  }
}

/// Stops [core] when this process ends in any way, also by SIGKILL, which `flutter test`
/// uses. The system then closes the pipe that the watcher reads.
///
/// This needs no signal handler, which would change how the code of the user reacts.
/// On Windows, a [WindowsJob] does this.
Future<Process> _stopWithThisProcess(Process core) =>
    Process.start('/bin/sh', ['-c', r'read -r _; kill "$1"', 'sh', '${core.pid}']);
