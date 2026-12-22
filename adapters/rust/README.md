# Rust library

Check Rust code against a Quint specification, from an ordinary `cargo test`.
The crate `quint-connector` calls the replay core in the process of the test. It
needs Rust 1.95 or later, but neither the `quint-connector` program nor a second
process.

The library does not read ITF files or compare states itself. It passes your
driver to the core that the program uses, so the results and the messages are
those of the program.

## Quick start

Follow the [quick start in the main README](../../README.md#quick-start-for-rust).
The [inventory sample](../../examples/rust/README.md) is a complete project to
copy.

## Write a driver

- **`DriverConfig::new(compare_fields, known_actions)`** names the state variables
  that must match after every step, in order, and the actions that `step`
  accepts. An empty list and a repeated name fail the replay.
- **The closure of `QuintReplay::new`** runs at the start of every trace, with
  the picks of state 0. Create a new driver and a new implementation there. The
  library drops the previous driver first. It cannot reset a `static` or anything
  else that your implementation shares, so do that in the closure.
- **`step`** executes one action. Return only when its effect is complete.
- **`project`** returns the state of the implementation, with a value for each
  compared field.
- **Return an error** for anything that goes wrong. `?` converts every error type
  and `String` to `DriverError`. A panic, for example from an `assert!` in your
  code, also becomes a failure with the position.

`picks.get("amount")` fails when the pick is absent or `None`. If only some
branches of an action use a pick, read it with `picks.get_optional("amount")`. It
returns `Ok(None)` for `None`, and it still fails for an absent pick.

## Values

| Quint | Read | Write |
| ----- | ---- | ----- |
| integer | `value.as_int()?`, a `&BigInt` | `QuintValue::from(3)`, from every integer type and `BigInt` |
| boolean | `value.as_bool()?` | `QuintValue::from(true)` |
| string | `value.as_str()?` | `QuintValue::from("text")` |
| list | `value.as_list()?`, a slice | `QuintValue::List(vec![a, b])` |
| tuple | `value.as_tuple()?`, a slice | `QuintValue::Tup(vec![a, b])` |
| set | `value.as_set()?`, a `BTreeSet` | `QuintValue::Set(values.collect())` |
| map | `value.as_map()?`, a `BTreeMap` | `QuintValue::Map(entries.collect())` |
| record | `value.as_record()?`, a `BTreeMap` | `QuintValue::record([("name", a)])` |
| variant of a sum type | `value.as_variant()?`, the name and the payload | `QuintValue::variant("Circle", radius)` or `QuintValue::unit_variant("Empty")` |

- Each `as_` method fails when the value has another type.
- Quint integers have no size limit. To read a smaller type, use
  `u32::try_from(value.as_int()?)?`, which fails if the value does not fit. Do
  not cut a number off with `as`.
- `collect` into a set drops a repeated element. If a repetition would be a
  defect of your code, check for it first.

## Replay

| Method | Traces |
| ------ | ------ |
| `replay_files(paths)` | Committed files, or directories of them. Quint is not needed. |
| `run(&simulation)` | New ones that Quint generates. The version of [`QUINT_VERSION`](../../QUINT_VERSION) must be on `PATH`. |

```rust
let simulation = Simulation::new("spec/counter.qnt", "counter").max_steps(20).traces(50).max_samples(50);
replay.run(&simulation).unwrap();
```

- **The result** is `Ok` only if at least one trace was replayed and all of them
  passed. Use `unwrap` or return the error from the test. Both show the message of
  the core.
- **`ReplayFailedError::failure`** has the parts of the report, for a test that
  expects a failure. It is `None` if there was no replay, for example because a
  file is missing.
- **Relative paths** start at the directory of your package.
- **The seed.** `replay.seed("0x51ab")` sets it. Otherwise `run` uses the
  environment variable `QUINT_SEED`, or a new seed. The report of `run` always
  names it. `replay_files` only shows the seed that you set.
- **Quint.** `run` looks for `quint` on `PATH`. On Windows, it also finds the
  `quint.cmd` that npm installs. `simulation.quint("path/to/quint")` names another
  program.

Keep a negative control: a test that breaks your code on purpose and expects the
failure. The [sample](../../examples/rust/tests/inventory_mbt/main.rs) has one.

## Limits

- There is no time limit, because the driver runs in the thread of the test. Code
  that hangs also hangs `cargo test`.
- A stack overflow or an abort ends the test process without a report.
- On Linux and macOS, `run` installs a handler for SIGHUP, SIGINT, and SIGTERM, so
  that Quint and the generated traces do not outlive the test process. It stays
  until that process ends, and it ends the process even if your code has a handler
  of its own. If the process ignores SIGHUP at the first `run`, for example because
  `nohup` started it, it goes on ignoring it. On Windows, the handler does the
  same for Ctrl+C, Ctrl+Break, and the end of the console.
- Traces from `quint test` and `quint verify` are not supported.

## This library or quint-connect?

[quint-connect](https://github.com/quint-co/quint-connect) is the official
library for Rust, by Informal Systems. This project is independent of it. The
table compares this library with quint-connect 0.1.2.

| | quint-connect | This library |
| - | ------------- | ------------ |
| Traces | Quint generates them in every test run, with `quint run` or `quint test` | Committed files, or new ones from `quint run` |
| Quint | Must be installed to run the tests | Only for new traces, and only the pinned version |
| Definition of a test | Attributes `#[quint_run]` and `#[quint_test]`, and the macro `switch!` for actions and picks | An ordinary `#[test]`, with a `match` on the action |
| State | Your own type. serde reads it from the trace, and `==` compares it. | A value for each compared variable |
| State inside another variable, for example with Choreo | A path in the configuration | Not supported, only whole variables |
| Difference | Says that the states diverge. With `QUINT_VERBOSE=1`, it also prints the trace, each step with its picks, and a diff of the two states. | Names the trace, the step, the action, and the first field that differs, with both values |
| Other languages | No, only Rust | The same traces also run in [other languages](../README.md) |
| Installation | From crates.io | From this repository. It is not published. |

Use quint-connect if you test only Rust code, want little code for each test and
typed states, or need `quint test` or Choreo.

Use this library if the tests must run without Quint, for example in CI, if you
want to keep the traces that once found a bug, or if implementations in several
languages must follow one specification.

## Build and test

```sh
cargo test --package quint-connector
```

The tests replay both suites of the
[conformance set](../../spec/conformance/README.md) and compare the results with
`expected.json`. To generate new traces too, which needs Quint, add
`-- --ignored`.
