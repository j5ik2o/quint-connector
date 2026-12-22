import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, test } from "vitest";
import { decodeValue } from "../src/codec.ts";
import { parseJson } from "../src/json.ts";
import { nodeDriver, ReplayFailedError, replayFile } from "../src/testing/index.ts";
import { canonicalText } from "../src/value.ts";
import { exchange } from "./exchange.ts";
import { CONFORMANCE, driverFile } from "./paths.ts";

interface Expected {
  readonly traces: readonly {
    readonly file: string;
    readonly correct: { readonly outcome: string; readonly steps_checked: number };
    readonly broken: {
      readonly outcome: string;
      readonly kind: string;
      readonly trace_index: number;
      readonly step_index: number;
      readonly action: string;
      readonly field: string;
      readonly expected: unknown;
      readonly actual: unknown;
    };
  }[];
}

/** Decodes a value that `JSON.parse` has read. The files hold no bare number inside a value. */
function decode(json: unknown) {
  return decodeValue(parseJson(JSON.stringify(json)));
}

test("the driver declares the scope and the actions of the suite", async () => {
  const suites = [
    { directory: CONFORMANCE, driver: "counter-driver.ts" },
    { directory: CONFORMANCE, driver: "counter-driver.js" },
    { directory: join(CONFORMANCE, "values"), driver: "values-driver.ts" },
  ];
  for (const { directory, driver } of suites) {
    const { compare_fields, known_actions } = JSON.parse(readFileSync(join(directory, "expected.json"), "utf8"));
    const { replies } = await exchange(driverFile(driver), [
      '{"op":"hello","protocol_version":1}',
      '{"op":"shutdown"}',
    ]);
    expect(replies).toEqual([{ ok: true, protocol_version: 1, compare_fields, known_actions }, { ok: true }]);
  }
});

describe.each([
  { suite: "counter", directory: CONFORMANCE, count: 10, driver: driverFile("counter-driver.ts") },
  { suite: "counter in JavaScript", directory: CONFORMANCE, count: 10, driver: driverFile("counter-driver.js") },
  { suite: "values", directory: join(CONFORMANCE, "values"), count: 3, driver: driverFile("values-driver.ts") },
])("suite $suite", ({ directory, count, driver }) => {
  const { traces }: Expected = JSON.parse(readFileSync(join(directory, "expected.json"), "utf8"));

  test("the correct driver passes every trace", async () => {
    expect(traces).toHaveLength(count);
    const files = traces.map((trace) => join(directory, trace.file));
    for (const restartPerTrace of [false, true]) {
      const report = await replayFile(nodeDriver(driver), files, { restartPerTrace });
      expect(report.traces).toEqual(
        traces.map((trace, traceIndex) => ({ traceIndex, stepsChecked: trace.correct.steps_checked })),
      );
    }
  });

  // A run stops at the first failure, so each trace needs a run of its own. Its trace index is then 0.
  test.each(traces.map((trace, index) => ({ ...trace, index })))(
    "the broken driver fails $file as recorded",
    async ({ file, broken, index }) => {
      expect(broken).toMatchObject({ outcome: "fail", trace_index: index });
      const error = await replayFile(nodeDriver(driver, "--broken"), [join(directory, file)]).catch((e) => e);
      expect(error).toBeInstanceOf(ReplayFailedError);
      const { expected, actual, ...position } = error.failure;
      expect(position).toEqual({
        kind: broken.kind,
        traceIndex: 0,
        stepIndex: broken.step_index,
        action: broken.action,
        field: broken.field,
      });
      expect(canonicalText(expected)).toBe(canonicalText(decode(broken.expected)));
      expect(canonicalText(actual)).toBe(canonicalText(decode(broken.actual)));
    },
  );
});
