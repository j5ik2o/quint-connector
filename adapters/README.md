# adapters

Thin per-language adapters for quint-connector.

| Language | Directory |
| -------- | --------- |
| Rust | [`rust/`](rust/README.md), for `cargo test` |
| Java | [`java/`](java/README.md), with a JUnit 5 helper |
| Dart and Flutter | [`flutter/`](flutter/README.md), with a helper for `dart test` and `flutter test` |
| C# | [`csharp/`](csharp/README.md), with an xUnit helper |
| TypeScript, JavaScript | [`typescript/`](typescript/README.md), with a helper for Vitest |
| C | [`c/`](c/README.md), with a CTest helper |
| Go | [`go/`](go/README.md), with a helper for `go test` |

In Rust, [the library](rust/README.md) calls the core in the process of the
test, so you need neither the program nor the protocol below.

For the other languages, install the `quint-connector` program, write a driver, and
replay your traces from a test. The quick start for
[Java](java/README.md#quick-start), [C#](csharp/README.md#quick-start),
[Dart](flutter/README.md#quick-start), [Go](go/README.md#quick-start), or
[TypeScript and JavaScript](typescript/README.md#quick-start) shows each step, and the
[inventory sample](../examples/inventory/README.md) has projects to copy.

For them, the Rust core starts the driver as a child process, and the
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
