import { type ChildProcess, spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import { closeSync, mkdtempSync, openSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { ReplayFailedError } from "./replay-failed-error.ts";

export interface CoreResult {
  /** `null` when a signal ended the program. */
  readonly exitCode: number | null;
  readonly output: string;
  /** The messages of the core and the log of the driver. */
  readonly errors: string;
}

const VARIABLE = "QUINT_CONNECTOR_CLI";
const HOW_TO_FIX = `Install it with
  cargo install --git https://github.com/j5ik2o/quint-connector quint-connector-cli
and put it on PATH, or set the environment variable ${VARIABLE} or the option "cli" to its path.`;

/** Runs the `quint-connector` program. It returns the log also after `signal` stopped the program. */
export async function runCore(
  cli: string | undefined,
  args: readonly string[],
  signal: AbortSignal | undefined,
): Promise<CoreResult> {
  signal?.throwIfAborted();
  const { program, source } = findCore(cli);
  const directory = mkdtempSync(join(tmpdir(), "quint-connector-"));
  // Files, not pipes. The driver inherits standard error, and on Linux it cannot open a pipe of Node.js again, because
  // that is a socket. A process that the driver leaves behind cannot keep a file from ending either.
  const outputFile = join(directory, "stdout");
  const errorFile = join(directory, "stderr");
  try {
    const output = openSync(outputFile, "a");
    const errors = openSync(errorFile, "a");
    let core: ChildProcess;
    try {
      core = spawn(program, args, { stdio: ["ignore", output, errors], windowsHide: true });
    } finally {
      closeSync(output);
      closeSync(errors);
    }
    const stop = () => stopCore(core);
    signal?.addEventListener("abort", stop);
    let exitCode: number | null;
    try {
      [exitCode] = await once(core, "exit");
    } catch (error) {
      throw new ReplayFailedError(`cannot start ${source}: ${(error as Error).message}\n${HOW_TO_FIX}`);
    } finally {
      signal?.removeEventListener("abort", stop);
    }
    return { exitCode, output: readFileSync(outputFile, "utf8"), errors: readFileSync(errorFile, "utf8") };
  } finally {
    removeQuietly(directory);
  }
}

/** On Windows, a process that the driver left behind can still hold a file. That must not hide the result. */
function removeQuietly(directory: string): void {
  try {
    rmSync(directory, { recursive: true, force: true });
  } catch (error) {
    console.error(`quint-connector: cannot remove ${directory}: ${(error as Error).message}`);
  }
}

/** A setting that names no program is an error. It never falls back to the next place. */
function findCore(cli: string | undefined): { program: string; source: string } {
  if (cli !== undefined) {
    const program = resolve(cli);
    return { program, source: `${program}, which the option "cli" names` };
  }
  const variable = process.env[VARIABLE];
  if (variable) {
    const program = resolve(variable);
    return { program, source: `${program}, which the environment variable ${VARIABLE} names` };
  }
  return { program: "quint-connector", source: "quint-connector from PATH" };
}

function stopCore(core: ChildProcess): void {
  if (process.platform === "win32" && core.pid !== undefined) {
    // Windows has no signal that lets the core stop Quint and the driver itself.
    spawnSync("taskkill", ["/pid", String(core.pid), "/t", "/f"], { stdio: "ignore", windowsHide: true });
  } else {
    // The core kills Quint, the driver, and their children, and then ends.
    core.kill("SIGTERM");
  }
}
