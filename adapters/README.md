# adapters

Thin per-language adapters for quint-connector.

| Language | Directory | Status |
| -------- | --------- | ------ |
| Java 17 or later | [`java/`](java/README.md) | Library |

Phase 2 adds Java and C# adapters. Phase 3 adds C, Flutter, and
TypeScript. The Rust core starts the driver as a child process, and the
adapter answers its requests as defined in
[`spec/sidecar-protocol.md`](../spec/sidecar-protocol.md). That document
is enough to write an adapter.

The driver code does only two things: `apply` (translate a Quint action
and its nondet picks into implementation calls) and `project` (extract
the implementation state into a comparable shape). No adapter reads ITF
files, invokes Quint, or compares states.

Every adapter must pass the conformance set. See
`spec/conformance/README.md` for how to run it.
