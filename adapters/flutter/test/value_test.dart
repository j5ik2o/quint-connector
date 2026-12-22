// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'dart:convert';

import 'package:quint_connector/quint_connector.dart';
import 'package:quint_connector/src/json.dart';
import 'package:quint_connector/src/value_codec.dart';
import 'package:test/test.dart';

QuintValue decode(String json) => valueFromJson(parseJson(utf8.encode(json)));

QuintInteger integer(int value) => QuintInteger.fromInt(value);

Matcher get throwsInvalidValue => throwsA(isA<InvalidValueException>());

void main() {
  group('decodes, writes, and shows', () {
    final examples = <(String, QuintValue, String)>[
      ('{"#bigint": "0"}', integer(0), '0'),
      ('{"#bigint": "-2"}', integer(-2), '-2'),
      (
        '{"#bigint": "123456789012345678901234567890"}',
        QuintInteger(BigInt.parse('123456789012345678901234567890')),
        '123456789012345678901234567890',
      ),
      ('true', const QuintBool(true), 'true'),
      (r'"a\"\\\u0000 日本 😀"', const QuintString('a"\\\x00 日本 😀'), r'"a\"\\\0 日本 😀"'),
      (
        '"\u00a0\u200b\u{e000}"',
        const QuintString('\u00a0\u200b\u{e000}'),
        r'"\u{a0}\u{200b}\u{e000}"',
      ),
      ('"\u00e9 e\u0301"', const QuintString('\u00e9 e\u0301'), '"\u00e9 e\\u{301}"'),
      (
        '"\u0bca \u0bc6\u0bbe"',
        const QuintString('\u0bca \u0bc6\u0bbe'),
        '"\u0bca \u0bc6\\u{bbe}"',
      ),
      (
        '"\u2764\ufe0f a\u20dd \u3164"',
        const QuintString('\u2764\ufe0f a\u20dd \u3164'),
        '"\u2764\\u{fe0f} a\\u{20dd} \\u{3164}"',
      ),
      ('"\uff76\uff9e"', const QuintString('\uff76\uff9e'), '"\uff76\uff9e"'),
      ('[]', QuintList(const []), '[]'),
      ('{"#tup": []}', QuintTuple(const []), '()'),
      (
        '[{"#bigint": "2"}, {"#bigint": "1"}, {"#bigint": "1"}]',
        QuintList([integer(2), integer(1), integer(1)]),
        '[2, 1, 1]',
      ),
      (
        '{"#tup": [[], true]}',
        QuintTuple([QuintList(const []), const QuintBool(true)]),
        '([], true)',
      ),
      (
        '{"#set": [[], [true]]}',
        QuintSet([
          QuintList(const []),
          QuintList(const [QuintBool(true)]),
        ]),
        'Set([], [true])',
      ),
      (
        '{"#map": [[[], ["a"]]]}',
        QuintMap({
          QuintList(const []): QuintList(const [QuintString('a')]),
        }),
        'Map([] -> ["a"])',
      ),
      ('{}', QuintRecord(const {}), '{}'),
      (
        '{"xs": [true]}',
        QuintRecord({
          'xs': QuintList(const [QuintBool(true)]),
        }),
        '{xs: [true]}',
      ),
      // Only a string tag and a value, and nothing else, make a variant.
      (
        '{"other": {"#bigint": "1"}, "tag": "a"}',
        QuintRecord({'other': integer(1), 'tag': const QuintString('a')}),
        '{other: 1, tag: "a"}',
      ),
      (
        '{"tag": "Some", "value": true, "x": true}',
        QuintRecord({
          'tag': const QuintString('Some'),
          'value': const QuintBool(true),
          'x': const QuintBool(true),
        }),
        '{tag: "Some", value: true, x: true}',
      ),
      ('{"tag": "Some"}', QuintRecord({'tag': const QuintString('Some')}), '{tag: "Some"}'),
      (
        '{"tag": true, "value": true}',
        QuintRecord({'tag': const QuintBool(true), 'value': const QuintBool(true)}),
        '{tag: true, value: true}',
      ),
      ('{"tag": "None", "value": {"#tup": []}}', QuintVariant('None'), 'None(())'),
      ('{"tag": "Some", "value": []}', QuintVariant('Some', QuintList(const [])), 'Some([])'),
    ];
    for (final (json, value, text) in examples) {
      test(json, () {
        expect(decode(json), value);
        expect(decode(json).hashCode, value.hashCode);
        expect(jsonDecode(showJson(valueToJson(value))), jsonDecode(json));
        expect('$value', text);
      });
    }
  });

  group('is not a value:', () {
    for (final json in [
      'null',
      '3',
      '{"#bigint": 3}',
      for (final digits in ['', '-', '-0', '+2', '02', '0_2', '0x10', ' 1', '1\\n', '٣', '1.0'])
        '{"#bigint": "$digits"}',
      '{"#bigint": "1", "x": true}',
      '{"#meta": {}}',
      '{"#tup": {}}',
      '{"#set": [true, true]}',
      '{"#set": [{"#set": [true, false]}, {"#set": [false, true]}]}',
      '{"#map": [[true, 1]]}',
      '{"#map": [[true]]}',
      '{"#map": [[true, true], [true, false]]}',
      '{"tag": 1, "value": true}',
      '{"tag": "Some", "value": 1}',
      '{"a": null}',
      // Not JSON, or JSON that other parsers accept or round.
      '{"a": true, "a": true}',
      r'"\ud800"',
      r'"\udc00\ud800"',
      r'{"\ud800": true}',
      r'"\x"',
      r'"\u12"',
      '"a',
      '"\t"',
      'True',
      '[true,]',
      '[true',
      '{"a" true}',
      '{a: true}',
      'true true',
      '01',
    ]) {
      test(json, () => expect(() => decode(json), throwsInvalidValue));
    }
  });

  test('127 nested arrays are the limit in both directions', () {
    final deepest = '${'[' * 127}${']' * 127}';
    final value = decode(deepest);
    expect(showJson(valueToJson(value)), deepest);
    expect(() => decode('[$deepest]'), throwsInvalidValue);
    expect(() => showJson([valueToJson(value)]), throwsInvalidValue);
  });

  test('equality follows the content, and the order only where it counts', () {
    final one = integer(1);
    final two = integer(2);
    expect(QuintSet([one, two]), QuintSet([two, one]));
    expect(QuintSet([one, two]).hashCode, QuintSet([two, one]).hashCode);
    expect(QuintMap({one: two, two: one}), QuintMap({two: one, one: two}));
    expect(QuintMap({one: two, two: one}).hashCode, QuintMap({two: one, one: two}).hashCode);
    final different = [
      QuintList([one, two]),
      QuintList([two, one]),
      QuintList([one, two, two]),
      QuintTuple([one, two]),
      QuintSet([one, two]),
      QuintSet([one]),
      QuintMap({one: two}),
      QuintMap({one: one}),
      QuintMap({two: two}),
      QuintRecord({'a': one}),
      QuintRecord({'b': one}),
      QuintVariant('a', one),
      QuintVariant('b', one),
      const QuintString('1'),
      const QuintBool(true),
      one,
    ];
    expect(different.toSet(), hasLength(different.length));
  });

  test('an accessor refuses another type', () {
    final integerValue = integer(1);
    const string = QuintString('1');
    expect(string.asInteger, throwsInvalidValue);
    expect(integerValue.asBool, throwsInvalidValue);
    expect(integerValue.asString, throwsInvalidValue);
    expect(QuintList(const []).asTuple, throwsInvalidValue);
    expect(QuintTuple(const []).asList, throwsInvalidValue);
    expect(integerValue.asSet, throwsInvalidValue);
    expect(integerValue.asMap, throwsInvalidValue);
    expect(integerValue.asRecord, throwsInvalidValue);
    expect(integerValue.asVariant, throwsInvalidValue);
  });

  test('an integer that does not fit is never truncated', () {
    final largest = BigInt.parse('9223372036854775807');
    expect(QuintInteger(largest).asInt(), 9223372036854775807);
    expect(QuintInteger(largest + BigInt.one).asInt, throwsInvalidValue);
    expect(QuintInteger(-largest - BigInt.two).asInt, throwsInvalidValue);
  });

  test('a record refuses what the encoding cannot represent', () {
    expect(
      () => QuintRecord({'value': integer(1), 'tag': const QuintString('a')}),
      throwsInvalidValue,
    );
    expect(() => QuintRecord({'#a': integer(1)}), throwsInvalidValue);
    expect(() => QuintRecord({'a': integer(1)})['b'], throwsInvalidValue);
  });

  test('a set refuses an element that occurs twice', () {
    Matcher refuses(String element) => throwsA(
      isA<ArgumentError>().having(
        (e) => e.message,
        'message',
        'a set must not contain $element twice',
      ),
    );
    final one = integer(1);
    final two = integer(2);
    expect(() => QuintSet([one, two, integer(1)]), refuses('1'));
    expect(() => QuintSet([1, 2, 1].map(integer)), refuses('1'));
    expect(
      () => QuintSet([
        QuintSet([one, two]),
        QuintSet([two, one]),
      ]),
      refuses('Set(2, 1)'),
    );
    expect(QuintSet([1, 2].map(integer)).elements, [one, two]);
  });

  test('a value does not change when its source changes', () {
    final source = <QuintValue>[integer(1)];
    final value = QuintList(source);
    source.add(integer(2));
    expect(value, QuintList([integer(1)]));
    expect(() => value.elements.add(integer(2)), throwsUnsupportedError);
  });
}
