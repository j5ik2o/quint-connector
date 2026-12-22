import { inspect } from "node:util";
import { encodeFields } from "./codec.ts";
import type { Driver, DriverConfig, InitDriver } from "./driver.ts";
import { PROTOCOL_VERSION, parseRequest, type Request } from "./request.ts";
import { snapshotFields } from "./value.ts";

/** One reply line, without its line end, and the exit code if the process must end after it. */
export interface Reply {
  readonly line: string;
  /** The trace has ended. Release it with {@link Session.abandon} after the reply, because the release can block. */
  readonly failed: boolean;
  readonly exitCode?: number;
}

interface Trace {
  readonly driver: Driver;
  readonly index: bigint;
  nextStep: bigint;
}

type Log = (error: unknown) => void;

/** The driver side of `spec/sidecar-protocol.md`: one reply for each request, in the order of the protocol. */
export class Session {
  readonly #config: DriverConfig;
  readonly #init: InitDriver;
  readonly #log: Log;
  readonly #usedDrivers = new WeakSet<Driver>();
  /** `hello` can only be the first request, also if that request failed. */
  #awaitsHello = true;
  /** The version that the core named in `hello`. */
  #coreVersion: bigint | undefined;
  #lastTrace: bigint | undefined;
  #trace: Trace | undefined;

  constructor(config: DriverConfig, init: InitDriver, log: Log) {
    this.#config = config;
    this.#init = init;
    this.#log = log;
  }

  async answer(line: Uint8Array): Promise<Reply> {
    let request: Request | undefined;
    try {
      request = parseRequest(line);
      const reply = await this.#handle(request);
      return { line: reply, failed: false, ...(request.op === "shutdown" && { exitCode: 0 }) };
    } catch (error) {
      this.#log(error);
      this.#awaitsHello = false;
      const reply = JSON.stringify({ ok: false, error: reasonOf(error) });
      return { line: reply, failed: true, ...(request?.op === "shutdown" && { exitCode: 1 }) };
    }
  }

  /** Ends the trace after a failure. A second failure must not hide the first one. */
  async abandon(): Promise<void> {
    try {
      await this.#endTrace();
    } catch (error) {
      this.#log(error);
    }
  }

  async #handle(request: Request): Promise<string> {
    switch (request.op) {
      case "hello":
        return this.#hello(request.version);
      case "init":
        return this.#start(request);
      case "step":
        return this.#step(request);
      case "shutdown":
        // The core can send it at any time, because it also does so after a failure.
        await this.#endTrace();
        return '{"ok":true}';
    }
  }

  #hello(version: bigint): string {
    if (!this.#awaitsHello) {
      throw new Error("hello is not the first request");
    }
    this.#awaitsHello = false;
    this.#coreVersion = version;
    return JSON.stringify({
      ok: true,
      protocol_version: Number(PROTOCOL_VERSION),
      compare_fields: this.#config.compareFields,
      known_actions: this.#config.knownActions,
    });
  }

  async #start({ traceIndex, picks }: Request & { op: "init" }): Promise<string> {
    if (this.#coreVersion !== PROTOCOL_VERSION) {
      throw new Error("init came before a hello with a version that this driver speaks");
    }
    if (this.#lastTrace !== undefined && traceIndex !== this.#lastTrace + 1n) {
      throw new Error(`expected trace ${this.#lastTrace + 1n}, but got trace ${traceIndex}`);
    }
    this.#lastTrace = traceIndex;
    await this.#endTrace();
    const driver = await this.#init(picks);
    if (typeof driver?.step !== "function" || typeof driver.project !== "function") {
      throw new Error("init must return a driver with the methods step and project");
    }
    if (this.#usedDrivers.has(driver)) {
      throw new Error("init must create a new driver for each trace");
    }
    this.#usedDrivers.add(driver);
    this.#trace = { driver, index: traceIndex, nextStep: 1n };
    return project(driver);
  }

  async #step({ traceIndex, stepIndex, action, picks }: Request & { op: "step" }): Promise<string> {
    const trace = this.#trace;
    if (trace === undefined) {
      throw new Error("step came without a trace that init started");
    }
    if (traceIndex !== trace.index || stepIndex !== trace.nextStep) {
      throw new Error(
        `expected step ${trace.nextStep} of trace ${trace.index}, but got step ${stepIndex} of trace ${traceIndex}`,
      );
    }
    if (!this.#config.knownActions.includes(action)) {
      throw new Error(`unknown action ${JSON.stringify(action)}`);
    }
    await trace.driver.step(action, picks);
    trace.nextStep++;
    return project(trace.driver);
  }

  async #endTrace(): Promise<void> {
    const trace = this.#trace;
    this.#trace = undefined;
    await trace?.driver.dispose?.();
  }
}

async function project(driver: Driver): Promise<string> {
  const state: unknown = await driver.project();
  if (typeof state !== "object" || state === null || Array.isArray(state)) {
    throw new Error("project must return an object with one property for each variable");
  }
  // One object, the message, is around the state.
  return `{"ok":true,"state":${encodeFields(snapshotFields(state, "variable", 0), 1)}}`;
}

/** JavaScript can throw any value, also one that has no conversion to a string. */
function reasonOf(error: unknown): string {
  const text = error instanceof Error ? error.message : error;
  return (typeof text === "string" && text.trim() !== "" ? text : inspect(error)).toWellFormed();
}
