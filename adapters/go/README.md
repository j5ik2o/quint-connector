# Go adapter

Check Go code against a Quint specification, from an ordinary `go test`. You
need Go 1.23 or later. The module has one package, `quint`, and uses only the
standard library.

| Part | Use |
| ---- | --- |
| `quint.Driver` | Connects your code to the actions and the state of the specification |
| `quint.ReplayFile` and `quint.Run` | Start the `quint-connector` program from a test, and fail the test at the first difference |

The library does not read ITF files, start Quint, or compare states. The
`quint-connector` program does that work, and it talks to the driver with the
[sidecar protocol](../../spec/sidecar-protocol.md).

## Quick start

The [inventory sample](../../examples/go/README.md) is a complete project to
copy. These are the steps for an existing module:

1. Install the program:

   ```sh
   cargo install --git https://github.com/j5ik2o/quint-connector quint-connector-cli
   ```

2. Get the library. It has no release yet, so use the source from a clone of
   this repository:

   ```sh
   git clone https://github.com/j5ik2o/quint-connector ../quint-connector
   go mod edit \
     -require=github.com/j5ik2o/quint-connector/adapters/go@v0.1.0 \
     -replace=github.com/j5ik2o/quint-connector/adapters/go=../quint-connector/adapters/go
   ```

3. Write a driver and a test in a `_test.go` file, as the next section shows.
4. Run the test:

   ```sh
   go test -count=1 ./...
   ```

A difference fails the test with the position, the field, and both values:

```
trace 0 step 3 action Increment: field count diverged: expected 0, actual 1
```

## Write a driver

```go
package counter

import (
	"fmt"
	"os"
	"testing"

	"github.com/j5ik2o/quint-connector/adapters/go/quint"
)

type counterDriver struct {
	counter Counter
}

func (d *counterDriver) Step(action string, picks quint.Picks) error {
	amount := picks.Get("amount").(quint.Integer).Int64()
	switch action {
	case "Increment":
		return d.counter.Add(amount)
	case "Decrement":
		return d.counter.Add(-amount)
	default:
		return fmt.Errorf("no handler for the action %s", action)
	}
}

func (d *counterDriver) Project() (quint.Record, error) {
	return quint.Record{"count": quint.Int(d.counter.Count())}, nil
}

func TestMain(m *testing.M) {
	quint.ServeDrivers(map[string]quint.DriverSpec{
		"counter": {
			Config: quint.Config{
				CompareFields: []string{"count"},
				KnownActions:  []string{"Increment", "Decrement"},
			},
			Init: func(quint.Picks) (quint.Driver, error) { return &counterDriver{}, nil },
		},
	})
	os.Exit(m.Run())
}

func TestCounter(t *testing.T) {
	quint.ReplayFile{
		Driver: quint.TestBinary("counter"),
		Traces: []string{"testdata/traces"},
	}.MustPass(t)
}
```

- **`Init`** runs at the start of every trace, with the picks of state 0. Create
  a new driver and a new implementation there. The library rejects the same
  pointer twice in a row. It cannot detect state in a package variable of your
  implementation, so reset such state there.
- **`Step`** executes one action. Return only when its effect is complete.
- **`Project`** returns the state of the implementation, with a value for each
  name in `CompareFields`.
- **`Close() error`** is optional. The library calls it when the trace ends.
- **An error or a panic** fails the replay with its message. The stack of a panic
  goes to the log. Nothing can recover a panic in another goroutine. It ends the
  driver, and the replay fails.

`picks.Get("amount")` panics if the pick is absent or `None`. If only some
branches of an action use a pick, read it with `picks.Lookup("amount")`. Its
second result is false for `None`, and it still panics for an absent pick.

### How the driver starts

A driver is a process of its own. `quint.TestBinary` lets `quint-connector` start
the test binary a second time. In that process, `quint.ServeDrivers` runs the
driver and does not return, so no test runs there. This needs no second build and
no other file, and it works in the same way on Windows.

- Call `ServeDrivers` first in `TestMain`. In the driver process, all code before
  it runs too.
- If you forget the call, the replay fails and names it.
- With `go test -race`, a data race in the driver also fails the replay.
- `go test -cover` does not count the code that runs in the driver process, and a
  breakpoint there does not stop the debugger of the test.

A driver can also be a program of its own. Call `quint.RunDriver(config, init)`
in its `main` function, build it with `go build`, and name the program:

```go
Driver: quint.Command{"path/to/driver", "argument"},
```

Each element arrives as it is, so do not add quotes. Do not use `go run` here.
It counts the time of the build as the start of the driver.

## Values

