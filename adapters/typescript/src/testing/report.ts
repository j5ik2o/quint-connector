import { decodeValue } from "../codec.ts";
import { isJsonArray, isJsonObject, JsonNumber, type JsonObject, type JsonValue, parseJson } from "../json.ts";
import type { CoreResult } from "./core.ts";
import { describeFailure, ReplayFailedError, type ReplayFailure } from "./replay-failed-error.ts";

/** The report of a replay that passed. */
export interface ReplayReport {
  /** The seed of the traces, when it is known. */
  readonly seed?: string;
  /** One entry for each trace, in order. There is at least one. */
  readonly traces: readonly ReplayedTrace[];
}

/** A trace that passed. */
export interface ReplayedTrace {
  /** The position of the trace in the replay, from 0. */
  readonly traceIndex: number;
  /** How many steps were compared after the initial state. */
  readonly stepsChecked: number;
}

/** The report format of `spec/sidecar-protocol.md` §5.2. */
export function readReport({ exitCode, output, errors }: CoreResult): ReplayReport {
  if (output === "" && exitCode !== 0) {
    throw new ReplayFailedError(`quint-connector stopped before it could replay a trace\n${errors.trim()}`);
  }
  let report: ReplayReport | Failed;
  try {
    report = decodeReport(output);
    if ("failure" in report === (exitCode === 0)) {
      throw new Error("the exit code contradicts the report");
    }
  } catch (error) {
    throw new ReplayFailedError(
      `cannot read the report of quint-connector: ${(error as Error).message} (exit code ${exitCode})\n${errors.trim()}`,
    );
  }
  if ("failure" in report) {
    const seed = report.seed === undefined ? "" : ` (seed ${report.seed})`;
    throw new ReplayFailedError(describeFailure(report.failure) + seed, report.failure);
  }
  return report;
}

interface Failed {
  readonly seed?: string;
  readonly failure: ReplayFailure;
}

function decodeReport(text: string): ReplayReport | Failed {
  const report = object(parseJson(text));
  const seed = report.has("seed") ? { seed: string(report.get("seed")) } : {};
  switch (report.get("outcome")) {
    case "pass": {
      expectKeys(report, ["outcome", "traces"], ["seed"]);
      const traces = array(report.get("traces")).map(decodeTrace);
      if (traces.length === 0) {
        throw new Error("it names no trace");
      }
      return { ...seed, traces };
    }
    case "fail":
      expectKeys(report, ["outcome", "failure"], ["seed"]);
      return { ...seed, failure: decodeFailure(object(report.get("failure"))) };
    default:
      throw new Error("the outcome is neither pass nor fail");
  }
}

function decodeTrace(json: JsonValue): ReplayedTrace {
  const trace = object(json);
  expectKeys(trace, ["trace_index", "steps_checked"]);
  return { traceIndex: index(trace.get("trace_index")), stepsChecked: index(trace.get("steps_checked")) };
}

const POSITION = ["trace_index", "step_index", "action"];

/** The keys of each kind of failure, without `kind`. Some keys of a kind can be absent. */
const FAILURE_KEYS: Readonly<Record<ReplayFailure["kind"], readonly (readonly string[])[]>> = {
  Divergence: [[...POSITION, "field", "expected", "actual"]],
  MissingField: [[...POSITION, "field", "missing_from"]],
  DriverError: [["reason"], [...POSITION, "reason"]],
  UnknownAction: [POSITION],
  UnreadableStep: [
    ["trace_index", "step_index", "reason"],
    [...POSITION, "reason"],
  ],
  EmptyTrace: [["trace_index"]],
  InvalidConfig: [["reason"]],
};

const PROPERTIES: Readonly<Record<string, (json: JsonValue | undefined) => Partial<ReplayFailure>>> = {
  trace_index: (json) => ({ traceIndex: index(json) }),
  step_index: (json) => ({ stepIndex: index(json) }),
  action: (json) => ({ action: string(json) }),
  field: (json) => ({ field: string(json) }),
  expected: (json) => ({ expected: decodeValue(present(json)) }),
  actual: (json) => ({ actual: decodeValue(present(json)) }),
  missing_from: (json) => ({ missingFrom: side(json) }),
  reason: (json) => ({ reason: string(json) }),
};

function decodeFailure(json: JsonObject): ReplayFailure {
  const kind = string(json.get("kind"));
  if (!isKind(kind)) {
    throw new Error(`unknown kind ${JSON.stringify(kind)}`);
  }
  const keys = FAILURE_KEYS[kind].find((form) => hasKeys(json, ["kind", ...form]));
  if (keys === undefined) {
    throw new Error(`a ${kind} has the wrong keys: ${[...json.keys()].join(", ")}`);
  }
  return Object.assign({ kind }, ...keys.map((key) => PROPERTIES[key]?.(json.get(key))));
}

function isKind(kind: string): kind is ReplayFailure["kind"] {
  return Object.hasOwn(FAILURE_KEYS, kind);
}

function side(json: JsonValue | undefined): "Specification" | "Implementation" | "Both" {
  if (json === "Specification" || json === "Implementation" || json === "Both") {
    return json;
  }
  throw new Error("missing_from has an unknown value");
}

function hasKeys(json: JsonObject, required: readonly string[], optional: readonly string[] = []): boolean {
  return (
    required.every((key) => json.has(key)) &&
    [...json.keys()].every((key) => required.includes(key) || optional.includes(key))
  );
}

function expectKeys(json: JsonObject, required: readonly string[], optional?: readonly string[]): void {
  if (!hasKeys(json, required, optional)) {
    throw new Error(`it has the wrong keys: ${[...json.keys()].join(", ")}`);
  }
}

function present(json: JsonValue | undefined): JsonValue {
  if (json === undefined) {
    throw new Error("a key is missing");
  }
  return json;
}

function object(json: JsonValue | undefined): JsonObject {
  const value = present(json);
  if (!isJsonObject(value)) {
    throw new Error("expected an object");
  }
  return value;
}

function array(json: JsonValue | undefined): readonly JsonValue[] {
  const value = present(json);
  if (!isJsonArray(value)) {
    throw new Error("expected an array");
  }
  return value;
}

function string(json: JsonValue | undefined): string {
  if (typeof json !== "string") {
    throw new Error("expected a string");
  }
  return json;
}

function index(json: JsonValue | undefined): number {
  const value = json instanceof JsonNumber && /^[0-9]+$/.test(json.text) ? Number(json.text) : undefined;
  if (value === undefined || !Number.isSafeInteger(value)) {
    throw new Error("expected an integer that is not negative");
  }
  return value;
}
