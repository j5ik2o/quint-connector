import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { afterEach, describe, expect, test, vi } from "vitest";
import { toCommandLine } from "../src/testing/driver-command.ts";
import { nodeDriver, ReplayFailedError, replayFile, run } from "../src/testing/index.ts";
import { readReport } from "../src/testing/report.ts";
import { CONFORMANCE, driverFile } from "./paths.ts";

const TRACE = join(CONFORMANCE, "counter_0.itf.json");
const COUNTER = nodeDriver(driverFile("counter-driver.js"));

afterEach(() => {
  vi.unstubAllEnvs();
});

describe("the report", () => {
  const pass = '{"outcome":"pass","traces":[{"trace_index":0,"steps_checked":1}]}';
  const fail = (failure: string) => `{"outcome":"fail","seed":"0x1","failure":${failure}}`;
  const read = (output: string, exitCode: number | null) => {
    try {
      return readReport({ output, exitCode, errors: "the log" });
    } catch (error) {
      return error as ReplayFailedError;
    }
  };

  test("of a pass", () => {
    expect(read(pass, 0)).toEqual({ traces: [{ traceIndex: 0, stepsChecked: 1 }] });
  });

  test.each([
    ["a pass with exit code 1", pass, 1],
    ["a pass and a signal", pass, null],
    ["a failure with exit code 0", fail('{"kind":"DriverError","reason":"r"}'), 0],
    ["a pass without traces", '{"outcome":"pass","traces":[]}', 0],
    ["a count with a fraction", pass.replace("1}", "1.0}"), 0],
    ["an unknown key", pass.replace("{", '{"note":"x",'), 0],
    ["an unknown outcome", '{"outcome":"skipped","traces":[]}', 0],
    ["an unknown kind", fail('{"kind":"toString","reason":"r"}'), 1],
    ["a divergence without values", fail('{"kind":"Divergence","field":"count"}'), 1],
    ["a position without a step", fail('{"kind":"DriverError","trace_index":0,"reason":"r"}'), 1],
    ["no output", "", 0],
    ["another text", "pass", 0],
    ["two reports", pass + pass, 0],
  ])("%s proves nothing", (_, output, exitCode) => {
    const error = read(output, exitCode);
    expect(error).toBeInstanceOf(ReplayFailedError);
    expect(error).toMatchObject({ failure: undefined, message: expect.stringContaining("cannot read the report") });
    expect(error).toMatchObject({ message: expect.stringContaining("the log") });
  });

  const position = '"trace_index":0,"step_index":3,"action":"Add"';
  test.each([
    [
      `{"kind":"Divergence",${position},"field":"x","expected":[],"actual":{"#tup":[]}}`,
      "trace 0 step 3 action Add: field x diverged: expected [], actual ()",
    ],
    [
      `{"kind":"MissingField",${position},"field":"x","missing_from":"Both"}`,
      "trace 0 step 3 action Add: field x is missing from both states",
    ],
    [`{"kind":"DriverError",${position},"reason":"r"}`, "trace 0 step 3 action Add: driver error: r"],
    ['{"kind":"DriverError","reason":"r"}', "driver error: r"],
    [`{"kind":"UnknownAction",${position}}`, 'trace 0 step 3: unknown action "Add"'],
    [`{"kind":"UnreadableStep",${position},"reason":"r"}`, "trace 0 step 3 action Add is unreadable: r"],
    ['{"kind":"UnreadableStep","trace_index":0,"step_index":3,"reason":"r"}', "trace 0 step 3 is unreadable: r"],
    ['{"kind":"EmptyTrace","trace_index":2}', "trace 2 has zero states"],
    ['{"kind":"InvalidConfig","reason":"r"}', "invalid config: r"],
  ])("of the failure %s", (failure, message) => {
    expect(read(fail(failure), 1)).toMatchObject({
      message: `${message} (seed 0x1)`,
      failure: { kind: JSON.parse(failure).kind },
    });
  });
});

describe("the program", () => {
  test("is named by the option, then by the variable, then by PATH", async () => {
    const cli = process.env.QUINT_CONNECTOR_CLI;
    vi.stubEnv("QUINT_CONNECTOR_CLI", "missing-from-variable");
    await expect(replayFile(COUNTER, [TRACE], { cli: "missing-from-option" })).rejects.toThrow(
      /missing-from-option, which the option "cli" names/,
    );
    await expect(replayFile(COUNTER, [TRACE])).rejects.toThrow(
      /missing-from-variable, which the environment variable QUINT_CONNECTOR_CLI names/,
    );
    vi.stubEnv("QUINT_CONNECTOR_CLI", "");
    vi.stubEnv("PATH", "");
    await expect(replayFile(COUNTER, [TRACE])).rejects.toThrow(/from PATH.*cargo install/s);
    if (cli) {
      vi.stubEnv("PATH", join(cli, ".."));
      expect((await replayFile(COUNTER, [TRACE])).traces).toHaveLength(1);
    }
  });

  test.skipIf(process.platform === "win32")("gets every option as an argument", async () => {
    const options = {
      cli: driverFile("fake-core.js"),
      seed: "0x1",
      initTimeoutMs: 1000,
      stepTimeoutMs: 2,
      restartPerTrace: true,
      maxSamples: 2,
      maxSteps: 3,
      traceCount: 4,
      quint: "q",
    };
    const error = await run(["d"], TRACE, "main", options).catch((e) => e);
    expect(error.message.split("\n")).toEqual([
      "quint-connector stopped before it could replay a trace",
      ...["run", "--spec", TRACE, "--main", "main", "--max-samples", "2", "--max-steps", "3", "--n-traces", "4"],
      ...["--quint", "q", "--driver-cmd", '"d"', "--json", "--seed", "0x1", "--init-timeout-ms", "1000"],
      ...["--step-timeout-ms", "2", "--restart-per-trace"],
    ]);
  });

  test("explains an option that it rejects", async () => {
    await expect(replayFile(COUNTER, [TRACE], { stepTimeoutMs: 1.5 })).rejects.toThrow("--step-timeout-ms must be");
  });
});

