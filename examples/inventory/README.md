# Inventory sample

A small warehouse, specified in Quint and implemented in ordinary code.
This guide shows how to get from requirements to a test that finds a real
bug. You do not need to know Quint or model-based testing.

The specification and the traces in this directory are shared. Each
language has its own sample that uses them:

| Language | Sample |
| -------- | ------ |
| Rust | [`examples/rust`](../rust/README.md) |
| Java | [`examples/java`](../java/README.md) |
| Dart and Flutter | [`examples/flutter`](../flutter/README.md) |
| C# | [`examples/csharp`](../csharp/README.md) |
| TypeScript | [`examples/typescript`](../typescript/README.md) |
| C | [`examples/c`](../c/README.md) |
| Go | [`examples/go`](../go/README.md) |

## The idea

You write down how the system behaves in a Quint specification. Quint
runs the specification with random choices and records each run as a
**trace**: a list of steps, with the complete state after every step.

A **driver** then performs the same steps on your implementation. After
each step, quint-connector compares the state of the implementation with
the state in the trace. The first difference fails the test.

You do not write the test cases. You write the rules, and Quint finds the
sequences, such as a cancellation that arrives twice.

## The domain

The warehouse holds two products. A client can make four requests:

| Request | Effect | Rejected when |
| ------- | ------ | ------------- |
| Receive | Adds units to the stock on hand. | Never. |
| Reserve | Sets units aside under an identifier. | The identifier was used before, or not enough units are available. |
| Cancel | Makes the reserved units available again. | The identifier is unknown, or the reservation is already closed. |
| Ship | Removes the reserved units from the stock on hand. | Same as Cancel. |

A closed reservation is one that is cancelled or shipped. A rejected
request changes nothing, and the client learns the reason.

| File | Content |
| ---- | ------- |
| `inventory.qnt` | The requirements, the specification, and its invariants |
| `inventory_test.qnt` | One scenario for each rule |
| `traces/` | Three traces of 20 steps, generated from the specification |
| `generate-traces.sh` | The exact command and seed behind the traces |
| `check.sh` | Checks the specification and that the traces still match it |

## Step 1: Write the specification

Open `inventory.qnt` next to this section.

1. **Write the requirements first**, in plain language, and work from them.
   If you copy the behaviour from the code, you copy its bugs too.
2. **Choose the state.** Here it is the stock on hand, the available
   stock, the reservations, and the outcome of the last request.
3. **Write one action for each request.** An action says what the next
   state is. In Quint, `onHand'` means "`onHand` after this step".
   `receive`, `reserve`, `cancel`, and `ship` take arguments, so scenarios
   can call them directly.
4. **Treat a rejection as a result.** `reject` keeps the state and records
   the reason in `lastOutcome`. If the specification only allowed valid
   requests, no trace would ever send an invalid one, and the error
   handling of your code would stay untested.
5. **Let Quint choose the arguments.** `Receive`, `Reserve`, `Cancel`, and
   `Ship` use `nondet` to pick them. Keep the sets small. With three
   identifiers, a trace often uses the same one twice, and that is where
   the bugs are.
6. **Add invariants**, which must hold in every state:
   - `reservedWithinOnHand`: reserved stock never exceeds stock on hand.
   - `stockBalances`: every unit on hand is either available or reserved.
7. **Add scenarios** in `inventory_test.qnt`. An invariant cannot tell you
   that a valid request was rejected. A scenario can.

Check the specification. This needs `jq` and the Quint version in
[`QUINT_VERSION`](../../QUINT_VERSION):

```
examples/inventory/check.sh
```

Then make sure that the checks can fail. In `cancel`, replace
`!= Open` with `== Shipped` and run `check.sh` again. One scenario
fails. To see the invariant fail too, run it on its own:

```
cd examples/inventory
quint run inventory.qnt --backend typescript --main inventory \
  --seed 0x523d --max-samples 1000 --max-steps 20 \
  --invariants reservedWithinOnHand stockBalances
```

Quint prints a run that breaks the invariant, step by step, and names
`stockBalances`. Undo the change afterwards.

## Step 2: Choose the compared state

The **comparison scope** is the list of state variables that must match
after every step. This sample compares four, in this order:

