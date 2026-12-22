// Replay-protocol specification.
//
// This Quint specification is the behaviour master for the replay loop
// itself (see spec/replay-protocol.md). It models, in the abstract, what
// the Rust Functional Core must do when it replays one ITF trace:
//
//   - it starts with no step checked and no divergence recorded;
//   - it checks steps one at a time, in order, never skipping one;
//   - a step either matches (the implementation state equals the
//     specification state), diverges, or cannot be compared because a
//     field of the comparison scope is missing;
//   - a field missing from either side, or from both, never matches;
//   - the FIRST divergence is recorded and never overwritten;
//   - once a divergence is recorded, the replay is a failure, even if
//     later steps would have matched;
//   - a missing field ends the replay as a failure in the same way.
//
// Not modelled: decoding, and the calls to the driver. This includes how
// the nondet picks reach the driver, on initialisation and on each step
// (see spec/replay-protocol.md, section 3).
//
// Written from the requirements in spec/replay-protocol.md only, not by
// looking at the Rust implementation (spec contamination prevention).
//
// Documented bounds: this model fixes a small, finite number of steps
// (stepsTotal = 3) so the loop can be explored exhaustively. The real
// replay loop is unbounded in the number of steps; the properties below
// do not depend on the value 3.

module replay {
  // One field of the comparison scope, as one side reports it.
  type Field = Missing | Present(int)

  type Comparison = Equal | Different | MissingField

  // Two missing fields are not equal: there is nothing to compare.
  pure def compareField(expected: Field, actual: Field): Comparison =
    match expected {
      | Missing => MissingField
      | Present(e) => match actual {
          | Missing => MissingField
          | Present(a) => if (e == a) Equal else Different
        }
    }

  // Index of the next step to check (0-based).
  var stepIndex: int
  // Total number of steps in the trace (fixed for this model).
  var stepsTotal: int
  // True once a divergence has been recorded.
  var divergent: bool
  // Index of the first divergent step, or -1 when there is none.
  var firstDivergence: int
  // True once a scope field was missing from a compared step.
  var missingField: bool

  action init = all {
    stepIndex' = 0,
    stepsTotal' = 3,
    divergent' = false,
    firstDivergence' = -1,
    missingField' = false,
  }

  // Any recorded failure ends the replay.
  val failed = divergent or missingField

  // One step matches: advance, record nothing.
  action compareEqual = all {
    stepIndex < stepsTotal,
    not(failed),
    stepIndex' = stepIndex + 1,
    stepsTotal' = stepsTotal,
    divergent' = false,
    firstDivergence' = firstDivergence,
    missingField' = false,
  }

  // One step diverges: advance, record this step as the first divergence.
  // This action is only enabled before any divergence, so the first
  // divergence can never be overwritten.
  action compareDivergent = all {
    stepIndex < stepsTotal,
    not(failed),
    stepIndex' = stepIndex + 1,
    stepsTotal' = stepsTotal,
    divergent' = true,
    firstDivergence' = stepIndex,
    missingField' = false,
  }

  // One step cannot be compared: advance and fail. This is not a
  // divergence, because there are no two values to report.
  action compareMissing = all {
    stepIndex < stepsTotal,
    not(failed),
    stepIndex' = stepIndex + 1,
    stepsTotal' = stepsTotal,
    divergent' = false,
    firstDivergence' = firstDivergence,
    missingField' = true,
  }

  // Compare one step, given the scope field on each side.
  action compare(expected: Field, actual: Field): bool =
    match compareField(expected, actual) {
      | Equal => compareEqual
      | Different => compareDivergent
      | MissingField => compareMissing
    }

  pure val sampleFields = Set(Missing, Present(0), Present(1))

  action step = {
    nondet expected = sampleFields.oneOf()
    nondet actual = sampleFields.oneOf()
    compare(expected, actual)
  }

  // Invariant: no divergence is recorded before the first divergent step,
  // and a recorded divergence always points at a step already checked.
  val inv = {
    (not(divergent) and firstDivergence == -1) or
    (divergent and firstDivergence >= 0 and firstDivergence < stepIndex)
  }

  // A replay fails for one reason: the first failure stops it.
  val oneFailure = not(divergent and missingField)

  // The first divergence, once recorded, is never lost.
  val firstDivergenceIsPreserved = {
    divergent implies firstDivergence >= 0
  }

  // A replay with no failure and all steps checked is a success.
  // After a failure the replay stops: no further step is enabled,
  // so a run cannot continue past a failed step. That is the
  // fail-closed behaviour, not a defect in the model.
  run noDivergenceTest = {
    init
      .then(compare(Present(0), Present(0)))
      .then(compare(Present(1), Present(1)))
      .then(compare(Present(0), Present(0)))
      .expect(stepIndex == 3 and not(failed) and firstDivergence == -1)
  }

  // A divergent step records itself as the first divergence, and the
  // replay can go no further.
  run divergenceTest = {
    init
      .then(compare(Present(0), Present(1)))
      .expect(divergent and firstDivergence == 0)
  }

  // A field missing from one side fails the replay.
  run missingFromSpecificationTest = {
    init
      .then(compare(Missing, Present(0)))
      .expect(missingField)
  }

  run missingFromImplementationTest = {
    init
      .then(compare(Present(0), Missing))
      .expect(missingField)
  }

  // A field missing from both sides, for example a misspelled name, does
  // not match, and the replay can go no further.
  run missingFromBothTest = {
    init
      .then(compare(Missing, Missing))
      .expect(missingField)
      .then(compare(Present(0), Present(0)))
      .fail()
  }
}