test("missing traces are a failure", async () => {
  await expect(replayFile(COUNTER, [])).rejects.toThrow("no trace to replay");
  await expect(replayFile(COUNTER, [TRACE, "missing.itf.json"])).rejects.toThrow("missing.itf.json does not exist");
  const empty = mkdtempSync(join(tmpdir(), "quint-connector-test-"));
  await expect(replayFile(COUNTER, [empty])).rejects.toThrow(ReplayFailedError);
  rmSync(empty, { recursive: true });
});

test("a driver that does not start is a failure", async () => {
  await expect(replayFile(["missing-program"], [TRACE])).rejects.toMatchObject({ failure: { kind: "DriverError" } });
  await expect(replayFile(nodeDriver("missing.js"), [TRACE])).rejects.toMatchObject({
    failure: { kind: "DriverError" },
  });
});

test("the driver command quotes every argument", () => {
  expect(toCommandLine(["C:\\a b\\x.exe", "", "it's", 'say "hi"', "$HOME"])).toBe(
    `"C:\\a b\\x.exe" "" "it's" "say "'"'"hi"'"'"" "$HOME"`,
  );
  expect(() => toCommandLine([""])).toThrow("needs a program");
  expect(nodeDriver(pathToFileURL(TRACE), "x")).toEqual([process.execPath, TRACE, "x"]);
});

test("a cancelled replay stops the driver", async () => {
  await expect(replayFile(COUNTER, [TRACE], { signal: AbortSignal.abort() })).rejects.toThrow("aborted");

  const directory = mkdtempSync(join(tmpdir(), "quint-connector-test-"));
  const file = join(directory, "pid");
  const cancel = new AbortController();
  const log = vi.spyOn(console, "error").mockImplementation(() => {});
  const driver = nodeDriver(driverFile("hanging-driver.js"), file);
  const outcome = expect(replayFile(driver, [TRACE], { signal: cancel.signal })).rejects.toThrow("enough");
  const pid = await vi.waitFor(() => Number(readFileSync(file, "utf8")), 20_000);
  expect(() => process.kill(pid, 0)).not.toThrow();
  cancel.abort(new Error("enough"));
  await outcome;
  const text = log.mock.calls.join("\n");
  log.mockRestore();
  expect(text).toContain("the driver hangs");
  await vi.waitFor(() => expect(() => process.kill(pid, 0)).toThrow("ESRCH"), 5000);
  rmSync(directory, { recursive: true });
});

test("a cancelled run stops Quint and leaves no file", async () => {
  const directory = mkdtempSync(join(tmpdir(), "quint-connector-test-"));
  const spec = join(directory, "s.qnt");
  writeFileSync(spec, "");
  const temporary = join(directory, "temporary");
  mkdirSync(temporary);
  for (const name of ["TMPDIR", "TMP", "TEMP"]) {
    vi.stubEnv(name, temporary);
  }
  let quint = driverFile("hanging-quint.js");
  if (process.platform === "win32") {
    const command = join(directory, "quint.cmd");
    writeFileSync(command, `@"${process.execPath}" "${quint}" %*\r\n`);
    quint = command;
  }
  const cancel = new AbortController();
  const outcome = expect(run(COUNTER, spec, "main", { quint, signal: cancel.signal })).rejects.toThrow("enough");
  const pid = await vi.waitFor(() => Number(readFileSync(`${spec}.pid`, "utf8")), 20_000);
  // The output of the program, and the traces.
  expect(readdirSync(temporary)).toHaveLength(2);
  cancel.abort(new Error("enough"));
  await outcome;
  expect(readdirSync(temporary)).toEqual([]);
  await vi.waitFor(() => expect(() => process.kill(pid, 0)).toThrow("ESRCH"), 5000);
  rmSync(directory, { recursive: true });
});

describe.skipIf(process.platform === "win32")("the end of the test process", () => {
  test.each(["SIGINT", "SIGTERM", "SIGKILL"] as const)("by %s stops the driver and leaves no file", async (signal) => {
    const directory = mkdtempSync(join(tmpdir(), "quint-connector-test-"));
    const file = join(directory, "pid");
    const temporary = join(directory, "it's temporary");
    mkdirSync(temporary);
    const replay = spawn(process.execPath, [driverFile("hanging-replay.js"), TRACE, file], {
      env: { ...process.env, TMPDIR: temporary },
      stdio: "ignore",
    });
    const pid = await vi.waitFor(() => Number(readFileSync(file, "utf8")), 20_000);
    expect(readdirSync(temporary)).toHaveLength(1);
    replay.kill(signal);
    await vi.waitFor(() => expect(() => process.kill(pid, 0)).toThrow("ESRCH"), 5000);
    await vi.waitFor(() => expect(readdirSync(temporary)).toEqual([]), 5000);
    rmSync(directory, { recursive: true });
  });
});