| Field | Why it is compared |
| ----- | ------------------ |
| `onHand` | Clients can ask for it. |
| `available` | Clients can ask for it. |
| `reservations` | Clients can ask for it. |
| `lastOutcome` | It is the answer to the request. |

- Compare what a user of the code can observe. Leave out caches, locks,
  timestamps, and other internal details, so that you can refactor
  without changing the driver.
- Do not leave out something only because it differs. That is a finding.
- Order matters. The report names the first field that differs, so put
  the field that explains the most first.

## Step 3: Generate the traces

```
examples/inventory/generate-traces.sh
```

The script records the seed, so the same Quint version always produces
the same steps. The traces are committed. The samples therefore run
without Quint, and every language replays the same steps.

Random traces do not reach everything by chance. The seed was chosen so
that the three traces contain every request with every possible outcome,
including a cancellation of a reservation that is already cancelled.
If you change the specification, check this again. The Rust sample has a
test for it.

A step in a trace holds the action, the picked arguments, and the state:

```
"mbt::actionTaken": "Cancel",
"mbt::nondetPicks": { "id": { "tag": "Some", "value": "r1" }, ... },
"available": { "#map": [["keyboard", { "#bigint": "3" }], ... ] },
```

The core reads this format for you. [`spec/itf.md`](../../spec/itf.md)
defines it.

## Step 4: Write the driver

The driver is the only code that knows both sides. The implementation
does not know that a specification exists. A driver has four parts:

| Part | In this sample |
| ---- | -------------- |
| Configuration | The four compared fields, and the actions `Receive`, `Reserve`, `Cancel`, and `Ship` |
| Initialise | Start with a new, empty inventory. One driver can replay many traces, so nothing may remain from the previous one. |
| Step | Read the picks of the action, call the implementation, and remember its answer |
| Project | Show the implementation state with the names and shapes of the specification |

Some rules keep the test honest:

- **A rejection is an answer, not a driver error.** Store it and let the
  comparison judge it. Report a driver error only when the step cannot be
  performed, for example because a pick is missing.
- **Do not decide in the driver.** If the driver checks the stock before
  it calls `reserve`, it tests itself.
- **Do not look at the expected state.** The driver must not use it to
  choose what to do.
- **Do not cut off numbers.** Quint integers have no size limit. If a pick
  does not fit your type, report an error.

A pick that the action does not use is `None`. `Cancel` has an `id`, but
its `product` and `quantity` are `None`.

## Step 5: Read a failure

Each language sample includes a broken `cancel`. It refuses shipped
reservations but forgets the cancelled ones, so a client that retries a
cancellation returns the units twice. The replay of trace 0 reports:

```
trace 0 step 15 action Cancel: field available diverged: expected Map("keyboard" -> 3, "mouse" -> 8), actual Map("keyboard" -> 3, "mouse" -> 9)
```

Read it from left to right:

1. **Where:** step 15 of `traces/inventory_0.itf.json`. Step 0 is the
   initial state. Steps 0 to 14 matched, so the problem is in this step
   or became visible in it.
2. **What:** the action was `Cancel`, and `available` is the first
   compared field that differs.
3. **How:** the specification has 8 mice available. The implementation
   has 9, which is one too many.

Now look at how the trace got there:

```
jq -c '.states[] | [."#meta".index, ."mbt::actionTaken", ."mbt::nondetPicks".id.value, .lastOutcome.tag]' \
  examples/inventory/traces/inventory_0.itf.json
```

```
[14,"Cancel","r1","Accepted"]
[15,"Cancel","r1","ReservationClosed"]
```

Step 14 cancelled `r1`, a reservation of one mouse. Step 15 cancelled it
again. The specification rejects the second request, but the
implementation returned the mouse a second time.

A failure means that the two sides disagree. It does not say which one is
wrong. Go back to the requirement, here R6, and fix the side that breaks
it. The difference can also come from the driver, for example from a
wrong unit or a swapped argument.

## Add a sample for another language

Use the files in this directory without changes. A sample must:

1. replay all three traces with a correct implementation, and
2. fail with the broken `cancel` of step 5, with exactly the message
   shown there.
