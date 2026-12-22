// Replay-protocol specification.
//
// This Quint specification is the behaviour master for the replay loop
// itself (see spec/replay-protocol.md). It models, in the abstract, what
// the Rust Functional Core must do when it replays one ITF trace:
//
//   - it starts with no step checked and no divergence recorded;
//   - it checks steps one at a time, in order, never skipping one;
//   - a step either matches (the implementation state equals the
//     specification state) or diverges;
//   - the FIRST divergence is recorded and never overwritten;
//   - once a divergence is recorded, the replay is a failure, even if
//     later steps would have matched.
//
// Written from the requirements in spec/replay-protocol.md only, not by
// looking at the Rust implementation (spec contamination prevention).
//
// Documented bounds: this model fixes a small, finite number of steps
// (stepsTotal = 3) so the loop can be explored exhaustively. The real
// replay loop is unbounded in the number of steps; the properties below
// do not depend on the value 3.

module replay {
  // Index of the next step to check (0-based).
  var stepIndex: int
  // Total number of steps in the trace (fixed for this model).
  var stepsTotal: int
  // True once a divergence has been recorded.
  var divergent: bool
  // Index of the first divergent step, or -1 when there is none.
  var firstDivergence: int

  action init = all {
    stepIndex' = 0,
    stepsTotal' = 3,
    divergent' = false,
    firstDivergence' = -1,
  }

  // One step matches: advance, record nothing.
  action compareEqual = all {
    stepIndex < stepsTotal,
    not(divergent),
    stepIndex' = stepIndex + 1,
    stepsTotal' = stepsTotal,
    divergent' = false,
    firstDivergence' = firstDivergence,
  }

  // One step diverges: advance, record this step as the first divergence.
  // This action is only enabled before any divergence, so the first
  // divergence can never be overwritten.
  action compareDivergent = all {
    stepIndex < stepsTotal,
    not(divergent),
    stepIndex' = stepIndex + 1,
    stepsTotal' = stepsTotal,
    divergent' = true,
    firstDivergence' = stepIndex,
  }

  action step = {
    any {
      compareEqual,
      compareDivergent,
    }
  }

  // Invariant: no divergence is recorded before the first divergent step,
  // and a recorded divergence always points at a step already checked.
  val inv = {
    (not(divergent) and firstDivergence == -1) or
    (divergent and firstDivergence >= 0 and firstDivergence < stepIndex)
  }

  // The first divergence, once recorded, is never lost.
  val firstDivergenceIsPreserved = {
    divergent implies firstDivergence >= 0
  }

  // A replay with no divergence and all steps checked is a success.
  // After a divergence the replay stops: no further step is enabled,
  // so a run cannot continue past a divergent step. That is the
  // fail-closed behaviour, not a defect in the model.
  run noDivergenceTest = {
    init
      .then(compareEqual)
      .then(compareEqual)
      .then(compareEqual)
      .expect(stepIndex == 3 and not(divergent) and firstDivergence == -1)
  }

  // A divergent step records itself as the first divergence, and the
  // replay can go no further.
  run divergenceTest = {
    init
      .then(compareDivergent)
      .expect(divergent and firstDivergence == 0)
  }
}
