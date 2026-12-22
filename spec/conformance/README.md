# Conformance test set

This directory is the conformance test set for quint-connector. The same
specifications, the same ITF traces, and the same expected results hold
for every language adapter. If an adapter disagrees with this set, the
adapter is wrong, not the set.

The set has two suites. Each suite is one directory with one
`expected.json`:

| Suite | Directory | Traces | What it checks |
| ----- | --------- | ------ | -------------- |
| `counter` | `spec/conformance/` | 10 | Dispatch of actions, and the first divergence at different steps. |
| `values` | `spec/conformance/values/` | 3 | Every value type of `spec/itf.md` §3 as a pick and in the state, integers outside the 64-bit range, and a nondet pick in `init`. |

## How an adapter runs the set

An adapter does not read the ITF files, start Quint, or compare states.
The `quint-connector` replay core does that work (see
`spec/replay-protocol.md`).

Write four small implementations with drivers in the language of the
adapter: a correct one and a broken one for each suite. The sections
below define them. Then do these steps for each suite:

1. Read `expected.json`. Declare its `compare_fields` as the comparison
   scope of the driver, and its `known_actions` as the action table.
2. Replay each file in `traces` with the correct driver. Each replay must
   pass and check `steps_checked` steps.
3. Replay each file in `traces` with the broken driver. Each replay must
   fail with the values that `broken` records.

If you start a separate run for each file, every run reports
`trace_index` 0. In that case, expect 0 in place of the recorded
`trace_index`, and compare all the other fields as recorded.

Take the file names from `traces`. Do not search the directory
recursively, because the suites need different drivers.

## The format of `expected.json`

| Field | Meaning |
| ----- | ------- |
| `suite` | Name of the suite. |
| `quint_version`, `spec`, `main`, `seed`, `command` | How the traces were generated. Run the command from the repository root. |
| `compare_fields` | Comparison scope, in order. |
| `known_actions` | Actions the driver accepts in a step. `init` is not a step, so it is not in the list. |
| `broken_definition` | What the broken implementation does wrong. |
| `traces` | One record for each trace, in replay order. |

Each trace record has these fields:

| Field | Meaning |
| ----- | ------- |
| `file` | Trace file, relative to the directory of `expected.json`. |
| `correct` | Result with the correct implementation: `outcome` is `pass`. `steps_checked` does not count state 0. |
| `broken` | Result with the broken implementation: `outcome` is `fail`. The other fields are those of the failure report in `spec/replay-protocol.md` §4. |

- `expected` and `actual` are Quint values in the encoding of
  `spec/itf.md` §3. Decode them before you compare them, because the order
  in a set or a map is not significant.
- `trace_index`, `step_index`, and `steps_checked` are positions and
  counts, not Quint values. They are JSON numbers.
- `trace_index` is the position of the trace in `traces`, starting at 0.
  It applies when one run replays the whole suite in order.

## Suite `counter`

`counter.qnt` is a copy of `spec/counter.qnt`. The state is one integer,
`count`.

| Action | Pick | Effect |
| ------ | ---- | ------ |
| `init` | none | Set `count` to 0. |
| `Increment` | `amount`: 1, 2, or 3 | Add `amount` to `count`. |
| `Decrement` | `amount`: 1 or 2 | Subtract `amount` from `count`. |

```gherkin
Feature: Counter
  Scenario: Increment and Decrement move the counter by the chosen amount
    Given the counter is 0
    When Increment is applied with amount 3
    Then the counter is 3
    When Decrement is applied with amount 2
    Then the counter is 1
```

**Broken implementation.** `Increment` adds one too many: it adds
`amount + 1`. Everything else is correct.

The first divergence is therefore at the first `Increment` of the trace.
`expected` is the `count` that the trace records at that step, and
`actual` is `expected + 1`.

## Suite `values`

`values/values.qnt` has one state variable for each value type.

| Variable | Type | Initial value |
| -------- | ---- | ------------- |
| `number` | integer | the pick `firstNumber` |
| `flag` | boolean | `false` |
| `text` | string | `""` |
| `pair` | tuple of a string and an integer | `("", 0)` |
| `members` | set of integers | empty |
| `labels` | map from integers to strings | empty |
| `profile` | record with `name` (string) and `active` (boolean) | `name` is `""`, `active` is `false` |
| `shape` | sum type: `Empty`, `Circle(radius)`, or `Rect` with a record of `width` and `height` | `Empty` |
| `rows` | list of lists of integers | `[]` |

Each action takes one pick and changes one variable:

| Action | Pick | Effect |
| ------ | ---- | ------ |
| `init` | `firstNumber`: integer | Set every variable to its initial value. |
| `SetNumber` | `newNumber`: integer | Set `number` to the pick. |
| `SetFlag` | `newFlag`: boolean | Set `flag` to the pick. |
| `SetText` | `newText`: string | Set `text` to the pick. |
| `SwapPair` | `newPair`: tuple of an integer and a string | Set `pair` to the two elements in reverse order. |
| `AddMembers` | `newMembers`: set of integers | Add the elements to `members`. An element that is already there stays once. |
| `MergeLabels` | `newLabels`: map from integers to strings | Add the entries to `labels`. A new entry replaces an entry with the same key. |
| `InvertProfile` | `newProfile`: record with `name` and `active` | Set `profile` to the pick with `active` negated. |
| `RotateShape` | `newShape`: sum type | Set `shape` to the pick. Exchange `width` and `height` of a `Rect`. |
| `AppendRows` | `newRows`: list of lists of integers | Add the elements of the pick to the end of `rows`, in order. Keep equal elements. |

The picks of a step contain the names of all ten picks. The one that the
action uses is `Some(value)`, and the others are `None` (see
`spec/itf.md` §2). `Empty` has no payload, so its encoding is
`{"tag": "Empty", "value": {"#tup": []}}`.

No action does arithmetic on an integer. An implementation in a language
without arbitrary-precision integers can keep them as decimal strings.
Every `firstNumber` is outside the signed 64-bit range. An implementation
that converts integers to a fixed width must report an error when a value
does not fit. It must not truncate the value.

**Broken implementation.** `init` ignores its nondet pick: `number`
always starts at 0. Everything else is correct.

The first divergence is therefore at step 0. `expected` is the `number`
of state 0, and `actual` is 0.

## Regenerating the traces

`command` in each `expected.json` is the exact command. Use the Quint
version in `QUINT_VERSION`. Quint 0.35.0 uses the `rust` backend by
default. The `typescript` backend makes different choices for the same
seed, so it does not reproduce these traces.

The same command, seed, and Quint version must produce identical `states`
and `vars`. Only `#meta.description` and `#meta.timestamp` differ,
because Quint writes the creation time there. If `states` or `vars`
differ, the Quint version or the command has drifted. Stop and
investigate. Do not change the expected results to match.

The seed of the `values` suite is the first one, counting up from
`0x51ab`, for which the three traces use every choice of every pick.
