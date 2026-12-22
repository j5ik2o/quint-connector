import { asInteger, type Driver, type Picks, runDriver } from "@j5ik2o/quint-connector";

class Counter {
  count = 0n;

  add(amount: bigint): void {
    this.count += amount;
  }
}

/** Adds one too many. */
class BrokenCounter extends Counter {
  override add(amount: bigint): void {
    super.add(amount > 0n ? amount + 1n : amount);
  }
}

class CounterDriver implements Driver {
  readonly #counter: Counter;

  constructor(counter: Counter) {
    this.#counter = counter;
  }

  step(action: string, picks: Picks): void {
    const amount = asInteger(picks.get("amount"));
    switch (action) {
      case "Increment":
        this.#counter.add(amount);
        break;
      case "Decrement":
        this.#counter.add(-amount);
        break;
      default:
        throw new Error(`no handler for the action ${action}`);
    }
  }

  project() {
    return { count: this.#counter.count };
  }
}

const broken = process.argv.includes("--broken");

await runDriver(
  { compareFields: ["count"], knownActions: ["Increment", "Decrement"] },
  () => new CounterDriver(broken ? new BrokenCounter() : new Counter()),
);
