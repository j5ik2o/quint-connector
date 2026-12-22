// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'dart:async';
import 'dart:io';
import 'dart:isolate';

import 'package:quint_connector/quint_connector.dart';

import 'counter_driver.dart';

/// A correct counter that behaves badly at every step, in the way that the first
/// argument names.
Future<void> main(List<String> arguments) => runDriver(
  compareFields: ['count'],
  knownActions: ['Increment', 'Decrement'],
  init: (picks) => FaultyDriver(arguments),
);

class FaultyDriver extends CounterDriver {
  FaultyDriver(this.arguments) : super(broken: false);

  final List<String> arguments;

  @override
  Future<void> step(String action, Picks picks) async {
    switch (arguments.first) {
      case 'print':
        print('noise from print');
        stdout.write('noise from stdout\n');
        // The process must end although the implementation left a timer.
        Timer.periodic(const Duration(hours: 1), (_) {});
      case 'print-elsewhere':
        await Isolate.run(() => print('noise from an isolate'));
        final child = await Process.start('echo', [
          'noise from a child',
        ], mode: ProcessStartMode.inheritStdio);
        await child.exitCode;
      case 'leave-child':
        await Process.start('sleep', ['5'], mode: ProcessStartMode.inheritStdio);
      case 'flood':
        stderr.write('${'x' * 99}\n' * 10000);
      case 'stream':
        _streamForever(stdout);
        print('noise from print');
      case 'stream-to-stderr':
        _streamForever(stderr);
        print('noise from print');
      case 'stream-and-throw':
        _streamForever(stdout);
        throw 'the reason';
      case 'read':
        stdin.readLineSync();
      case 'throw':
        throw arguments[1];
      case 'throw-later':
        unawaited(Future.error(StateError('nobody waits for this')));
        await Completer<void>().future;
      case 'connect-and-hang':
        await Socket.connect(InternetAddress.loopbackIPv4, int.parse(arguments[1]));
        await Completer<void>().future;
      case 'hang':
        await Completer<void>().future;
    }
    super.step(action, picks);
  }

  @override
  Map<String, QuintValue> project() => {
    ...super.project(),
    if (arguments.first == 'repeat-element') 'members': QuintSet([7, 7].map(QuintInteger.fromInt)),
  };

  /// Forwards output, as an implementation does with the log of a server. A sink that
  /// takes a stream rejects every other call.
  static bool _streams = false;
  static void _streamForever(IOSink sink) {
    if (!_streams) {
      _streams = true;
      final ticks = Stream.periodic(const Duration(milliseconds: 10), (_) => 'tick\n'.codeUnits);
      unawaited(sink.addStream(ticks));
    }
  }
}
