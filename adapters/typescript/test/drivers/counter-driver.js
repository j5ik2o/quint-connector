// Plain JavaScript. Node.js runs this file as it is, without TypeScript and without a build.
import { asInteger, runDriver } from "@j5ik2o/quint-connector";

class Counter {
  count = 0n;

  add(amount) {
    this.count += amount;
  }
}

class CounterDriver {
  #counter = new Counter();
  #broken;

  constructor(broken) {
    this.#broken = broken;
  }

  step(action, picks) {
    const amount = asInteger(picks.get("amount"));
    switch (action) {
      case "Increment":
        this.#counter.add(this.#broken ? amount + 1n : amount);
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
  () => new CounterDriver(broken),
);