| Quint | Read | Write |
| ----- | ---- | ----- |
| integer | `value.(quint.Integer)`, then `BigInt()`, `Int64()`, or `Int()` | `quint.Int(n)` or `quint.BigInt(n)` |
| boolean | `value.(quint.Bool)` | `quint.Bool(b)` |
| string | `value.(quint.String)` | `quint.String(s)` |
| list | `value.(quint.List)`, a slice | `quint.List{a, b}` |
| tuple | `value.(quint.Tuple)`, a slice | `quint.Tuple{a, b}` |
| set | `value.(quint.Set)`, a slice | `quint.Set{a, b}` |
| map | `value.(quint.Map)`, a slice of `quint.Entry` | `quint.Map{{Key: k, Value: v}}` |
| record | `value.(quint.Record)`, a Go map | `quint.Record{"name": v}` |
| variant of a sum type | `value.(quint.Variant)`, with `Tag` and `Value` | `quint.Variant{Tag: "Circle", Value: radius}` |

- A type assertion panics if the value has another type, and the panic fails the
  replay. Use the form with `ok`, or a type switch, to handle several types.
- **Integers have no size limit.** `Int64` and `Int` panic if the integer does not
  fit. `BigInt` always works.
- The order in a `Set` and in a `Map` has no meaning. A repeated element or key is
  an error.
- A record cannot have exactly the fields `tag`, a string, and `value`, because
  its encoding is that of a variant. Such a record is an error.
- Compare values with `quint.Equal`, not with `==`.

## Standard output

The driver uses standard output to answer the program. From the call of
`ServeDrivers` or `RunDriver` on, the library sends other output to standard
error, and standard input is empty. This also covers child processes, and on
Linux and macOS C code.

Three cases make the replay fail:

- output before that call, for example from an `init` function;
- on Windows, output of C code that a driver calls with cgo;
- a process that gets the standard output of the driver before that call, and
  outlives the driver by more than the step time limit, even if it writes nothing.

## Replay from a test

| Type | Traces |
| ---- | ------ |
| `quint.ReplayFile` | Committed files, or directories of them. Quint is not needed. |
| `quint.Run` | New ones that Quint generates. The version of [`QUINT_VERSION`](../../QUINT_VERSION) must be on `PATH`. |

- **`MustPass(t)`** fails the test at once unless the program reports a pass of at
  least one trace. It returns the report.
- **`MustFail(t)`** is for a driver that is wrong on purpose. It returns the
  failure that the program reports. The test fails if the replay passes or cannot
  take place.
- **The test cache.** `go test` repeats an old result as `(cached)` if nothing
  changed. It does not notice a new version of `quint-connector`, a change of a
  trace outside your module, or that `quint.Run` would generate other traces. Use
  `go test -count=1`.
- **The program.** The helper takes the path from `Options.CLI`, then from the
  environment variable `QUINT_CONNECTOR_CLI`, and then searches `PATH`. A setting
  that names no program fails the test. The search does not continue.
- **The version.** Before each replay, the helper asks the program for its
  version. It must be the version of the library.
- **Relative paths** start at the directory of the package.
- **The log** of the driver goes to `t.Log` when the replay ends.
- **Time limits.** `InitTimeout` and `StepTimeout` limit the driver. If the limit
  of `go test -timeout` is near, the helper stops the program, Quint, and the
  driver, and fails the test. It also stops them on Ctrl+C and, on Linux and
  macOS, on SIGTERM and SIGHUP. The signal then ends the test binary. If your own
  code handles the signal, the replay fails about 5 seconds later instead. If
  something kills the test binary on Linux or macOS, the program goes on. It
  waits until Quint ends, which has no time limit, and stops the driver at these
  limits. On Windows, the program, Quint, and the driver end with the test binary.
- **Generated traces.** The program removes them, or the helper if it stops the
  program. On Windows, if something kills the test binary or Ctrl+C ends it, a
  directory with the name `quint-connector-*` can stay in the temporary directory.

`quint.Run` looks for `quint` on `PATH`. On Windows, it also finds the `quint.cmd`
that npm installs. The field `Quint` names another program.

The common settings are in `quint.Options`:

```go
quint.ReplayFile{
	Driver:  quint.TestBinary("counter"),
	Traces:  []string{"testdata/traces"},
	Options: quint.Options{StepTimeout: time.Minute, RestartPerTrace: true},
}.MustPass(t)
```

## Build and test

Build the program first, because the tests use it. Run the commands in this
directory:

```sh
cargo build --package quint-connector-cli
export QUINT_CONNECTOR_CLI="$(git rev-parse --show-toplevel)/target/debug/quint-connector"
gofmt -l .
go vet ./...
go test -race -count=1 ./...
```

The tests replay both suites of the
[conformance set](../../spec/conformance/README.md) and compare the results with
`expected.json`. `go test -tags quint -run NewTraces ./...` also generates new
traces. It needs Quint.

CI tests Go 1.23, the version in `go.mod`, and Go 1.27. The Go project itself
supports only its two latest versions. The library also accepts older ones, so
that a project does not need a newer Go only for its tests.
