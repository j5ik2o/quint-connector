// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'invalid_value_exception.dart';
import 'json.dart';
import 'picks.dart';

/// The version of `spec/sidecar-protocol.md` that this library speaks.
const protocolVersion = 1;

/// A request of the core, as defined in `spec/sidecar-protocol.md` section 3.
sealed class Request {}

final class Hello extends Request {
  Hello({required this.sameVersion});

  final bool sameVersion;
}

final class Init extends Request {
  Init(this.traceIndex, this.picks);

  final int traceIndex;
  final Picks picks;
}

final class Step extends Request {
  Step(this.traceIndex, this.stepIndex, this.action, this.picks);

  final int traceIndex;
  final int stepIndex;
  final String action;
  final Picks picks;
}

final class Shutdown extends Request {}

final _integer = RegExp(r'^-?[0-9]+$');
final _position = RegExp(r'^(0|[1-9][0-9]{0,17})$');

Request parseRequest(List<int> line) {
  final message = parseJson(line);
  if (message is! JsonObject) {
    throw InvalidValueException('a request must be a JSON object');
  }
  switch (_string(message, 'op')) {
    case 'hello':
      return _hello(message);
    case 'init':
      _requireKeys(message, {'op', 'trace_index', 'picks'});
      return Init(_index(message, 'trace_index'), picksFromJson(message['picks']));
    case 'step':
      _requireKeys(message, {'op', 'trace_index', 'step_index', 'action', 'picks'});
      return Step(
        _index(message, 'trace_index'),
        _index(message, 'step_index'),
        _string(message, 'action'),
        picksFromJson(message['picks']),
      );
    case 'shutdown':
      _requireKeys(message, {'op'});
      return Shutdown();
    case final op:
      throw InvalidValueException('unknown op $op');
  }
}

/// Another version can have other keys, so they are only checked for this one.
Request _hello(JsonObject message) {
  final version = message['protocol_version'];
  if (version is! JsonNumber || !_integer.hasMatch(version.text)) {
    throw InvalidValueException('protocol_version must be an integer');
  }
  final sameVersion = version.text == '$protocolVersion';
  if (sameVersion) {
    _requireKeys(message, {'op', 'protocol_version'});
  }
  return Hello(sameVersion: sameVersion);
}

void _requireKeys(JsonObject message, Set<String> keys) {
  if (message.length != keys.length || !keys.every(message.containsKey)) {
    throw InvalidValueException('expected the keys $keys, got ${message.keys.toSet()}');
  }
}

String _string(JsonObject message, String key) {
  final value = message[key];
  return value is String ? value : throw InvalidValueException('$key must be a string');
}

int _index(JsonObject message, String key) {
  final value = message[key];
  if (value is JsonNumber && _position.hasMatch(value.text)) {
    return int.parse(value.text);
  }
  throw InvalidValueException('$key must be an integer that is not negative');
}
