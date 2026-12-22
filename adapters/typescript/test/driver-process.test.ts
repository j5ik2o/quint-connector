import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, beforeAll, describe, expect, test, vi } from "vitest";
import { nodeDriver, replayFile } from "../src/testing/index.ts";
import { exchange } from "./exchange.ts";
import { driverFile } from "./paths.ts";

const DRIVER = driverFile("special-driver.ts");
const HELLO = '{"op":"hello","protocol_version":1}';

let directory: string;
let trace: string;

beforeAll(() => {
  directory = mkdtempSync(join(tmpdir(), "quint-connector-test-"));
  trace = join(directory, "steps.itf.json");
  const states = [0, 1, 2].map((count) => ({
    "#meta": { index: count },
    "mbt::actionTaken": count === 0 ? "init" : "Step",
    "mbt::nondetPicks": {},
    count: { "#bigint": String(count) },
  }));
  writeFileSync(trace, JSON.stringify({ "#meta": { format: "ITF", status: "ok" }, vars: ["count"], states }));
});

afterAll(() => {
  rmSync(directory, { recursive: true });
});

const replay = (behaviour: string, options = {}) => replayFile(nodeDriver(DRIVER, behaviour), [trace], options);

describe("a real core and a driver that", () => {
  test("waits for promises", async () => {
    expect((await replay("")).traces).toEqual([{ traceIndex: 0, stepsChecked: 2 }]);
  });

  test("writes to standard output, and reads standard input", async () => {
    const log = vi.spyOn(console, "error").mockImplementation(() => {});
    await replay("write-with-javascript");
    const text = log.mock.calls.join("\n");
    log.mockRestore();
    expect(text).toContain("noise from console");
    expect(text).toContain("noise from a stream");
  });

  test.skipIf(process.platform === "win32")("uses the descriptors without the JavaScript streams", async () => {
    const log = vi.spyOn(console, "error").mockImplementation(() => {});
    await replay("write-around-javascript");
    const text = log.mock.calls.join("\n");
    log.mockRestore();
    expect(text).toContain("noise from a descriptor");
    expect(text).toContain("noise from a child");
  });

  test("leaves a timer running", async () => {
    await replay("leave-work-running");
  });

  test.each([
    ["write-before", { kind: "DriverError", reason: expect.stringContaining("noise before runDriver") }],
    ["throw", { kind: "DriverError", stepIndex: 1, reason: "a reason" }],
    // The release of the trace comes after the reply, so it cannot replace the reason with a timeout.
    ["throw-and-hang-in-dispose", { kind: "DriverError", stepIndex: 1, reason: "a reason" }],
    ["reject-in-background", { kind: "DriverError", stepIndex: 1 }],
    ["never-finish", { kind: "DriverError", stepIndex: 1 }],
    ["exit", { kind: "DriverError", stepIndex: 1, reason: expect.stringContaining("ended its stdout") }],
    ["fail-in-dispose", { kind: "DriverError", reason: "cannot release" }],
  ])("misbehaves with %s fails", async (behaviour, failure) => {
    await expect(replay(behaviour, { stepTimeoutMs: 2000 })).rejects.toMatchObject({ failure });
  });
});

describe("the end of the input", () => {
  test("without shutdown is a failure", async () => {
    const { replies, exitCode, errors } = await exchange(DRIVER, [HELLO]);
    expect(replies).toHaveLength(1);
    expect(exitCode).toBe(1);
    expect(errors).toContain("without a shutdown request");
  });

  test("inside a line leaves that line without an answer", async () => {
    const { replies, exitCode } = await exchange(DRIVER, [HELLO, '{"op":"shutdown"}'], "");
    expect(replies).toHaveLength(1);
    expect(exitCode).toBe(1);
  });
});

test("a carriage return before the line feed is accepted", async () => {
  const { replies, exitCode } = await exchange(DRIVER, [`${HELLO}\r`, '{"op":"shutdown"}\r']);
  expect(replies).toHaveLength(2);
  expect(exitCode).toBe(0);
});
