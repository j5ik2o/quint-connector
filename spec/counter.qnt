// Counter specification.
//
// Written from the requirements below only. It was NOT written by
// looking at any Rust (or other) implementation, so that an implementation
// bug cannot be copied into the specification (spec contamination).
//
// Requirements (the behaviour master for the counter example):
//   R1. The counter starts at 0.
//   R2. `Increment` adds 1, 2, or 3 to the counter. The amount is chosen
//       non-deterministically by the specification, not by the
//       implementation.
//   R3. `Decrement` subtracts 1 or 2 from the counter. The amount is
//       chosen non-deterministically by the specification.
//   R4. Every step is either `Increment` or `Decrement`.
//   R5. The counter stays inside [-100, 100] for the traces this
//       specification is used to generate (bounded exploration;
//       see `spec/replay-protocol.md` for the documented bounds).
//
// Action / implementation correspondence table:
//   | Quint action | Rust driver method (examples/counter) |
//   | ------------ | ------------------------------------- |
//   | init         | `CounterDriver::init`                 |
//   | Increment    | `CounterDriver::increment(amount)`    |
//   | Decrement    | `CounterDriver::decrement(amount)`    |
//   | step         | one `Increment` or `Decrement` step   |
//
// Observable state (compared after every step):
//   - `count` (int)
//
// Model-checking bounds (documented limits, not hidden assumptions):
//   - `quint run --mbt`: --max-steps 10, --n-traces 10, seed 0x51ab
//     (see spec/conformance/expected.json).
//   - `quint verify` is NOT claimed for unbounded parameters in this
//     phase; the invariant below is checked by simulation and by
//     replay, not by an unbounded proof.

module counter {
  var count: int

  action init = {
    count' = 0
  }

  action Increment = {
    nondet amount = Set(1, 2, 3).oneOf()
    count' = count + amount
  }

  action Decrement = {
    nondet amount = Set(1, 2).oneOf()
    count' = count - amount
  }

  action step = {
    any {
      Increment,
      Decrement,
    }
  }

  // Invariant: the counter stays inside the documented bounds.
  val inv = {
    count >= -100 and count <= 100
  }

  // A named, deterministic scenario used by `quint test`.
  // Three steps from 0 can reach at most +9 and at least -6.
  run smokeTest = {
    init
      .then(step)
      .then(step)
      .then(step)
      .expect(count >= -6 and count <= 9)
  }
}
