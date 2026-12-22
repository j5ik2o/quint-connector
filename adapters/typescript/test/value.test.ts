import { describe, expect, test } from "vitest";
import { decodeValue, encodeFields } from "../src/codec.ts";
import {
  asBoolean,
  asInteger,
  asList,
  asMap,
  asNumber,
  asRecord,
  asSet,
  asString,
  asTuple,
  asVariant,
  QuintMap,
  QuintSet,
  QuintTuple,
  type QuintValue,
  QuintValueError,
  QuintVariant,
} from "../src/index.ts";
import { parseJson } from "../src/json.ts";
import { canonicalText, formatValue, snapshotFields } from "../src/value.ts";

const decode = (text: string) => decodeValue(parseJson(text));
/** Values from JavaScript code have no static type. */
const encodeState = (state: object) => encodeFields(snapshotFields(state, "variable", 0), 1);
const encode = (value: unknown) => encodeState({ x: value }).slice('{"x":'.length, -1);

const BIG = 2n ** 64n + 1n;

describe("the encoding of spec/itf.md §3", () => {
  test.each<[string, QuintValue]>([
    ['{"#bigint":"0"}', 0n],
    ['{"#bigint":"-2"}', -2n],
    ['{"#bigint":"18446744073709551617"}', BIG],
    ["true", true],
    ['"3"', "3"],
    ['"日本 😀 \\"\\\\\\u0000"', '日本 😀 "\\\0'],
    ["[]", []],
    ['[[],[{"#bigint":"1"},{"#bigint":"1"}]]', [[], [1n, 1n]]],
    ['{"#tup":[]}', new QuintTuple()],
    ['{"#tup":[[],{"#bigint":"0"}]}', new QuintTuple([], 0n)],
    ['{"#set":[{"#tup":[true]},[true]]}', new QuintSet([new QuintTuple(true), [true]])],
    [
      '{"#map":[[[],["a"]],["k",false]]}',
      new QuintMap([
        [[], ["a"]],
        ["k", false],
      ]),
    ],
    ['{"tag":"None","value":{"#tup":[]}}', new QuintVariant("None")],
    ['{"tag":"Bag","value":[]}', new QuintVariant("Bag", [])],
    ['{"name":"x","value":{}}', { name: "x", value: {} }],
    ['{"other":{"#bigint":"1"},"tag":"a"}', { other: 1n, tag: "a" }],
    ['{"tag":"A"}', { tag: "A" }],
    ['{"tag":true,"value":true}', { tag: true, value: true }],
    ['{"tag":"A","value":true,"x":true}', { tag: "A", value: true, x: true }],
    ['{"__proto__":true,"constructor":false}', JSON.parse('{"__proto__":true,"constructor":false}')],
  ])("%s", (text, value) => {
    expect(encode(value)).toBe(text);
    expect(encode(decode(text))).toBe(text);
    expect(canonicalText(decode(text))).toBe(canonicalText(decode(encode(value))));
  });

  test.each([
    "null",
    "3",
    '{"#bigint":3}',
    '{"#bigint":"-0"}',
    '{"#bigint":"+2"}',
    '{"#bigint":"02"}',
    '{"#bigint":"0x10"}',
    '{"#bigint":""}',
    '{"#bigint":" 1"}',
    '{"#bigint":"1\\n"}',
    '{"#bigint":"١"}',
    '{"#bigint":"1","x":true}',
    '{"#tup":{}}',
    '{"#set":[true,true]}',
    '{"#set":[{"#set":["a","b"]},{"#set":["b","a"]}]}',
    '{"#map":[["a"]]}',
    '{"#map":[["a",true,true]]}',
    '{"#map":[["a",true],["a",false]]}',
    '{"#meta":{}}',
    '{"x":true,"#y":true}',
    '{"tag":"A","value":null}',
    '{"tag":null,"value":true}',
    "[null]",
  ])("rejects %s", (text) => {
    expect(() => decode(text)).toThrow(QuintValueError);
  });

  test("a damaged variant is a record, which never equals the variant", () => {
    const variant = canonicalText(decode('{"tag":"A","value":true}'));
    expect(canonicalText(decode('{"tag":"A"}'))).not.toBe(variant);
    expect(canonicalText(decode('{"tag":"A","value":true,"x":true}'))).not.toBe(variant);
  });

  test("a state can have the variables tag and value", () => {
    expect(encodeState({ tag: "a", value: true })).toBe('{"tag":"a","value":true}');
  });

  test("the nesting is limited to 127, with the message around the state", () => {
    const nested = (levels: number) => {
      let value: QuintValue = true;
      for (let level = 0; level < levels; level++) {
        value = [value];
      }
      return value;
    };
    const tuples = (levels: number) => {
      let value: QuintValue = true;
      for (let level = 0; level < levels; level++) {
        value = new QuintTuple(value);
      }
      return value;
    };
    expect(() => parseJson(`{"state":{"x":${encode(nested(125))}}}`)).not.toThrow();
    expect(() => encode(nested(126))).toThrow("127");
    expect(() => encode(tuples(62))).not.toThrow();
    expect(() => encode(tuples(63))).toThrow("127");
    const cycle: unknown[] = [];
    cycle.push(cycle);
    expect(() => encode(cycle)).toThrow("127");
  });
});

