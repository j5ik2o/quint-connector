# adapters

Thin per-language adapters for quint-connector.

| Language | Directory |
| -------- | --------- |
| Java | [`java/`](java/README.md), with a JUnit 5 helper |
| C# | [`csharp/`](csharp/README.md) |

<<<<<<< HEAD
To start, copy a sample: [`examples/csharp/`](../examples/csharp/README.md)
for C#. The [inventory guide](../examples/inventory/README.md) explains it.

Phase 2 adds Java and C# adapters. Phase 3 adds C, Flutter, and
TypeScript. The Rust core starts the driver as a child process, and the
||||||| d1fa2aa
Phase 2 adds Java and C# adapters. Phase 3 adds C, Flutter, and
TypeScript. The Rust core starts the driver as a child process, and the
=======
To start, install the `quint-connector` program, write a driver, and
replay your traces from a test. The quick start in the
[Java README](java/README.md#quick-start) shows each step, and the
[inventory sample](../examples/inventory/README.md) has projects to copy.

Phase 3 adds C, Flutter, and TypeScript. The Rust core starts the driver as a child process, and the
>>>>>>> origin/main
adapter answers its requests as defined in
[`spec/sidecar-protocol.md`](../spec/sidecar-protocol.md). That document
is enough to write an adapter.

The driver code does only two things: `apply` (translate a Quint action
and its nondet picks into implementation calls) and `project` (extract
the implementation state into a comparable shape). No adapter reads ITF
files, invokes Quint, or compares states.

`cli/examples/` has the reference drivers in Rust. `counter_driver.rs` and
`values_driver.rs` run the two conformance suites, each with a `--broken`
variant, and `serve/mod.rs` is the request loop that they share.

Every adapter must pass the conformance set. See
`spec/conformance/README.md` for how to run it.
