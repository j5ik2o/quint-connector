# TypeScript and JavaScript adapter

Check TypeScript or JavaScript code against a Quint specification, from a
test. You need Node.js 22.18 or later. The package is compiled JavaScript with
type definitions and has no dependencies.

| Import | Use |
| ------ | --- |
| `@j5ik2o/quint-connector` | The driver: connects your code to the actions and the state of the specification |
| `@j5ik2o/quint-connector/testing` | `replayFile` and `run`: start the `quint-connector` program from a test and report the result |

The library does not read ITF files, start Quint, or compare states. The
`quint-connector` program does that work, and it talks to the driver with the
[sidecar protocol](../../spec/sidecar-protocol.md).

## Quick start

The [inventory sample](../../examples/typescript/README.md) is a complete
project to copy. These are the steps for an existing project:

1. Install the program:

   ```sh
   cargo install --git https://github.com/j5ik2o/quint-connector quint-connector-cli
   ```

2. Install the library. It is not on npm yet, so build the package from a clone
   of this repository:

   ```sh
   cd quint-connector/adapters/typescript
   npm ci
   npm pack
   ```

   Then install the file in your project, which must use ECMAScript modules
   (`"type": "module"` in `package.json`):

   ```sh
   npm install --save-dev path/to/j5ik2o-quint-connector-0.1.0.tgz vitest
   ```

3. Write a driver, as the next section shows.
4. Replay your traces in a test:

   ```ts
   import { join } from "node:path";
   import { nodeDriver, replayFile } from "@j5ik2o/quint-connector/testing";
   import { test } from "vitest";

   const driver = nodeDriver(join(import.meta.dirname, "counter-driver.ts"));
   const traces = join(import.meta.dirname, "traces");

   test("the counter follows the specification", { timeout: 60_000 }, async ({ signal }) => {
     await replayFile(driver, [traces], { signal });
   });
   ```

A difference fails the test with the position, the field, and both values:

```
trace 0 step 3 action Increment: field count diverged: expected 0, actual 1
```

## Write a driver

A driver is a program of its own with one call to `runDriver`. The
`quint-connector` program starts it.

### In TypeScript

```ts
import { asInteger, type Driver, type Picks, runDriver } from "@j5ik2o/quint-connector";
import { Counter } from "../src/counter.ts";

class CounterDriver implements Driver {
  readonly #counter = new Counter();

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

await runDriver(
  { compareFields: ["count"], knownActions: ["Increment", "Decrement"] },
  () => new CounterDriver(),
);
```

