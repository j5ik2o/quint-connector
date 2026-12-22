// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'dart:convert';

import 'invalid_value_exception.dart';

/// The limit of `spec/itf.md` section 3.10 for one message.
const maxDepth = 127;

/// A number keeps its text, so that nothing can round it.
final class JsonNumber {
  JsonNumber(this.text);

  final String text;
}

typedef JsonObject = Map<String, Object?>;

/// Reads one JSON document (RFC 8259).
///
/// The result consists of [JsonObject], [List], [String], [JsonNumber], [bool],
/// and null. `jsonDecode` is not strict enough for the protocol: it accepts a
/// repeated key and half of a surrogate pair, and it rounds numbers.
Object? parseJson(List<int> bytes) {
  // The decoder drops a byte order mark, and the protocol forbids it.
  if (bytes.length >= 3 && bytes[0] == 0xEF && bytes[1] == 0xBB && bytes[2] == 0xBF) {
    throw InvalidValueException('a message must not start with a byte order mark');
  }
  final String text;
  try {
    text = utf8.decode(bytes);
  } on FormatException {
    throw InvalidValueException('a message must be valid UTF-8');
  }
  return _Parser(text).document();
}

/// Writes one line, with its line feed.
List<int> encodeJsonLine(JsonObject message) {
  final out = StringBuffer();
  _write(message, out, 0);
  out.write('\n');
  return utf8.encode(out.toString());
}

/// Writes a part of a message for people.
String showJson(Object? json) {
  final out = StringBuffer();
  _write(json, out, 0);
  return out.toString();
}

void _write(Object? json, StringBuffer out, int depth) {
  if (depth == maxDepth && (json is JsonObject || json is List)) {
    throw InvalidValueException(_tooDeep);
  }
  switch (json) {
    case JsonObject():
      out.write('{');
      var separator = '';
      json.forEach((key, value) {
        out.write('$separator${_quote(key)}: ');
        _write(value, out, depth + 1);
        separator = ', ';
      });
      out.write('}');
    case List():
      out.write('[');
      var separator = '';
      for (final element in json) {
        out.write(separator);
        _write(element, out, depth + 1);
        separator = ', ';
      }
      out.write(']');
    case String():
      out.write(_quote(json));
    case JsonNumber():
      out.write(json.text);
    case int() || bool() || null:
      out.write(json);
    default:
      throw ArgumentError.value(json, 'json', 'not a JSON value');
  }
}

/// `utf8.encode` would silently replace half of a surrogate pair.
String _quote(String text) => jsonEncode(_requirePairedSurrogates(text));

String _requirePairedSurrogates(String text) {
  if (text.runes.any((rune) => rune >= 0xD800 && rune <= 0xDFFF)) {
    throw InvalidValueException('a string has half of a surrogate pair');
  }
  return text;
}

const _tooDeep = 'more than $maxDepth nested arrays and objects';

/// Recursive descent over one document.
final class _Parser {
  _Parser(this._text);

  static final _whitespace = RegExp(r'[ \t\r\n]*');
  static final _number = RegExp(r'-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?');
  static final _plain = RegExp(r'[^"\\\x00-\x1F]*');
  static final _hex = RegExp(r'[0-9a-fA-F]{4}');
  static const _escapes = {
    '"': '"',
    r'\': r'\',
    '/': '/',
    'b': '\b',
    'f': '\f',
    'n': '\n',
    'r': '\r',
    't': '\t',
  };

  final String _text;
  int _position = 0;
  int _depth = 0;

  Object? document() {
    final value = _value();
    _take(_whitespace);
    if (_position < _text.length) {
      throw _error('text after the JSON value');
    }
    return value;
  }

  Object? _value() {
    _take(_whitespace);
    if (_skip('{')) return _nested(_object);
    if (_skip('[')) return _nested(_array);
    if (_skip('"')) return _string();
    if (_skip('true')) return true;
    if (_skip('false')) return false;
    if (_skip('null')) return null;
    final number = _take(_number);
    if (number == null) {
      throw _error('a JSON value is missing');
    }
    return JsonNumber(number);
  }

  T _nested<T>(T Function() container) {
    if (++_depth > maxDepth) {
      throw _error(_tooDeep);
    }
    final value = container();
    _depth--;
    return value;
  }

  JsonObject _object() {
    final members = <String, Object?>{};
    if (_skipToken('}')) return members;
    do {
      _expect('"');
      final key = _string();
      if (members.containsKey(key)) {
        throw _error('duplicate key $key');
      }
      _expect(':');
      members[key] = _value();
    } while (_skipToken(','));
    _expect('}');
    return members;
  }

  List<Object?> _array() {
    final elements = <Object?>[];
    if (_skipToken(']')) return elements;
    do {
      elements.add(_value());
    } while (_skipToken(','));
    _expect(']');
    return elements;
  }

  /// Reads the rest of a string after its first quote.
  String _string() {
    final out = StringBuffer();
    while (true) {
      out.write(_take(_plain));
      if (_skip('"')) return _requirePairedSurrogates(out.toString());
      if (!_skip(r'\')) throw _error('a string does not end, or has a control character');
      if (_skip('u')) {
        final hex = _take(_hex);
        if (hex == null) throw _error(r'a bad \u escape');
        out.writeCharCode(int.parse(hex, radix: 16));
      } else {
        final escape = _position < _text.length ? _escapes[_text[_position]] : null;
        if (escape == null) throw _error('a bad escape');
        out.write(escape);
        _position++;
      }
    }
  }

  String? _take(RegExp pattern) {
    final match = pattern.matchAsPrefix(_text, _position);
    if (match == null) return null;
    _position = match.end;
    return match[0];
  }

  bool _skip(String token) {
    if (!_text.startsWith(token, _position)) return false;
    _position += token.length;
    return true;
  }

  bool _skipToken(String token) {
    _take(_whitespace);
    return _skip(token);
  }

  void _expect(String token) {
    if (!_skipToken(token)) throw _error('expected $token');
  }

  InvalidValueException _error(String problem) =>
      InvalidValueException('malformed JSON at character $_position: $problem');
}
