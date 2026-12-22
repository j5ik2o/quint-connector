// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'dart:io';

/// The program that answers the core.
final class DriverCommand {
  /// Uses any program, for example one from `dart compile exe`.
  ///
  /// No shell is started, so do not add quotes.
  const DriverCommand(this.program, [this.arguments = const []]);

  /// Uses a Dart program of this package, such as `test/counter_driver.dart`.
  ///
  /// It runs from source, with assertions, in the Dart SDK of the test. This also
  /// holds under `flutter test`, so [script] must not import `dart:ui` or
  /// `package:flutter`, not even indirectly.
  DriverCommand.dart(String script, [List<String> arguments = const []])
    : this(findDart(Platform.resolvedExecutable, Platform.environment), [
        '--enable-asserts',
        script,
        ...arguments,
      ]);

  /// The path of the program, or its name on `PATH`.
  final String program;

  /// The arguments of the program.
  final List<String> arguments;

  /// The value of `--driver-cmd` (`spec/sidecar-protocol.md` section 7).
  @override
  String toString() => [program, ...arguments].map(_quote).join(' ');

  /// Everything between two quotes is literal, and parts that touch form one word. A
  /// single quote therefore gets a part of its own, between double quotes.
  static String _quote(String word) => "'${word.replaceAll("'", "'\"'\"'")}'";
}

/// Finds the `dart` program that belongs to the running test.
String findDart(String running, Map<String, String> environment) {
  final suffix = Platform.isWindows ? '.exe' : '';
  final name = running.split(Platform.pathSeparator).last;
  if (name == 'dart$suffix') {
    return running;
  }
  // `flutter test` runs the tests in a program that cannot run other scripts.
  final flutter = environment['FLUTTER_ROOT'];
  if (name == 'flutter_tester$suffix' && flutter != null) {
    return '$flutter/bin/cache/dart-sdk/bin/dart$suffix';
  }
  throw UnsupportedError('no Dart SDK belongs to $running, so name the driver program instead');
}
