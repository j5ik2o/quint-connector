import { existsSync } from "node:fs";
import { resolve } from "node:path";
import { runCore } from "./core.ts";
import { type DriverCommand, toCommandLine } from "./driver-command.ts";
import { ReplayFailedError } from "./replay-failed-error.ts";
import { type ReplayReport, readReport } from "./report.ts";

/** Settings of a replay. Without a setting, the default of the core applies. */
export interface ReplayOptions {
  /**
   * The path of the `quint-connector` program. Without it, the environment variable `QUINT_CONNECTOR_CLI` and then
   * `PATH` decide.
   */
  readonly cli?: string | undefined;
  /** The seed, for example `0x51ab`. {@link replayFile} only shows it in the report. */
  readonly seed?: string | undefined;
  /** The limit for the start of the driver, and for each `init`. */
  readonly initTimeoutMs?: number | undefined;
  /** The limit for each step, and for the end of the driver. */
  readonly stepTimeoutMs?: number | undefined;
  /** Starts a new driver process for each trace. */
  readonly restartPerTrace?: boolean | undefined;
  /** Stops the core, Quint, and the driver, for example when Vitest cancels the test. */
  readonly signal?: AbortSignal | undefined;
}

/** Settings of a replay of newly generated traces. */
export interface RunOptions extends ReplayOptions {
  /** How many runs Quint simulates. */
  readonly maxSamples?: number | undefined;
  /** The largest number of steps in a trace. */
  readonly maxSteps?: number | undefined;
  /** How many traces Quint writes. */
  readonly traceCount?: number | undefined;
  /** The `quint` program: a path, or a name on `PATH`. */
  readonly quint?: string | undefined;
}

/**
 * Replays committed traces. This does not need Quint. It resolves only if the core reports a pass of at least one
 * trace. Otherwise it rejects with a {@link ReplayFailedError}. A relative path starts at the working directory.
 *
 * @param traces files, or directories that contain `.itf.json` files
 */
export async function replayFile(
  driver: DriverCommand,
  traces: readonly string[],
  options: ReplayOptions = {},
): Promise<ReplayReport> {
  if (traces.length === 0) {
    throw new ReplayFailedError("there is no trace to replay. Name at least one file or directory.");
  }
  const paths = traces.flatMap((trace) => ["--trace", existing(trace, "trace")]);
  return replay("replay-file", paths, driver, options);
}

/**
 * Generates new traces with Quint and replays them. This needs the pinned version of Quint. It resolves and rejects
 * like {@link replayFile}.
 *
 * @param spec the specification, a `.qnt` file
 * @param main the main module of the specification
 */
export async function run(
  driver: DriverCommand,
  spec: string,
  main: string,
  options: RunOptions = {},
): Promise<ReplayReport> {
  const args = [
    "--spec",
    existing(spec, "specification"),
    "--main",
    main,
    ...option("--max-samples", options.maxSamples),
    ...option("--max-steps", options.maxSteps),
    ...option("--n-traces", options.traceCount),
    ...option("--quint", options.quint),
  ];
  return replay("run", args, driver, options);
}

async function replay(
  subcommand: string,
  args: readonly string[],
  driver: DriverCommand,
  options: ReplayOptions,
): Promise<ReplayReport> {
  const command = [
    subcommand,
    ...args,
    "--driver-cmd",
    toCommandLine(driver),
    "--json",
    ...option("--seed", options.seed),
    ...option("--init-timeout-ms", options.initTimeoutMs),
    ...option("--step-timeout-ms", options.stepTimeoutMs),
    ...(options.restartPerTrace ? ["--restart-per-trace"] : []),
  ];
  const result = await runCore(options.cli, command, options.signal);
  if (result.errors !== "") {
    console.error(result.errors.trimEnd());
  }
  options.signal?.throwIfAborted();
  return readReport(result);
}

function option(name: string, value: string | number | undefined): string[] {
  return value === undefined ? [] : [name, String(value)];
}

function existing(path: string, what: string): string {
  const absolute = resolve(path);
  if (!existsSync(absolute)) {
    throw new ReplayFailedError(`the ${what} ${absolute} does not exist`);
  }
  return absolute;
}
