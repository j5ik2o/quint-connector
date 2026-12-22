import { join } from "node:path";
import { expect, test } from "vitest";
import { nodeDriver, run } from "../../src/testing/index.ts";
import { CONFORMANCE, driverFile } from "../paths.ts";

const SPEC = join(CONFORMANCE, "values/values.qnt");
const DRIVER = driverFile("values-driver.ts");

test("generates new traces and replays them", async () => {
  const options = { seed: "0x2a", maxSamples: 20, maxSteps: 30, traceCount: 5 };
  const report = await run(nodeDriver(DRIVER), SPEC, "values", options);
  expect(report).toEqual({
    seed: "0x2a",
    traces: [0, 1, 2, 3, 4].map((traceIndex) => ({ traceIndex, stepsChecked: 30 })),
  });
});

test("finds the bug, and names the seed", async () => {
  await expect(run(nodeDriver(DRIVER, "--broken"), SPEC, "values", { seed: "0x2a" })).rejects.toThrow(
    /^trace 0 step 0 action init: field number diverged: .*, actual 0 \(seed 0x2a\)$/,
  );
});
