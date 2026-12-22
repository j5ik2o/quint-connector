import { describe, expect, test } from "vitest";
import type { Driver } from "../src/index.ts";
import { asInteger, type InitDriver } from "../src/index.ts";
import { Session } from "../src/session.ts";

const HELLO = '{"op":"hello","protocol_version":1}';
const SHUTDOWN = '{"op":"shutdown"}';
const init = (trace: number) => `{"op":"init","trace_index":${trace},"picks":{}}`;
const step = (trace: number, index: number, picks = "{}", action = "Add") =>
  `{"op":"step","trace_index":${trace},"step_index":${index},"action":"${action}","picks":${picks}}`;
const some = (value: string) => `{"amount":{"tag":"Some","value":${value}}}`;

const events: string[] = [];

const counter: InitDriver = () => {
  let count = 0n;
  return {
    step: (_, picks) => {
      count += asInteger(picks.getOptional("amount") ?? 100n);
    },
    project: () => ({ count }),
    dispose: () => {
      events.push(`dispose ${count}`);
    },
  };
};

async function replies(lines: readonly (string | Uint8Array)[], initDriver = counter) {
  events.length = 0;
  const config = { compareFields: ["count"], knownActions: ["Add"] };
  const session = new Session(config, initDriver, () => {});
  const result: Record<string, unknown>[] = [];
  for (const line of lines) {
    const reply = await session.answer(typeof line === "string" ? Buffer.from(line) : line);
    const exitCode = reply.exitCode === undefined ? {} : { exitCode: reply.exitCode };
    result.push({ ...JSON.parse(reply.line), ...exitCode });
    if (reply.failed) {
      await session.abandon();
    }
  }
  return result;
}

const state = (count: string) => ({ ok: true, state: { count: { "#bigint": count } } });
const failure = (reason: string) => ({ ok: false, error: expect.stringContaining(reason) });
const greeting = { ok: true, protocol_version: 1, compare_fields: ["count"], known_actions: ["Add"] };

test("replays several traces, each with a new driver", async () => {
  const large = '{"#bigint":"123456789012345678901234567890"}';
  expect(await replies([HELLO, init(4), step(4, 1, some(large)), init(5), step(5, 1, some(large)), SHUTDOWN])).toEqual([
    greeting,
    state("0"),
    state("123456789012345678901234567890"),
    state("0"),
    state("123456789012345678901234567890"),
    { ok: true, exitCode: 0 },
  ]);
  expect(events).toEqual(["dispose 123456789012345678901234567890", "dispose 123456789012345678901234567890"]);
});

test("a pick that is None is optional, and an absent one is an error", async () => {
  const none = '{"amount":{"tag":"None","value":{"#tup":[]}}}';
  expect(await replies([HELLO, init(0), step(0, 1, none), step(0, 2)])).toEqual([
    greeting,
    state("0"),
    state("100"),
    failure('no pick "amount"'),
  ]);
});

describe("requests out of order", () => {
  test.each([
    ["init before hello", [init(0)], "before a hello"],
    ["step before init", [HELLO, step(0, 1)], "without a trace"],
    ["a second hello", [HELLO, HELLO], "not the first request"],
    ["a step that is skipped", [HELLO, init(0), step(0, 2)], "expected step 1"],
    ["a step that is repeated", [HELLO, init(0), step(0, 1, some('{"#bigint":"1"}')), step(0, 1)], "expected step 2"],
    ["a step of another trace", [HELLO, init(0), step(1, 1)], "of trace 1"],
    ["a trace that is skipped", [HELLO, init(0), init(2)], "expected trace 1"],
    ["a trace that is repeated", [HELLO, init(0), init(0)], "expected trace 1"],
    ["init after another version", ['{"op":"hello","protocol_version":2}', init(0)], "before a hello"],
  ])("%s", async (_, lines, reason) => {
    expect((await replies(lines)).at(-1)).toEqual(failure(reason));
  });

  test.each(["not json", '{"op":"hello"}', init(0)])("hello cannot follow the failure of %s", async (first) => {
    expect(await replies([first, HELLO, init(0), SHUTDOWN])).toEqual([
      failure(""),
      failure("not the first request"),
      failure("before a hello"),
      { ok: true, exitCode: 0 },
    ]);
  });

  test("after an error, the trace has ended", async () => {
    const result = await replies([HELLO, init(0), "x", step(0, 1), init(1), SHUTDOWN]);
    expect(result.slice(2)).toEqual([
      failure("malformed JSON"),
      failure("without a trace"),
      state("0"),
      { ok: true, exitCode: 0 },
    ]);
  });

  test("shutdown succeeds at any time", async () => {
    expect(await replies([SHUTDOWN])).toEqual([{ ok: true, exitCode: 0 }]);
  });
});

