# Conformance test set — counter

This directory is the conformance test set for quint-connector. The same
spec, the same ITF traces, and the same expected result must hold in
every language adapter. If a language adapter disagrees with this set,
the adapter is wrong, not the set.

## The spec

`counter.qnt` is a copy of `spec/counter.qnt`. The counter starts at 0.
`Increment` adds 1, 2, or 3. `Decrement` subtracts 1 or 2. The amounts
are chosen non-deterministically by the specification.

## Gherkin (the concrete example behind the spec)

```gherkin
Feature: Counter
  Scenario: Increment and Decrement move the counter by the chosen amount
    Given the counter is 0
    When Increment is applied with amount 3
    Then the counter is 3
    When Decrement is applied with amount 2
    Then the counter is 1
```

## Generation

The traces were generated with Quint 0.35.0 (see `QUINT_VERSION` at
the repository root):

```
quint run --mbt --seed 0x51ab --max-samples 10 --max-steps 10 \
  --n-traces 10 --main counter spec/counter.qnt \
  --out-itf spec/conformance/counter_{seq}.itf.json
```

Regenerating with the same command, seed, and Quint version must
produce traces with identical `states` and `vars`. The only allowed
difference is in `#meta`: Quint embeds the creation time in
`#meta.description` and `#meta.timestamp`, so those two fields
differ on every run. If `states` or `vars` differ, the Quint version
or the command has drifted: stop and investigate, do not update the
expected results to match.

## Expected results

`expected.json` is the expected result for this set. In particular,
`counter_0.itf.json` has 11 states (the initial state plus 10 steps),
ends with `count = 5`, and replays to a pass with the correct counter
driver. Every trace in the set replays to a pass with the correct
driver, and to a failure with a deliberately broken driver, with the
first divergence at the step where the broken implementation first
disagrees.

## How to use this set (any language)

1. Read `counter_0.itf.json` with the decoding rules in
   `spec/itf.md`.
2. Replay it with your language's driver for the counter.
3. Compare the result with `expected.json`.
4. Repeat for the other nine traces.
