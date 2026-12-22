// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:quint_connector/quint_connector.dart';
import 'package:quint_connector/src/request_loop.dart';
import 'package:test/test.dart';

const hello = '{"op": "hello", "protocol_version": 1}';
const init = '{"op": "init", "trace_index": 0, "picks": {}}';
const shutdown = '{"op": "shutdown"}';
const ok = '{"ok": true}';

String step(int index, {int trace = 0, String action = 'Add', String picks = '{}'}) =>
    '{"op": "step", "trace_index": $trace, "step_index": $index, '
    '"action": "$action", "picks": $picks}';

String total(int value) => '{"ok": true, "state": {"total": {"#bigint": "$value"}}}';

final isError = predicate<String>((reply) {
  final message = jsonDecode(reply) as Map<String, Object?>;
  return message.length == 2 && message['ok'] == false && message['error'] is String;
}, 'is an error reply');

/// Counts its steps. Each part can be replaced by the test.
class Steps extends Driver {
  Steps({this.onStep, this.onProject, this.onClose});

  final FutureOr<void> Function(Picks picks)? onStep;
  final Map<String, QuintValue> Function()? onProject;
  final void Function()? onClose;
  int total = 0;
  bool closed = false;

  @override
  Future<void> step(String action, Picks picks) async {
    await onStep?.call(picks);
    total++;
  }

  @override
  Map<String, QuintValue> project() => onProject?.call() ?? {'total': QuintInteger.fromInt(total)};

  @override
  void close() {
    closed = true;
    onClose?.call();
  }
}

class Replies implements StreamConsumer<List<int>> {
  final bytes = <int>[];

  List<String> get lines => const LineSplitter().convert(utf8.decode(bytes));

  @override
  Future<void> addStream(Stream<List<int>> stream) => stream.forEach(bytes.addAll);

  @override
  Future<void> close() async {}
}

typedef Result = ({List<String> replies, int exitCode});

Future<Result> serveBytes(
  FutureOr<Driver> Function(Picks) init,
  Stream<List<int>> input, [
  Replies? replies,
]) async {
  final out = replies ?? Replies();
  final loop = RequestLoop(compareFields: ['total'], knownActions: ['Add'], init: init);
  final exitCode = await loop.run(input, IOSink(out), StringBuffer());
  return (replies: out.lines, exitCode: exitCode);
}

Future<Result> serve(FutureOr<Driver> Function(Picks) init, List<String> requests) =>
    serveBytes(init, Stream.value(utf8.encode('${requests.join('\n')}\n')));

