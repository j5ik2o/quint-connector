# Device and server sample

A water meter in C reports usage to a server in Java. They exchange JSON
messages over a connection that loses, repeats, and delays them. One Quint
specification describes both, and one driver replays its traces against both
programs together.

Read the [inventory sample](../inventory/README.md) first. It explains
specifications, traces, and drivers. This sample adds four things: two
components, a network that fails, a clock, and a message schema.

## Run it

You need Java 17 or later, a C compiler, CMake 3.21 or later, and the
`quint-connector` program. You do not need Quint. From the root of this
repository:

```
cargo install --path cli
cd examples/device-cloud
./gradlew check
```

If the program is not on `PATH`, set the environment variable
`QUINT_CONNECTOR_CLI` to its path. CI runs the sample on Linux, macOS, and
Windows.

| File | Content |
| ---- | ------- |
| `metering.qnt` | The requirements, the specification, and its invariants |
| `metering_test.qnt` | One scenario for each rule |
| `messages.schema.json` | The messages, as a JSON Schema |
| `device/meter.c` | The meter. It does no input or output and never reads a clock. |
| `device/simulator.c` | Runs the meter as a program that reads and writes one JSON object per line |
| `src/main/.../MeterServer.java` | The server |
| `src/test/.../MeteringDriver.java` | The driver: controls both, and plays the network and the clock |
| `src/test/.../MeterProcess.java` | Starts the C program, and exchanges lines with it |
| `src/test/.../MeteringReplayTest.java` | The tests: replay the traces, catch the bug, check that the traces cover every action |
| `src/test/.../MessageSchemaTest.java` | Checks both components against the schema |
| `traces/` | Three traces of 30 steps |

`src/main` and `device` know nothing about Quint or quint-connector.

## The protocol

The meter numbers its reports and has only one on its way at a time. The server
adds the units to a total and answers with an acknowledgement. Without an
answer, the meter stops waiting after 2 seconds and sends the same report again
one second later. After a reconnection, it sends the report at once.

An acknowledgement can get lost after the server added the units. The meter
cannot know that, so it sends the report again. The server must then not add
the units again, or the customer pays twice. The invariant `appliedOnce` states
this rule. `nothingLost` states the opposite one: the meter never forgets a
report that the server has not added.

| Action | Meaning |
| ------ | ------- |
| `Send` | The meter measures usage and sends a new report. |
| `DeliverReport` | The server gets a report for the first time. |
| `DeliverDuplicate` | The server gets a report that it has already added. |
| `Acknowledge` | The meter gets the acknowledgement that it waits for. |
| `DeliverStaleAck` | The meter gets another acknowledgement, and ignores it. |
| `Drop`, `Repeat` | The network loses a message, or makes a copy of it. |
| `Disconnect`, `Reconnect` | The connection ends, with every message on its way, or comes back. |
| `PassTime` | One second passes, and nothing is due. |
| `TimeOut` | One second passes, and the meter stops waiting. |
| `Retransmit` | One second passes, and the meter sends the report again. |

## One driver, two components

```
                    MeteringDriver (Java, one thread)
  quint-connector ─▶  network: a list of JSON lines
                      clock:   a number of seconds
                        │                    │
             lines on stdin and stdout    method calls
                        ▼                    ▼
                 meter_simulator (C)    MeterServer (Java)
```

A trace only makes sense if the same step always gives the same state. These
rules make sure of that:

- **The driver is the network.** The components never talk to each other. The
  driver keeps each message in a list. It delivers, drops, or copies the one
  that the action picks.
- **The driver is the clock.** The server gets an `InstantSource` that returns
  the time of the driver. The meter gets the time as an event. No component
  reads a real clock, and nothing sleeps. A timeout of 2 seconds takes no time.
- **Every event has a complete answer.** The simulator writes the messages that
  the meter sends, and then one line with its state. The driver reads up to this
  line, so it never has to guess whether the meter is done:

  ```
  → {"type":"measure","units":3}
  ← {"type":"report","sequence":1,"units":3}
  ← {"type":"state","connected":true,"sequence":1,"pendingUnits":3,"timer":"ackDue","timerAt":2}
  ```

- **Every trace starts from nothing.** `init` creates a new server and starts a
  new meter process. `close` ends the process.
- **The driver decides nothing.** `DeliverReport` and `DeliverDuplicate` run
  the same code in the driver, and so do `PassTime`, `TimeOut`, and
  `Retransmit`. The specification says what must happen, and the components show
  what did happen.

The replay compares three fields after every step: `meter`, `server`, and
`network`. The time itself is not compared, because it belongs to the driver.
A wrong use of it shows in `timer` and `lastReportAt`.

