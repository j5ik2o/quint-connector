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
C, and Flutter implementations.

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
    src/shell/           # Imperative Shell: Quint CLI, file reading
    tests/               # domain tests, and the conformance set 1:1
  cli/                   # the `quint-connector` binary (thin; wires a driver)
  adapters/              # Layer 3: thin per-language adapters (Phase 2+)
    java/                # Java library for driver processes
  examples/counter/      # Rust Driver + State example (in-process mode)
    src/lib.rs
  examples/inventory/    # realistic sample: spec, traces, and guide (all languages)
  examples/rust/         # the inventory sample in Rust
```

The Functional Core (`core/src/domain/`) contains no I/O, no
filesystem access, no process spawning, no clock, and no randomness:
ITF decoding to canonical Quint values (integers are
arbitrary-precision, never `i64` and never JSON numbers), one-step
replay decisions, state comparison within a spec-declared scope,
first-divergence diagnosis, and seed handling as pure functions.
The Imperative Shell (`core/src/shell/`) is thin: it invokes the
Quint CLI, reads `.itf.json` files, and (in Phase 2) talks to
language adapters as defined in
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

Requires a Rust toolchain and Quint 0.35.0 (see above). `run`
needs `quint` on PATH; `replay-file` does not.

Install the `quint-connector` binary from GitHub:

```
cargo install --git https://github.com/j5ik2o/quint-connector quint-connector-cli
```

This installs the `quint-connector` executable into `~/.cargo/bin`;
make sure that directory is on your PATH. Update it with the same
command plus `--force`.

From a local checkout, the same binary installs with:

```
cargo install --path cli
```

## Learn by example

Start with the [inventory sample](examples/inventory/README.md). It is a
guide to writing a specification, choosing the compared state, writing
a driver, and reading a failure, with a
[Rust implementation](examples/rust/README.md) to copy.

## Running the counter example

Build and test (requires a Rust toolchain):

```
cargo test
```

Replay the committed conformance trace (no Quint needed):

```
cargo run --bin quint-connector -- \
  replay-file --trace spec/conformance/counter_0.itf.json
```

Generate traces from the spec and replay them (needs Quint 0.35.0):

```
cargo run --bin quint-connector -- \
  run --spec spec/counter.qnt --main counter --seed 0x51ab \
  --max-samples 10 --max-steps 10 --n-traces 10
```

The same seed reproduces the same traces: re-running the command
above produces traces whose `states` and `vars` are identical to
the committed conformance set. Only `#meta.description` and
`#meta.timestamp` differ, because Quint embeds the creation time
there.

Negative control (the deliberately broken counter must fail, naming
the divergent step):

```
cargo run --bin quint-connector -- \
  replay-file --trace spec/conformance/counter_0.itf.json --broken
```

Expected failure: `trace 0 step 3 action Increment: field count
diverged: expected 0, actual 1`.

## What is NOT in this phase

- C / Flutter adapters (Phase 2+). See `adapters/README.md` for
  the adapters that exist.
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
- the driver reports an error.

## License

Apache-2.0 OR MIT. See `LICENSE-APACHE` and `LICENSE-MIT`.