void main() {
  test('init replaces the driver, and shutdown releases it', () async {
    final drivers = <Steps>[];
    final result = await serve((picks) {
      expect(drivers.every((driver) => driver.closed), isTrue);
      drivers.add(Steps());
      return drivers.last;
    }, [hello, init, step(1), init.replaceFirst('0', '1'), step(1, trace: 1), shutdown]);
    expect(result.replies.first, contains('"compare_fields": ["total"], "known_actions": ["Add"]'));
    expect(result.replies.skip(1), [total(0), total(1), total(0), total(1), ok]);
    expect(result.exitCode, 0);
    expect(drivers.map((driver) => driver.closed), [true, true]);
  });

  test('a driver that is used for two traces is an error', () async {
    final shared = Steps();
    final result = await serve((picks) => shared, [hello, init, init.replaceFirst('0', '1')]);
    expect(result.replies.last, isError);
  });

  test('the first trace index can be any position', () async {
    final result = await serve((picks) => Steps(), [
      hello,
      init.replaceFirst('0', '7'),
      step(1, trace: 7),
    ]);
    expect(result.replies.last, total(1));
  });

  test('a failure of the driver is reported and ends the trace', () async {
    final driver = Steps(onStep: (picks) async => throw 'the counter must not be negative');
    final result = await serve((picks) => driver, [hello, init, step(1), step(2), shutdown]);
    expect(result.replies[2], '{"ok": false, "error": "the counter must not be negative"}');
    expect(result.replies[3], isError);
    expect(result.replies[4], ok);
    expect(result.exitCode, 0);
    expect(driver.closed, isTrue);
  });

  test('an error reply always has a readable reason', () async {
    for (final (error, reason) in [('', 'String'), ('\uD800', '\uFFFD')]) {
      final result = await serve((picks) => throw error, [hello, init]);
      expect(jsonDecode(result.replies.last), {'ok': false, 'error': reason});
    }
  });

  group('a state that cannot be encoded is an error:', () {
    QuintValue nested = QuintBool(true);
    for (var i = 0; i < 126; i++) {
      nested = QuintList([nested]);
    }
    for (final (name, state) in <(String, Map<String, QuintValue>)>[
      ('half of a surrogate pair', {'total': const QuintString('\uD800')}),
      ('half of a surrogate pair in a name', {'\uD800': const QuintBool(true)}),
      ('a name that starts with #', {'#total': const QuintBool(true)}),
      ('too much nesting', {'total': nested}),
    ]) {
      test(name, () async {
        final result = await serve((picks) => Steps(onProject: () => state), [hello, init]);
        expect(result.replies.last, isError);
      });
    }
  });

  test('variables can have the names tag and value', () async {
    final driver = Steps(
      onProject: () => {'tag': const QuintString('a'), 'value': const QuintBool(true)},
    );
    final result = await serve((picks) => driver, [hello, init]);
    expect(result.replies.last, '{"ok": true, "state": {"tag": "a", "value": true}}');
  });

  // The core reports a missing field as MissingField, so it must see the state.
  test('a state without a compared field is sent as it is', () async {
    final result = await serve((picks) => Steps(onProject: () => {}), [hello, init]);
    expect(result.replies.last, '{"ok": true, "state": {}}');
  });

  group('a pick that the driver needs must have a value:', () {
    for (final picks in [
      '{}',
      '{"other": {"tag": "Some", "value": {"#bigint": "1"}}}',
      '{"amount": {"tag": "None", "value": {"#tup": []}}}',
      '{"amount": {"tag": "None", "value": true}}',
      '{"amount": {"tag": "Some"}}',
      '{"amount": {"tag": "Some", "value": {"#bigint": "1"}, "x": true}}',
      '{"amount": {"tag": "Other", "value": {"#bigint": "1"}}}',
      '{"amount": {"#bigint": "1"}}',
      '{"amount": {"tag": "Some", "value": 1}}',
      '{"amount": null}',
      '{"#amount": {"tag": "Some", "value": {"#bigint": "1"}}}',
      '[]',
    ]) {
      test(picks, () async {
        final driver = Steps(onStep: (picks) => picks['amount'].asInteger());
        final result = await serve((_) => driver, [hello, init, step(1, picks: picks)]);
        expect(result.replies.last, isError);
      });
    }
  });

  test('an optional pick is null only if it is None', () async {
    const picks =
        '{"a": {"tag": "None", "value": {"#tup": []}}, "tag": {"tag": "Some", "value": true}}';
    final seen = <QuintValue?>[];
    final result = await serve((picks) {
      seen.addAll([picks.optional('a'), picks.optional('tag')]);
      picks.optional('b');
      return Steps();
    }, [hello, init.replaceFirst('{}', picks)]);
    expect(result.replies.last, isError);
    expect(seen, [null, const QuintBool(true)]);
  });

  group('a request that is not understood, or out of order, is an error:', () {
    for (final request in [
      '',
      'not JSON',
      '[]',
      '{}',
      '{"op": "other"}',
      '{"op": 1}',
      hello,
      init,
      init.replaceFirst('0', '2'),
      '{"op": "init", "trace_index": 1}',
      '{"op": "init", "trace_index": -1, "picks": {}}',
      '{"op": "step", "trace_index": 0, "step_index": 1, "action": "Add"}',
      '${step(1).substring(0, step(1).length - 1)}, "x": 1}',
      '${step(1).substring(0, step(1).length - 1)}, "picks": {}}',
      step(1).replaceFirst('"trace_index": 0', '"trace_index": "0"'),
      step(1).replaceFirst('"step_index": 1', '"step_index": 1.0'),
      step(1).replaceFirst('"step_index": 1', '"step_index": 1e0'),
      step(0),
      step(2),
      step(1, trace: 1),
      step(1, action: 'Other'),
      '{"op": "shutdown", "x": 1}',
      '\uFEFF${step(1)}',
    ]) {
      test(request, () async {
        final result = await serve((picks) => Steps(), [hello, init, request, step(1), shutdown]);
        expect(result.replies[2], isError);
        expect(result.replies[3], isError, reason: 'the trace has ended');
        expect(result.replies.skip(4), [ok]);
      });
    }
  });

  test('requests before a successful hello or init are errors', () async {
    expect((await serve((picks) => Steps(), [init])).replies.single, isError);
    expect((await serve((picks) => Steps(), [hello, step(1)])).replies.last, isError);
  });

  test('hello can only be the first request, also after a failure', () async {
    for (final first in ['log', '{"op": "hello"}', init]) {
      final result = await serve((picks) => Steps(), [first, hello, init, shutdown]);
      expect(result.replies, [isError, isError, isError, ok], reason: first);
      expect(result.exitCode, 0);
    }
  });

  test('init can follow a failure after hello', () async {
    final next = init.replaceFirst('0', '1');
    final result = await serve((picks) => Steps(), [hello, init, '{}', next, step(1, trace: 1)]);
    expect(result.replies.skip(2), [isError, total(0), total(1)]);
  });

  test('hello answers another version with its own', () async {
    const other = '{"op": "hello", "protocol_version": 2, "new_key": null}';
    final result = await serve((picks) => Steps(), [other, init, hello, shutdown]);
    expect(result.replies, [contains('"protocol_version": 1'), isError, isError, ok]);
  });

  test('invalid UTF-8 is an error', () async {
    // The second one is half of a surrogate pair in UTF-8.
    for (final bad in [
      [0xFF],
      [0xED, 0xA0, 0x80],
    ]) {
      final bytes = [...utf8.encode('{"op": "'), ...bad, ...utf8.encode('"}\n')];
      final result = await serveBytes((picks) => Steps(), Stream.value(bytes));
      expect(result.replies.single, allOf(isError, contains('UTF-8')));
    }
  });

  test('a line can arrive in parts, and end with a carriage return', () async {
    final bytes = utf8.encode('$hello\r\n$init\r\n$shutdown\r\n');
    final result = await serveBytes(
      (picks) => Steps(),
      Stream.fromIterable(bytes.map((byte) => [byte])),
    );
    expect(result.replies.skip(1), [total(0), ok]);
    expect(result.exitCode, 0);
  });

  test('the end of the requests without shutdown is a failure', () async {
    final driver = Steps();
    final result = await serve((picks) => driver, [hello, init]);
    expect(result.replies, hasLength(2));
    expect(result.exitCode, isNot(0));
    expect(driver.closed, isTrue);

    final cut = await serveBytes((picks) => Steps(), Stream.value(utf8.encode(shutdown)));
    expect(cut.replies, isEmpty);
    expect(cut.exitCode, isNot(0));
  });

  test('a failure to release the driver is a failure of the run', () async {
    Driver create(Picks picks) => Steps(onClose: () => throw 'still in use');
    final result = await serve(create, [hello, init, shutdown]);
    expect(result.replies.last, '{"ok": false, "error": "still in use"}');
    expect(result.exitCode, isNot(0));
    final next = await serve(create, [hello, init, init.replaceFirst('0', '1')]);
    expect(next.replies.last, isError);
  });

  test('the error reply is sent before the driver is released', () async {
    final replies = Replies();
    var sentBefore = '';
    final driver = Steps(
      onStep: (picks) => throw 'first failure',
      onClose: () => sentBefore = replies.lines.last,
    );
    final input = Stream.value(utf8.encode('$hello\n$init\n${step(1)}\n'));
    await serveBytes((picks) => driver, input, replies);
    expect(sentBefore, contains('first failure'));
  });

  test('a configuration that can hide an error is refused', () {
    RequestLoop create(List<String> fields, List<String> actions) =>
        RequestLoop(compareFields: fields, knownActions: actions, init: (picks) => Steps());
    expect(() => create([], ['Add']), throwsArgumentError);
    expect(() => create(['total'], []), throwsArgumentError);
    expect(() => create(['total', 'total'], ['Add']), throwsArgumentError);
    expect(() => create(['total'], ['Add', 'Add']), throwsArgumentError);
  });
}
