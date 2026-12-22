// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'driver.dart';
import 'json.dart';
import 'picks.dart';
import 'request.dart';
import 'value_codec.dart';

/// The driver side of `spec/sidecar-protocol.md`: one reply for each request, and
/// nothing else.
final class RequestLoop {
  RequestLoop({
    required List<String> compareFields,
    required List<String> knownActions,
    required this.init,
  }) : compareFields = _requireNames(compareFields, 'compareFields'),
       knownActions = _requireNames(knownActions, 'knownActions');

  final List<String> compareFields;
  final List<String> knownActions;
  final FutureOr<Driver> Function(Picks picks) init;

  // Weak keys, so that the implementations of earlier traces can be collected.
  final _usedDrivers = Expando<bool>();
  bool _isFirstRequest = true;
  bool _greeted = false;
  int? _lastTraceIndex;
  _Trace? _trace;

  static List<String> _requireNames(List<String> names, String parameter) {
    if (names.isEmpty) {
      throw ArgumentError.value(names, parameter, 'must not be empty');
    }
    if (names.toSet().length != names.length) {
      throw ArgumentError.value(names, parameter, 'names something twice');
    }
    return List.unmodifiable(names);
  }

  /// Serves [requests] until `shutdown` or the end, and returns the exit code.
  Future<int> run(
    Stream<List<int>> requests,
    IOSink replies,
    void Function(String line) log,
  ) async {
    try {
      await for (final line in _lines(requests)) {
        Request? request;
        var failed = false;
        List<int> reply;
        try {
          request = parseRequest(line);
          reply = encodeJsonLine({'ok': true, ...await _answer(request)});
        } catch (error, stackTrace) {
          log('$error\n$stackTrace');
          failed = true;
          reply = _errorReply(error);
        }
        _isFirstRequest = false;
        replies.add(reply);
        await replies.flush();
        if (failed) {
          // The release can block, so it comes after the reply that names the first failure.
          await _abandonTrace(log);
        }
        if (request is Shutdown) {
          return failed ? 1 : 0;
        }
      }
      log('quint-connector: the requests ended without shutdown');
      return 1;
    } finally {
      await _abandonTrace(log);
    }
  }

  /// Splits the input at each line feed. A last line without one is not a request.
  static Stream<List<int>> _lines(Stream<List<int>> input) async* {
    final line = BytesBuilder();
    await for (final chunk in input) {
      var start = 0;
      for (var end = chunk.indexOf(0x0A); end >= 0; end = chunk.indexOf(0x0A, start)) {
        line.add(chunk.sublist(start, end));
        yield line.takeBytes();
        start = end + 1;
      }
      line.add(chunk.sublist(start));
    }
  }

  static List<int> _errorReply(Object error) {
    final text = '$error';
    final reason = text.trim().isEmpty ? '${error.runtimeType}' : text;
    // The conversion replaces half of a surrogate pair, which would fail the reply itself.
    return encodeJsonLine({'ok': false, 'error': utf8.decode(utf8.encode(reason))});
  }

  Future<JsonObject> _answer(Request request) async {
    switch (request) {
      case Hello():
        return _greet(request);
      case Init():
        return _start(request);
      case Step():
        return _step(request);
      case Shutdown():
        await _endTrace();
        return {};
    }
  }

  JsonObject _greet(Hello request) {
    if (!_isFirstRequest) {
      throw StateError('hello is not the first request');
    }
    _greeted = request.sameVersion;
    return {
      'protocol_version': protocolVersion,
      'compare_fields': compareFields,
      'known_actions': knownActions,
    };
  }

  Future<JsonObject> _start(Init request) async {
    if (!_greeted) {
      throw StateError('init before a hello with protocol version $protocolVersion');
    }
    final last = _lastTraceIndex;
    if (last != null && request.traceIndex != last + 1) {
      throw StateError('expected trace ${last + 1}, got trace ${request.traceIndex}');
    }
    _lastTraceIndex = request.traceIndex;
    await _endTrace();
    final driver = await init(request.picks);
    if (_usedDrivers[driver] ?? false) {
      throw StateError('init must create a new driver for every trace');
    }
    _usedDrivers[driver] = true;
    final trace = _trace = _Trace(driver, request.traceIndex);
    return _state(trace);
  }

  Future<JsonObject> _step(Step request) async {
    final trace = _trace;
    if (trace == null) {
      throw StateError('step without a successful init');
    }
    if (request.traceIndex != trace.index || request.stepIndex != trace.nextStep) {
      throw StateError(
        'expected trace ${trace.index} step ${trace.nextStep}, '
        'got trace ${request.traceIndex} step ${request.stepIndex}',
      );
    }
    if (!knownActions.contains(request.action)) {
      throw StateError('unknown action ${request.action}');
    }
    await trace.driver.step(request.action, request.picks);
    trace.nextStep++;
    return _state(trace);
  }

  static Future<JsonObject> _state(_Trace trace) async => {
    'state': namedValuesToJson(await trace.driver.project()),
  };

  Future<void> _endTrace() async {
    final trace = _trace;
    _trace = null;
    await trace?.driver.close();
  }

  /// Ends the trace after a failure. A second failure must not hide the first one.
  Future<void> _abandonTrace(void Function(String line) log) async {
    try {
      await _endTrace();
    } catch (error, stackTrace) {
      log('$error\n$stackTrace');
    }
  }
}

final class _Trace {
  _Trace(this.driver, this.index);

  final Driver driver;
  final int index;
  int nextStep = 1;
}
