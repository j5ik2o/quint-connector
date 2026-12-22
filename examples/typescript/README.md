# Inventory sample in TypeScript

The TypeScript implementation of the [inventory sample](../inventory/README.md).
Read that guide first. It explains the specification, the traces, and how
to read a failure.

You need Node.js 22.18 or later and the `quint-connector` program. You do not
need Quint. Install the program with a Rust toolchain:

```
cargo install --git https://github.com/j5ik2o/quint-connector quint-connector-cli
```

Then build the library, which is not on npm yet, and run the tests. From the
root of this repository:

```
npm ci --prefix adapters/typescript
cd examples/typescript
npm ci
npm test
```

If `quint-connector` is not on `PATH`, set the environment variable
`QUINT_CONNECTOR_CLI` to the path of the program.

| File | Content |
| ---- | ------- |
| `src/inventory.ts` | The inventory. Ordinary code that knows nothing about Quint. |
| `test/inventory-driver.ts` | The driver program: calls the inventory and projects its state |
| `test/inventory.test.ts` | The tests: replay the traces, and catch the bug |
| `test/broken-inventory.ts` | An inventory with a deliberate bug in `cancel` |

The library is a development dependency only, so it never becomes part of
your application. `quint-connector` starts the driver in a process of its own.
A breakpoint in the driver or in the inventory therefore does not stop when
you debug the test.

## See it fail

In `src/inventory.ts`, change `canCancel` so that it refuses only shipped
reservations:

```ts
return reservation.status !== "shipped";
```

Run the tests again. `the inventory follows the specification` fails with the
message that the guide explains:

```
trace 0 step 15 action Cancel: field available diverged: expected Map("keyboard" -> 3, "mouse" -> 8), actual Map("keyboard" -> 3, "mouse" -> 9)
```

## Use it for your own code

1. Copy this directory. Copy your specification and its traces, or
   `../inventory`, next to your code.
2. Build a package of the library in a clone of this repository:

   ```
   cd adapters/typescript
   npm ci
   npm pack
   ```

3. Copy the file `j5ik2o-quint-connector-0.1.0.tgz` to your project and
   install it there:

   ```
   npm install --save-dev ./j5ik2o-quint-connector-0.1.0.tgz
   ```

4. In `test/inventory.test.ts`, change `TRACES`, and run `npm test`. The tests of
   the inventory must still pass.
5. Replace the inventory with your code. In the driver, change `step`,
   `project`, and the call of `runDriver`.
6. In the test, change the expected number of traces and steps. Break your code
   on purpose, and check that the test fails. Keep that negative control, as
   `BrokenInventory` does here.

A driver can also be plain JavaScript. The
[adapter guide](../../adapters/typescript/README.md#in-javascript) shows one, and
it explains the values and the options.