describe("values that are not Quint values", () => {
  class Point {
    x = 1n;
  }
  test.each<[string, unknown, string]>([
    ["a number", 3, "bigint"],
    ["NaN", Number.NaN, "bigint"],
    ["undefined", undefined, "undefined"],
    ["null", null, "null"],
    ["a hole", new Array(1), "undefined"],
    ["a JavaScript Set", new Set([1n]), "new QuintSet"],
    ["a JavaScript Map", new Map(), "new QuintMap"],
    ["a promise", Promise.resolve(1n), "await"],
    ["an instance of a class", new Point(), "Point"],
    ["a function", () => 1n, "function"],
    ["a symbol", Symbol("s"), "symbol"],
    ["half of a surrogate pair", "\ud800", "surrogate"],
    ["half of a surrogate pair in a name", { "\ud800": 1n }, "surrogate"],
    ["a record that looks like a variant", { tag: "A", value: 1n }, "QuintVariant"],
    ["a name that starts with #", { "#bigint": "1" }, "#"],
    ["a symbol as a name", { [Symbol("s")]: 1n }, "Symbol(s)"],
  ])("%s", (_, value, reason) => {
    expect(() => encode(value)).toThrow(reason);
    expect(() => encode([value])).toThrow(reason);
    expect(() => new QuintTuple(value as QuintValue)).toThrow(reason);
    expect(() => new QuintSet([value as QuintValue])).toThrow(reason);
  });

  test("the message names the place", () => {
    expect(() => encodeState({ profile: { age: 3 } })).toThrow('variable "profile": field "age": expected');
  });
});

describe("sets and maps compare by content", () => {
  test("lookup", () => {
    const set = new QuintSet([new QuintTuple(1n, "a"), { a: 1n, b: 2n }]);
    expect(set.size).toBe(2);
    expect(set.has(new QuintTuple(1n, "a"))).toBe(true);
    expect(set.has({ b: 2n, a: 1n })).toBe(true);
    expect(set.has([1n, "a"])).toBe(false);
    const map = new QuintMap([[new QuintSet([1n, 2n]), "x"]]);
    expect(map.get(new QuintSet([2n, 1n]))).toBe("x");
    expect(map.has(new QuintSet([1n]))).toBe(false);
    expect(map.get("x")).toBeUndefined();
  });

  test("a repeated element or key is an error", () => {
    expect(() => new QuintSet([[1n], [1n]])).toThrow("[1] twice");
    expect(() => new QuintMap([[[1n], true] as const, [[1n], false] as const])).toThrow("[1] twice");
  });

  test("a set does not change with the array that it was made from", () => {
    const row = [1n];
    const set = new QuintSet([row, [2n]]);
    row[0] = 2n;
    expect(encode(set)).toBe('{"#set":[[{"#bigint":"1"}],[{"#bigint":"2"}]]}');
  });

  test("texts with separators do not collide", () => {
    const values: QuintValue[] = [
      ["a,b"],
      ["a", "b"],
      new QuintTuple("a", "b"),
      new QuintSet(["a", "b"]),
      "1",
      1n,
      "true",
      true,
      [],
      new QuintTuple(),
      new QuintSet(),
      new QuintMap(),
      {},
      new QuintVariant("a"),
      new QuintVariant("a", []),
    ];
    expect(new Set(values.map(canonicalText)).size).toBe(values.length);
  });
});

test("each reader accepts only its type", () => {
  const readers = [
    [asInteger, 1n],
    [asBoolean, true],
    [asString, "a"],
    [asList, [1n]],
    [asTuple, new QuintTuple(1n)],
    [asSet, new QuintSet([1n])],
    [asMap, new QuintMap([["a", 1n]])],
    [asRecord, { a: 1n }],
    [asVariant, new QuintVariant("A")],
  ] as const;
  for (const [read] of readers) {
    for (const [own, value] of readers) {
      if (own === read) {
        expect(read(value)).toEqual(value instanceof QuintTuple ? [1n] : value);
      } else {
        expect(() => read(value)).toThrow(QuintValueError);
      }
    }
    expect(() => read(undefined)).toThrow("undefined");
  }
});

test("an integer that does not fit in a number is an error", () => {
  expect(asNumber(-3n)).toBe(-3);
  expect(asNumber(BigInt(Number.MAX_SAFE_INTEGER))).toBe(Number.MAX_SAFE_INTEGER);
  expect(() => asNumber(BigInt(Number.MAX_SAFE_INTEGER) + 1n)).toThrow("does not fit");
  expect(() => asNumber("3")).toThrow("a string");
});

test("a record that was read has no inherited properties", () => {
  const record = asRecord(decode('{"a":true}'));
  expect(() => asBoolean(record["toString" as string])).toThrow("undefined");
});

test("the text of a value is the text of the core", () => {
  const value = decode(
    '{"a":{"#map":[[{"#bigint":"1"},[true]]]},"b":{"#set":[{"#tup":["x\\"\\u0000\\u200b",{"tag":"None","value":{"#tup":[]}}]}]}}',
  );
  expect(formatValue(value)).toBe('{a: Map(1 -> [true]), b: Set(("x\\"\\0\\u{200b}", None(())))}');
});

test.each([
  ["\u00e9 e\u0301", "\u00e9 e\\u{301}"],
  ["\u0bca \u0bc6\u0bbe", "\u0bca \u0bc6\\u{bbe}"],
  ["\u2764\ufe0f a\u20dd \u3164", "\u2764\\u{fe0f} a\\u{20dd} \\u{3164}"],
  ["\uff76\uff9e", "\uff76\uff9e"],
])("the text of %j is the text of the core", (value, text) => {
  expect(formatValue(value)).toBe(`"${text}"`);
});
