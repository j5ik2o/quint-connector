# quint-connector

[![CI](https://github.com/j5ik2o/quint-connector/actions/workflows/ci.yml/badge.svg)](https://github.com/j5ik2o/quint-connector/actions/workflows/ci.yml)

A multilingual model-based testing (MBT) replay core: replay Quint
ITF traces against an implementation, one step at a time, comparing
observable state after every step.

**This is NOT official quint-connect.** Official quint-connect is a
Rust-only MBT framework by Informal Systems
(https://github.com/quint-co/quint-connect). quint-connector is a
separate project: one Rust core plus thin per-language adapters, so
the same Quint specification can be replayed against Rust, Java, C#,
TypeScript, JavaScript, C, Go, and Flutter implementations. For Rust
code, [compare the two](adapters/rust/README.md#this-library-or-quint-connect).

## The idea

Quint is the behaviour master. A Quint specification (`.qnt`) is
simulated by the Quint CLI, which produces execution traces in ITF
(Informal Trace Format) JSON. quint-connector replays each trace
against a real implementation and fails at the first step where the
implementation's observable state diverges from the specification's
state. The failure report names the trace index, the step index, the
action, and the divergent field, so it can be reproduced from the
seed alone.

The design follows Kato Junichi's "QuintとLeanで生成コードを決定論的
に収束させる方法"
(https://zenn.dev/j5ik2o/articles/42b724a8f7b533): Quint is the
behaviour master, the core splits into a pure Functional Core and a
thin Imperative Shell, Lean theorems come from Quint (not in this
phase), and introduction is staged (Lv.0–Lv.4).

## Structure (3 layers)

```
quint-connector/
  spec/                  # Layer 1: Quint specs (behaviour master) + docs
    counter.qnt          # counter spec, written from requirements only
    replay.qnt           # replay-loop spec (the core's own behaviour master)
    itf.md               # ITF value decoding rules (single definition)
    replay-protocol.md   # replay protocol (single definition)
    sidecar.qnt          # core/driver exchange spec (behaviour master)
    sidecar-protocol.md  # messages between the core and a driver process
    conformance/         # same spec + same traces + same expected result
      counter.qnt
      counter_0..9.itf.json
      expected.json
      values/            # every value type, large integers, nondet in init
  core/                  # Layer 2: the Rust core (one core, not per language)
    src/domain/          # Functional Core: pure Rust, no I/O
    src/shell/           # Imperative Shell: Quint CLI, file reading, driver process
    tests/               # domain tests, and the conformance set 1:1
  cli/                   # the `quint-connector` binary (thin)
    examples/            # reference drivers for a separate process
  adapters/              # Layer 3: thin per-language adapters (Phase 2+)
    rust/                # Rust library for cargo test, which calls the core in process
    java/                # Java library for drivers, and a JUnit 5 helper
    flutter/             # Dart library for drivers, and a helper for dart test and flutter test
    csharp/              # C# library for drivers, and an xUnit helper
    typescript/          # TypeScript and JavaScript library for drivers, and a test helper
    c/                   # C library for drivers, and a CTest helper
    go/                  # Go library for drivers, and a helper for go test
  release/               # scripts that build and check the packages, see RELEASING.md
  examples/counter/      # driver for the traits of the core, used by its tests
    src/lib.rs
  examples/inventory/    # realistic sample: spec, traces, and guide (all languages)
  examples/rust/         # the inventory sample in Rust
  examples/java/         # the inventory sample in Java
  examples/flutter/      # the inventory sample in Dart and Flutter
  examples/csharp/       # the inventory sample in C#
  examples/typescript/   # the inventory sample in TypeScript
  examples/c/            # the inventory sample in C
  examples/go/           # the inventory sample in Go
  examples/device-cloud/ # a C device and a Java server, tested together
```

The Functional Core (`core/src/domain/`) contains no I/O, no
filesystem access, no process spawning, no clock, and no randomness:
ITF decoding to canonical Quint values (integers are
arbitrary-precision, never `i64` and never JSON numbers), one-step
replay decisions, state comparison within a spec-declared scope,
first-divergence diagnosis, and seed handling as pure functions.
The Imperative Shell (`core/src/shell/`) is thin: it invokes the
Quint CLI, reads `.itf.json` files, and starts the driver process and
talks to it as defined in
[`spec/sidecar-protocol.md`](spec/sidecar-protocol.md).

## Pinned Quint version

**Quint 0.35.0** (see `QUINT_VERSION`). `quint-connector run`
refuses to generate traces under any other Quint version.

Install it with:

```
npm install -g @informalsystems/quint@0.35.0
quint --version   # must print 0.35.0
```

## Install

### Java and C#: GitHub Packages

The packages contain the program for Linux, macOS, and Windows, so you need no
Rust toolchain. They come from
[GitHub Packages](https://docs.github.com/en/packages/learn-github-packages/introduction-to-github-packages#authenticating-to-github-packages),
which wants a login even for public packages:

1. Create a [personal access token (classic)](https://github.com/settings/tokens/new?scopes=read:packages&description=read+packages)
   with the scope `read:packages` and no other. GitHub Packages does not take
   fine-grained tokens.
2. Give your user name and the token to the build as environment variables. This
   works in bash and zsh, and keeps the token out of the shell history:

   ```sh
   export GITHUB_PACKAGES_USER=<your GitHub user name>
   read -rs GITHUB_PACKAGES_TOKEN && export GITHUB_PACKAGES_TOKEN
   ```

   In PowerShell 7:

   ```powershell
   $env:GITHUB_PACKAGES_USER = '<your GitHub user name>'
   $env:GITHUB_PACKAGES_TOKEN = Read-Host -MaskInput
   ```

3. Tell your build tool to use these variables, for
   [Gradle or Maven](adapters/java/README.md#get-the-packages) or for
   [NuGet](adapters/csharp/README.md#get-the-packages). Never write the token
   into a file of your project.

In GitHub Actions, you need no token of your own. Let the job read packages, and
give the variables to the step that downloads them:

```yaml
jobs:
  test:
    runs-on: ubuntu-latest
    permissions:
      contents: read
      packages: read
    steps:
      - uses: actions/checkout@v7
      - run: ./gradlew test # or: dotnet test
        env:
          GITHUB_PACKAGES_USER: ${{ github.actor }}
          GITHUB_PACKAGES_TOKEN: ${{ github.token }}
```

We have tried this token with public Maven packages of another repository, but
not with NuGet packages of another repository. If GitHub refuses it, store your
own token from step 1 as a secret of the repository, and use that instead of
`github.token`.

Maven also needs its [settings file](adapters/java/README.md#maven) there.

### Build the program from the source

Java and C# need this only on a platform that the packages do not contain, such as
Windows on arm64.

This requires a Rust toolchain and Quint 0.35.0 (see above). `run`
needs `quint` on PATH; `replay-file` does not. On Windows, `run` also finds the
`quint.cmd` that npm installs.

Install the `quint-connector` binary from GitHub:

```
cargo install --git https://github.com/j5ik2o/quint-connector quint-connector-cli
```

This installs the `quint-connector` executable into `~/.cargo/bin`;
make sure that directory is on your PATH. Update it with the same
command plus `--force`. The program and the library of your language must
have the same version. `quint-connector --version` shows it.

From a local checkout, the same binary installs with:

```
cargo install --path cli
```

## Learn by example

Start with the [inventory sample](examples/inventory/README.md). It is a
guide to writing a specification, choosing the compared state, writing
a driver, and reading a failure. Copy the implementation in your language:

- [Rust](examples/rust/README.md)
- [Java](examples/java/README.md), with JUnit 5
- [Dart and Flutter](examples/flutter/README.md), with `flutter test`
- [C#](examples/csharp/README.md), with xUnit
- [TypeScript](examples/typescript/README.md), with Vitest
- [C](examples/c/README.md), with CTest
- [Go](examples/go/README.md), with `go test`

The [device and server sample](examples/device-cloud/README.md) goes one step
further. One driver controls a C program and a Java server that exchange JSON
messages over a network that fails.

## Quick start for Rust

You need Rust 1.95 or later. You do not need the `quint-connector` program,
and you do not need Quint to replay committed traces.

1. Add the library. It is not on crates.io yet:

   ```toml
   [dev-dependencies]
   quint-connector = { git = "https://github.com/j5ik2o/quint-connector" }
   ```

2. Put traces of your specification into `tests/traces`, for example the
   `counter_*.itf.json` files in [`spec/conformance`](spec/conformance). To
   generate traces, see the [inventory sample](examples/inventory/README.md#step-3-generate-the-traces).
3. Write a test, for example `tests/counter.rs`. The driver executes the
   actions of the specification on your code, and shows the state of your code:

   ```rust
   use my_app::Counter;
   use quint_connector::{Driver, DriverConfig, DriverError, Picks, QuintReplay, State};

   struct CounterDriver(Counter);

   impl Driver for CounterDriver {
     fn step(&mut self, action: &str, picks: &Picks) -> Result<(), DriverError> {
       // Quint integers have no size limit, so the conversion can fail.
       let amount = i64::try_from(picks.get("amount")?.as_int()?)?;
       match action {
         "Increment" => self.0.add(amount),
         "Decrement" => self.0.add(-amount),
         other => return Err(format!("no handler for the action {other}").into()),
       }
       Ok(())
     }

     fn project(&self) -> Result<State, DriverError> {
       Ok(State::from([("count", self.0.count())]))
     }
   }

   #[test]
   fn the_counter_follows_the_specification() {
     let config = DriverConfig::new(["count"], ["Increment", "Decrement"]);
     // This closure runs at the start of every trace, with the picks of `init`.
     let replay = QuintReplay::new(config, |_picks| Ok(CounterDriver(Counter::new())));
     replay.replay_files(["tests/traces"]).unwrap();
   }
   ```

4. Run `cargo test`. A difference fails the test with the position, the field,
   and both values:

   ```
   trace 0 step 3 action Increment: field count diverged: expected 0, actual 1
   ```

The [guide to the library](adapters/rust/README.md) describes the values, new
traces, and the limits.

## Usage

This section is about the program, which the other languages need. In Rust, the
[library](adapters/rust/README.md) replaces it.

`quint-connector` replays traces against a driver, a program that you
write in the language of the implementation. In Java, a
[library](adapters/java/README.md) does the communication, and you start the
replay from a JUnit test. TypeScript and JavaScript have a
[library](adapters/typescript/README.md) too, for use with Vitest. The driver answers the
requests in [`spec/sidecar-protocol.md`](spec/sidecar-protocol.md) on its
stdin and stdout.

```
quint-connector run --spec <path> --main <module> --driver-cmd <command>
quint-connector replay-file --trace <file or directory> --driver-cmd <command>
```

`run` generates new traces, and `replay-file` replays committed ones.
`replay-file` never starts Quint and needs no network. Repeat `--trace` to
replay several files or directories in one run.

| Option | Meaning |
| ------ | ------- |
| `--driver-cmd <command>` | The driver program and its arguments. Quote an argument with spaces. No shell is started. |
| `--seed <0x...>` | `run`: the seed for Quint. `replay-file`: the seed to show in the report. |
| `--max-samples`, `--max-steps`, `--n-traces` | `run` only: how many traces to generate, and how long. |
| `--init-timeout-ms <n>` | Limit for the handshake and for each `init`. The default is 30000. |
| `--step-timeout-ms <n>` | Limit for each step and for the shutdown. The default is 10000. |
| `--restart-per-trace` | Start a new driver process for each trace. |
| `--json` | Write the report to stdout as one JSON object. |

The exit code is 0 only if every trace passes. A divergence names the trace,
the step, the action, the field, both values, and the seed if it is known.
Another failure has a reason and the part of the position that applies.
The driver process and its children are stopped after every failure.

## Running the counter example

Build and test (requires a Rust toolchain):

```
cargo test
cargo build --bins --examples
```

Replay the committed conformance traces (no Quint needed):

```
target/debug/quint-connector replay-file --trace spec/conformance \
  --driver-cmd target/debug/examples/counter_driver
```

Generate traces from the spec and replay them (needs Quint 0.35.0):

```
target/debug/quint-connector run --spec spec/counter.qnt --main counter \
  --seed 0x51ab --max-samples 10 --max-steps 10 --n-traces 10 \
  --driver-cmd target/debug/examples/counter_driver
```

The same seed reproduces the same traces: re-running the command
above produces traces whose `states` and `vars` are identical. Only
`#meta.description` and `#meta.timestamp` differ, because Quint embeds
the creation time there. The traces are not those of the conformance
set, although its seed is the same. The backend `rust` of Quint wrote
that set, and `run` uses the backend `typescript`, which makes other
choices.

Negative control (the deliberately broken counter must fail, naming
the divergent step):

```
target/debug/quint-connector replay-file \
  --trace spec/conformance/counter_0.itf.json \
  --driver-cmd "target/debug/examples/counter_driver --broken"
```

Expected failure: `trace 0 step 3 action Increment: field count
diverged: expected 0, actual 1`.

## What is NOT in this phase

- Lean proofs (Phase 4 in the design doc). The Functional Core is
  written so it can be proved later; no Lean files are included yet.
- `quint test` / `quint verify` counterexample replay (Phase 4).

## Fail-closed rules

A replay fails, never silently succeeds, when:

- the trace has zero states,
- a step's action is missing, empty, or unknown to the driver,
- a step cannot be decoded,
- the comparison scope is empty (that would make every replay
  vacuously pass),
- a field in the comparison scope is missing from the specification
  state, the implementation state, or both,
- the driver reports an error, does not start, crashes, exits early, or
  runs into a timeout,
- a reply is not exactly what the protocol allows.

## License

Apache-2.0 OR MIT. See `LICENSE-APACHE` and `LICENSE-MIT`.
