import { join } from "node:path";
import { nodeDriver, replayFile } from "@j5ik2o/quint-connector/testing";
import { expect, test } from "vitest";

const DRIVER = join(import.meta.dirname, "inventory-driver.ts");
const TRACES = join(import.meta.dirname, "../../inventory/traces");

test("the inventory follows the specification", async ({ signal }) => {
  const report = await replayFile(nodeDriver(DRIVER), [TRACES], { signal });

  // The call above fails if a state differs. This makes sure that no trace is missing.
  expect(report.traces).toEqual([
    { traceIndex: 0, stepsChecked: 20 },
    { traceIndex: 1, stepsChecked: 20 },
    { traceIndex: 2, stepsChecked: 20 },
  ]);
});

test("a cancellation that returns the units twice is caught", async ({ signal }) => {
  const replay = replayFile(nodeDriver(DRIVER, "--broken"), [TRACES], { signal });

  await expect(replay).rejects.toMatchObject({
    message:
      "trace 0 step 15 action Cancel: field available diverged: " +
      'expected Map("keyboard" -> 3, "mouse" -> 8), actual Map("keyboard" -> 3, "mouse" -> 9)',
    failure: { kind: "Divergence", traceIndex: 0, stepIndex: 15, action: "Cancel", field: "available" },
  });
});
