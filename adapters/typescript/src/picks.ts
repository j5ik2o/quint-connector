import { type QuintRecord, QuintTuple, type QuintValue, QuintValueError, QuintVariant } from "./value.ts";

/** The nondeterministic picks of one state of a trace. */
export class Picks {
  readonly #picks = new Map<string, QuintValue | undefined>();

  constructor(picks: QuintRecord) {
    for (const [name, pick] of Object.entries(picks)) {
      this.#picks.set(name, unwrap(name, pick));
    }
  }

  /** The value of a pick that the action needs. Fails when the pick is absent or `None`. */
  get(name: string): QuintValue {
    const value = this.getOptional(name);
    if (value === undefined) {
      throw new QuintValueError(`the pick ${JSON.stringify(name)} is None, but the action needs it`);
    }
    return value;
  }

  /**
   * The value of a pick that only some branches of the action use, or `undefined` when it is `None`. Fails when the
   * pick is absent, because the name is then wrong.
   */
  getOptional(name: string): QuintValue | undefined {
    if (!this.#picks.has(name)) {
      throw new QuintValueError(`the request has no pick ${JSON.stringify(name)}`);
    }
    return this.#picks.get(name);
  }
}

function unwrap(name: string, pick: QuintValue): QuintValue | undefined {
  if (pick instanceof QuintVariant) {
    if (pick.tag === "Some") {
      return pick.value;
    }
    if (pick.tag === "None" && pick.value instanceof QuintTuple && pick.value.elements.length === 0) {
      return undefined;
    }
  }
  throw new QuintValueError(`the pick ${JSON.stringify(name)} is neither Some nor None`);
}
