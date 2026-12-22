import type { Picks } from "./picks.ts";
import type { QuintRecord } from "./value.ts";

/** The comparison scope and the actions of a driver. */
export interface DriverConfig {
  /** The state variables that the core compares after every step, in order. */
  readonly compareFields: readonly string[];
  /** The actions that {@link Driver.step} accepts. `init` is implied. */
  readonly knownActions: readonly string[];
}

/** Connects one implementation to the specification, for one trace. The library waits for each promise. */
export interface Driver {
  /** Executes one action. Return, or resolve, only when its effect is complete. */
  step(action: string, picks: Picks): void | Promise<void>;
  /** The state of the implementation. It needs a property for each name in {@link DriverConfig.compareFields}. */
  project(): QuintRecord | Promise<QuintRecord>;
  /** Releases what this trace used. The library calls it when the trace ends. */
  dispose?(): void | Promise<void>;
}

/**
 * Creates a new driver, with a new implementation, from the picks of state 0. The library calls it at the start of
 * every trace.
 */
export type InitDriver = (picks: Picks) => Driver | Promise<Driver>;
