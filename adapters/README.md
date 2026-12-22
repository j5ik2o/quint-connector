# adapters

Thin per-language adapters for quint-connector.

NOT in Phase 0/1. This directory is a placeholder.

Phase 2 adds Java and C# adapters (sidecar mode: the Rust core runs
as a separate process and the adapter speaks the replay protocol in
`spec/replay-protocol.md` over JSON). Phase 3 adds C and Flutter.
Each adapter implements only three things: `apply` (translate a
Quint action + nondet picks into implementation calls), `project`
(extract the implementation state into a comparable shape), and
`expected` (read the specification state). No adapter reads ITF
itself and no adapter invokes Quint.

Every adapter must pass the conformance set. See
`spec/conformance/README.md` for how to run it.