test("another version gets the version of this driver, whatever keys it has", async () => {
  const future = '{"op":"hello","protocol_version":99999999999999999999,"new":null}';
  expect(await replies([future])).toEqual([greeting]);
});

test.each([
  ["", "malformed JSON"],
  ["[]", "must be a JSON object"],
  ["{}", 'no key "op"'],
  ['{"op":1}', "op must be a string"],
  ['{"op":"other"}', "unknown op"],
  ['{"op":"shutdown","x":1}', 'unknown key "x"'],
  ['{"op":"shutdown","op":"shutdown"}', "twice"],
  ['{"op":"hello"}', 'no key "protocol_version"'],
  ['{"op":"hello","protocol_version":"1"}', "JSON integer"],
  ['{"op":"hello","protocol_version":1.0}', "JSON integer"],
  ['{"op":"hello","protocol_version":1e0}', "JSON integer"],
  ['{"op":"init","trace_index":-1,"picks":{}}', "JSON integer"],
  ['{"op":"init","trace_index":0}', 'no key "picks"'],
  ['{"op":"init","trace_index":0,"picks":[]}', "picks must be an object"],
  ['{"op":"init","trace_index":0,"picks":{"x":true}}', "neither Some nor None"],
  ['{"op":"init","trace_index":0,"picks":{"x":{"tag":"None","value":true}}}', "neither Some nor None"],
  ['{"op":"init","trace_index":0,"picks":{"x":{"tag":"Some"}}}', "neither Some nor None"],
  ['{"op":"init","trace_index":0,"picks":{"x":{"tag":"Some","value":true,"y":true}}}', "neither Some nor None"],
  ['{"op":"init","trace_index":0,"picks":{"#x":{"tag":"None","value":{"#tup":[]}}}}', "must not start with #"],
  ['{"op":"init","trace_index":0,"picks":{"x":{"tag":"Some","value":3}}}', "not a Quint value"],
  [new Uint8Array([0x22, 0xff, 0x22]), "not valid"],
])("the malformed request %s is an error", async (line, reason) => {
  expect(await replies([line])).toEqual([failure(reason)]);
});

test("an integer in a request is compared without loss", async () => {
  // As numbers, both are 9007199254740992.
  const line = (op: string) => op.replace("INDEX", "9007199254740993");
  const result = await replies([
    HELLO,
    line('{"op":"init","trace_index":INDEX,"picks":{}}'),
    '{"op":"step","trace_index":9007199254740992,"step_index":1,"action":"Add","picks":{}}',
  ]);
  expect(result.at(-1)).toEqual(failure("of trace 9007199254740992"));
});

test("an unknown action is an error", async () => {
  expect((await replies([HELLO, init(0), step(0, 1, "{}", "Other")])).at(-1)).toEqual(
    failure('unknown action "Other"'),
  );
});

describe("errors of the driver", () => {
  const driver = (parts: object): Driver => ({ step() {}, project: () => ({ count: 0n }), ...parts });
  const fails = (value: unknown) => () => {
    throw value;
  };

  test.each<[string, InitDriver, string]>([
    ["init throws", fails(new Error("no database")), "no database"],
    ["init rejects", async () => fails(new Error("no database"))(), "no database"],
    ["init returns nothing", (() => {}) as never, "must return a driver"],
    ["project returns nothing", () => driver({ project() {} }), "project must return an object"],
    ["project returns a number", () => driver({ project: () => ({ count: 1 }) }), 'variable "count"'],
    ["an error without a message", () => driver({ project: fails(new TypeError()) }), "TypeError"],
    ["a string", () => driver({ project: fails("a text") }), "a text"],
    ["undefined", () => driver({ project: fails(undefined) }), "undefined"],
    ["an empty string", () => driver({ project: fails("") }), "''"],
    ["an object without a prototype", () => driver({ project: fails(Object.create(null)) }), "null prototype"],
    ["half of a surrogate pair", () => driver({ project: fails(new Error("\ud800")) }), "\ufffd"],
  ])("%s", async (_, initDriver, reason) => {
    expect((await replies([HELLO, init(0)], initDriver)).at(-1)).toEqual(failure(reason));
  });

  test("init returns a driver that was used before", async () => {
    const same = driver({});
    expect((await replies([HELLO, init(0), init(1)], () => same)).at(-1)).toEqual(failure("new driver"));
  });

  test("a failing dispose fails the shutdown, but does not hide an earlier error", async () => {
    const initDriver = () => driver({ step: fails(new Error("first")), dispose: fails(new Error("second")) });
    expect((await replies([HELLO, init(0), step(0, 1), SHUTDOWN], initDriver)).slice(2)).toEqual([
      failure("first"),
      { ok: true, exitCode: 0 },
    ]);
    expect((await replies([HELLO, init(0), SHUTDOWN], initDriver)).at(-1)).toEqual({
      ...failure("second"),
      exitCode: 1,
    });
  });
});