Node.js runs this file without a build, because it removes the types. It does
not support syntax that needs a translation, such as `enum` and JSX. For such
code, compile the driver first, or [use a loader](#react-and-other-code-that-needs-a-loader).
Set `erasableSyntaxOnly` in `tsconfig.json` to find this syntax.

### In JavaScript

```js
import { asInteger, runDriver } from "@j5ik2o/quint-connector";
import { Counter } from "../src/counter.js";

class CounterDriver {
  #counter = new Counter();

  step(action, picks) {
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

await runDriver(
  { compareFields: ["count"], knownActions: ["Increment", "Decrement"] },
  () => new CounterDriver(),
);
```

The library checks every value when the driver runs, so a wrong type is also an
error in JavaScript.

### The parts of a driver

- **The second argument of `runDriver`** runs at the start of every trace, with
  the picks of state 0. Create a new driver and a new implementation there. The
  library rejects a driver that it has used before. It cannot detect state in a
  module of your implementation, so reset such state there.
- **`step`** executes one action. The library waits for a returned promise, so
  `await` everything that the action starts.
- **`project`** returns the state of the implementation, with a property for
  each name in `compareFields`. It can return a promise.
- **`dispose`** is optional. The library calls it when the trace ends.
- **Throw an error** for anything that goes wrong. The replay then fails with
  the message, and the stack trace goes to standard error.

`runDriver` does not return. It exits the process.

`picks.get("amount")` throws when the pick is absent or `None`. If only some
branches of an action use a pick, read it with `picks.getOptional("amount")`. It
returns `undefined` for `None`, and it still throws for an absent pick.

### React and other code that needs a loader

A test of a reducer or a store needs nothing special: call it from `step`, and
return its state from `project`. To test a component, render it in the driver
with [jsdom](https://github.com/jsdom/jsdom), trigger events in `step` inside
`act`, and read the document in `project`. Start a `.tsx` driver with a loader,
for example [tsx](https://tsx.hirok.io/):

```ts
await replayFile([process.execPath, "--import", "tsx", "test/form-driver.tsx"], ["test/traces"]);
```

## Values

| Quint | Read | Write |
| ----- | ---- | ----- |
| integer | `asInteger(value)`, a `bigint` | a `bigint` |
| boolean | `asBoolean(value)` | a `boolean` |
| string | `asString(value)` | a `string` |
| list | `asList(value)`, an array | an array |
| tuple | `asTuple(value)`, an array | `new QuintTuple(a, b)` |
| set | `asSet(value)`, a `QuintSet` | `new QuintSet(elements)` |
| map | `asMap(value)`, a `QuintMap` | `new QuintMap(entries)` |
| record | `asRecord(value)`, an object | a plain object |
| variant of a sum type | `asVariant(value)`, with `tag` and `value` | `new QuintVariant("Circle", radius)` or `new QuintVariant("Empty")` |

- Each function throws when the value has another type or is `undefined`.
- **A `number` is never a Quint integer.** Write `BigInt(count)`. To read an
  integer as a `number`, use `asNumber`. It throws when a `number` cannot hold
  the integer exactly.
- `QuintSet` and `QuintMap` compare elements and keys by content, so
  `set.has(new QuintTuple(1n, 2n))` works. Their constructors accept a
  JavaScript `Set` or `Map`. A repeated element or key is an error.
- A record cannot have exactly the fields `tag`, a string, and `value`, because
  its encoding is that of a variant. Such a record is an error.
- An object of a class is not a record. Name its properties:
  `{ name: user.name }`.

## Standard output

The driver uses standard output to answer the program. From the call of
`runDriver` on, the library sends other output to standard error, and standard
input is empty.

| Output of | Linux and macOS | Windows |
| --------- | --------------- | ------- |
| `console.log` and `process.stdout` | redirected | redirected |
| `fs.writeSync(1, ...)`, native code, and child processes with `stdio: "inherit"` | redirected | **not redirected** |

Output that is not redirected makes the replay fail. On Windows, a child process
or native code that reads the standard input of the driver can also take a
request. Start such a child process with `stdio: ["ignore", "pipe", "inherit"]`.
Linux works like Windows if one of the standard streams of the driver is a
socket, for example because another Node.js program starts `quint-connector`
with piped output. `replayFile` and `run` avoid this.

On Windows, a child process with `stdio: "inherit"` and `detached: true` that
outlives the driver by more than `stepTimeoutMs` makes a correct replay fail with
a timeout, even if it writes nothing. Use `stdio: "ignore"` for it.

The library cannot redirect output that comes before `runDriver`. JavaScript
runs imports first, so a module that writes to standard output while it loads
makes the replay fail. Load such a module with `await import(...)` in the second
argument of `runDriver`.

## Replay from a test

| Function | Traces |
| -------- | ------ |
| `replayFile(driver, traces, options)` | Committed files, or directories of them. Quint is not needed. |
| `run(driver, spec, main, options)` | New ones that Quint generates. The version of [`QUINT_VERSION`](../../QUINT_VERSION) must be on `PATH`. |

- **The driver.** `nodeDriver(file, ...args)` starts a file with the Node.js
  that runs the test. For another program, use an array:
  `["path/to/program", "argument"]`. Do not add quotes.
- **The program.** The helper takes the path from the option `cli`, then from
  the environment variable `QUINT_CONNECTOR_CLI`, and then searches `PATH`. A
  setting that names no program fails the test. The search does not continue.
- **The result.** The promise resolves only if the program exits with code 0 and
  reports a pass of at least one trace. Otherwise it rejects with a
  `ReplayFailedError`. Its `failure` holds the parts of the report, for a test
  that expects a failure. It is `undefined` if there is no result, for example
  because the program is missing.
- **Relative paths** start at the working directory.
- **The log** of the driver goes to `console.error` when the replay ends.
- **Time limits.** Vitest stops waiting after 5 seconds by default, so set a
  longer `timeout`. Pass the `signal` of the test, so that the program, Quint,
  and the driver stop when Vitest cancels it. `initTimeoutMs` and
  `stepTimeoutMs` limit the driver.
- **The end of the test process.** On Linux and macOS, a small `/bin/sh` process
  watches the test process during the replay. If the test process ends in any
  way, the shell stops the program, and the program stops Quint and the driver.
  Windows has no such watcher. There, Ctrl+C in the terminal also stops all of
  them. If something kills the test process, the program and Quint end with it,
  and the driver ends after its current request. A driver that hangs goes on
  without a time limit. In both cases, directories with the name
  `quint-connector-*` can stay in the temporary directory.

The other options are `seed` and `restartPerTrace`, and for `run` also
`maxSamples`, `maxSteps`, `traceCount`, and `quint`, the path of Quint. The
helper does not depend on Vitest, so it also works in other test frameworks.

## Build and test

Build the program first, because the tests use it. Run the commands in this
directory:

```sh
cargo build --package quint-connector-cli
export QUINT_CONNECTOR_CLI="$(git rev-parse --show-toplevel)/target/debug/quint-connector"
npm ci
npm test
```

The tests replay both suites of the
[conformance set](../../spec/conformance/README.md) and compare the results with
`expected.json`. The drivers are in `test/drivers`, each with a broken variant,
which `--broken` selects. `counter-driver.js` is plain JavaScript.
`npm run test:quint` also generates new traces. It needs Quint. To format the
code, run `npx biome check --write`.
