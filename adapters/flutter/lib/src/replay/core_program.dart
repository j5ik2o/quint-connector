// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'dart:async';
import 'dart:collection';
import 'dart:convert';
import 'dart:io';

import 'report.dart';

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
Future<ReplayReport> runCore(String program, List<String> arguments) async {
  final Process process;
  try {
    process = await Process.start(program, arguments);
  } on ProcessException catch (error) {
    throw ReplayNotRunException('quint-connector does not start: $error');
  }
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
  final output = await report;
  // A process that the driver left running on purpose can hold standard error.
  await logEnd.timeout(const Duration(seconds: 5), onTimeout: log.cancel);
  return readReport(exitCode, output, errors.join('\n'));
}