## The schema and the model

A message schema and a state model answer different questions. You need both:

| | `messages.schema.json` | `metering.qnt` |
| --- | --- | --- |
| Describes | One message | Sequences of messages, and the state of both sides |
| Guarantees | The fields, their types, and their limits | Which message follows, when, and what it changes |
| Finds | `"units": "3"`, a missing `sequence`, 0 units | A report that is added twice, an early timeout, an old acknowledgement that is accepted |
| Cannot see | That a valid report arrives for the second time | How a message looks as bytes |

The server that adds a report twice sends only valid messages. A meter that
writes the units as a string can follow every rule of the model. Each check
alone misses one of these bugs.

The driver connects the two:

1. **It checks, and then it stores.** Every message of both components passes
   through one method, `transmit`. It checks the text against the schema and
   puts it into the network. A message that breaks the schema fails the step.
2. **It delivers the original text.** The other component reads exactly what
   the sender wrote. The driver never builds a message, so it cannot hide a
   mistake.
3. **It translates only to compare.** `project` reads each message as a value of
   the type `Message`. The type has one variant for each message in the schema:

   | JSON | Quint |
   | ---- | ----- |
   | `{"type":"report","sequence":1,"units":3}` | `Report({ sequence: 1, units: 3 })` |
   | `{"type":"ack","sequence":1}` | `Ack({ sequence: 1 })` |

Keep the limits of the data in the schema and the behaviour in the model. The
schema allows 1 to 1000 units. The model uses only 1 to 3, because more values
do not lead to new behaviour. `MessageSchemaTest` checks the limits instead. If
you add a message, add it to the schema, to `Message`, and to the translation. An
unknown message fails the replay.

### With Protobuf

The same approach works with Protobuf messages:

- The `.proto` file takes the place of the JSON Schema. The model does not change.
- The network holds the encoded bytes, and the driver still delivers them
  unchanged. `project` decodes them with the generated classes.
- A line cannot hold binary data. Write the length before each message, or
  encode the message as Base64.
- Protobuf guarantees less. It has no limits such as "at least 1", and a missing
  number reads as 0. Unknown fields do not cause an error. Check these things
  in `transmit`, for example with
  [Protovalidate](https://github.com/bufbuild/protovalidate).

## See it fail

`BrokenMeterServer` does not recognise a repeated report. A test replays the
traces against it and expects this failure:

```
trace 0 step 20 action DeliverDuplicate: field server diverged: expected {connected: true, lastReportAt: 8, lastSequence: 2, totalUnits: 5}, actual {connected: true, lastReportAt: 8, lastSequence: 1, totalUnits: 8}
```

The network copied report 1 in step 14 and delivered one copy in step 15. The
other copy arrives in step 20, after report 2. The broken server adds its 3
units again.

A bug in the C program fails the same way. In `device/meter.c`, remove
`&& sequence == m->sequence` from `meter_acknowledged`, and run the tests again.
The meter now accepts an old acknowledgement and forgets report 2:

```
trace 0 step 21 action DeliverStaleAck: field meter diverged: expected {connected: true, pendingUnits: 2, sequence: 2, timer: AckDue(9)}, actual {connected: true, pendingUnits: 0, sequence: 2, timer: Stopped(())}
```

## Check the specification and generate traces

This needs `jq` and the Quint version in [`QUINT_VERSION`](../../QUINT_VERSION).
CI runs the first command in a separate job:

```
./check.sh            # typecheck, scenarios, invariants, and the committed traces
./generate-traces.sh  # writes traces/ with the seed 0xf
```

If you change the specification, choose a seed whose traces still cover every
action. The test `theTracesCoverEveryAction` tells you.

`check.sh` uses `quint run`, which tries 1000 random runs of 30 steps.
`quint verify` checks every possible run up to a number of steps. It needs Java
and downloads the model checker Apalache, so CI does not run it:

```
quint verify metering.qnt --main metering --max-steps 6 \
  --invariants appliedOnce nothingLost neverStuck
```

It found no violation in about 5 minutes on a laptop. Within six steps, a
duplicate can come from the network or from a reconnection. A duplicate that
follows a timeout needs seven steps, so only `quint run` and the scenarios cover
it.

## Limits

- There is one meter, and the server keeps its state in memory.
- The specification says what happens when messages arrive. It does not promise
  that a report arrives in the end, because the network can lose every message.
- Both components read only the plain spelling of a message, which is the one
  that they write. A JSON Schema cannot tell `1` from `1.0`, so it accepts both.
- A trace has whole seconds only.
