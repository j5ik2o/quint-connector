# Inventory sample in Go

The Go implementation of the [inventory sample](../inventory/README.md).
Read that guide first. It explains the specification, the traces, and how
to read a failure.

You need Go 1.23 or later and the `quint-connector` program. You do not need
Quint. Install the program with a Rust toolchain:

```
cargo install --git https://github.com/j5ik2o/quint-connector quint-connector-cli
```

Then run the tests in this directory:

```
go test -count=1 ./...
```

If `quint-connector` is not on `PATH`, set the environment variable
`QUINT_CONNECTOR_CLI` to the path of the program.

| File | Content |
| ---- | ------- |
| `inventory.go` | The inventory. Ordinary code that knows nothing about Quint. |
| `driver_test.go` | The driver: calls the inventory and projects its state |
| `inventory_test.go` | The tests: replay the traces, and catch the bug |
| `broken_test.go` | A `Cancel` with a deliberate bug |

Only the test files use the library, so it never becomes part of your
application. `quint-connector` starts the test binary a second time as the
driver. A breakpoint in the driver or in the inventory therefore does not stop
when you debug the test.

Use `-count=1`, because the traces are outside this module. Without it, `go test`
can repeat an old result after a trace has changed.

## See it fail

In `inventory.go`, change `Cancel` so that it refuses only shipped
reservations:

```go
if reservation.Status == Shipped {
```

Run the tests again. `TestInventoryFollowsTheSpecification` fails with the
message that the guide explains:

```
trace 0 step 15 action Cancel: field available diverged: expected Map("keyboard" -> 3, "mouse" -> 8), actual Map("keyboard" -> 3, "mouse" -> 9)
```

## Use it for your own code

1. Copy this directory. Copy your specification and its traces, or
   `../inventory`, next to your code.
2. Get the library, for example as a Git submodule:

   ```
   git submodule add https://github.com/j5ik2o/quint-connector third_party/quint-connector
   ```

3. In `go.mod`, change the path after `replace` to the directory `adapters/go` of
   the library. In `inventory_test.go`, change `traces`.
4. Run the tests. The tests of the inventory must still pass.
5. Replace `inventory.go` with your code.
6. In `driver_test.go`, change `config`, `newDriver`, `Step`, and `Project`.
7. In `inventory_test.go`, change the expected number of traces and steps. Break
   your code on purpose, and check that the test fails. Keep that negative
   control, as `brokenCancel` does here.

The [adapter guide](../../adapters/go/README.md) explains the values, the
options, and how to replay newly generated traces.
