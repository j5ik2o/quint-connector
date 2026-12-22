import { formatValue, type QuintValue, quote } from "../value.ts";

/**
 * The first failure that the core found (`spec/replay-protocol.md` §4). A property that does not apply is absent.
 */
export interface ReplayFailure {
  readonly kind:
    | "Divergence"
    | "MissingField"
    | "DriverError"
    | "UnknownAction"
    | "UnreadableStep"
    | "EmptyTrace"
    | "InvalidConfig";
  /** The position of the trace in the replay, from 0. */
  readonly traceIndex?: number;
  /** The step in the trace. Step 0 is the initial state. */
  readonly stepIndex?: number;
  readonly action?: string;
  /** The first compared field that differs or is missing. */
  readonly field?: string;
  /** The value in the specification, for a divergence. */
  readonly expected?: QuintValue;
  /** The value in the implementation, for a divergence. */
  readonly actual?: QuintValue;
  /** The side that lacks the field. */
  readonly missingFrom?: "Specification" | "Implementation" | "Both";
  /** Why the step or the driver failed. */
  readonly reason?: string;
}

/** The replay found a failure, or it could not take place. */
export class ReplayFailedError extends Error {
  override readonly name = "ReplayFailedError";
  /** The report of the core. `undefined` when there is none, for example because the core is not installed. */
  readonly failure: ReplayFailure | undefined;

  constructor(message: string, failure?: ReplayFailure) {
    super(message);
    this.failure = failure;
  }
}

const MISSING_FROM = {
  Specification: "the specification state",
  Implementation: "the implementation state",
  Both: "both states",
};

/** The message that the core prints for the failure. */
export function describeFailure(failure: ReplayFailure): string {
  const { kind, traceIndex, stepIndex, action, field, expected, actual, missingFrom, reason } = failure;
  const step = `trace ${traceIndex} step ${stepIndex}`;
  const position = action === undefined ? step : `${step} action ${action}`;
  switch (kind) {
    case "Divergence":
      return `${position}: field ${field} diverged: expected ${format(expected)}, actual ${format(actual)}`;
    case "MissingField":
      return `${position}: field ${field} is missing from ${missingFrom && MISSING_FROM[missingFrom]}`;
    case "DriverError":
      return `${traceIndex === undefined ? "" : `${position}: `}driver error: ${reason}`;
    case "UnknownAction":
      return `${step}: unknown action ${quote(action ?? "")}`;
    case "UnreadableStep":
      return `${position} is unreadable: ${reason}`;
    case "EmptyTrace":
      return `trace ${traceIndex} has zero states`;
    case "InvalidConfig":
      return `invalid config: ${reason}`;
  }
}

function format(value: QuintValue | undefined): string {
  return value === undefined ? "nothing" : formatValue(value);
}
