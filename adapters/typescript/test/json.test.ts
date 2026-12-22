import { expect, test } from "vitest";
import { JsonNumber, parseJson } from "../src/json.ts";

test("reads every kind of value", () => {
  expect(parseJson(' {"a" : [ true, false,null, "\\u0061\\n\\ud83d\\ude00" ],\t"__proto__": {} , "b":[]}\r')).toEqual(
    new Map<string, unknown>([
      ["a", [true, false, null, "a\n😀"]],
      ["__proto__", new Map()],
      ["b", []],
    ]),
  );
});

test("keeps the text of a number", () => {
  for (const text of ["0", "-0", "1.0", "1e3", "123456789012345678901234567890"]) {
    expect(parseJson(text)).toEqual(new JsonNumber(text));
  }
});

test.each([
  ["", "expected a value"],
  ["{} {}", "unexpected text"],
  ["\ufeff{}", "expected a value"],
  ['{"a": 1, "a": 1}', "occurs twice"],
  ['{"a": 1, "\\u0061": 1}', "occurs twice"],
  ['{"a": 1,}', "expected a key"],
  ["[1,]", "expected a value"],
  ["[1 2]", 'expected "]"'],
  ['{"a" 1}', 'expected ":"'],
  ["{a: 1}", "expected a key"],
  ["'a'", "expected a value"],
  ['"a', "does not end"],
  ['"a\\"', "does not end"],
  ['"\\x"', "wrong escape"],
  ['"a\nb"', "control character"],
  ['"\\ud800"', "surrogate"],
  ["01", "unexpected text"],
  ["+1", "expected a value"],
  [".5", "expected a value"],
  ["1.", "unexpected text"],
  ["NaN", "expected a value"],
  ["truex", "unexpected text"],
  ["\u00a01", "expected a value"],
])("rejects %j", (text, reason) => {
  expect(() => parseJson(text)).toThrow(reason);
});

test("limits the nesting to 127", () => {
  const nested = (depth: number) => "[".repeat(depth) + "]".repeat(depth);
  expect(() => parseJson(nested(127))).not.toThrow();
  expect(() => parseJson(nested(128))).toThrow("127");
  expect(() => parseJson("[".repeat(1_000_000))).toThrow("127");
});
