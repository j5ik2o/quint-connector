# Sidecar protocol

This document defines how the core replays traces against a driver that
runs in another process. It is enough to write an adapter in any language
without reading the Rust code. The document covers the messages, and
`spec/replay-protocol.md` covers the replay itself.

`spec/sidecar.qnt` is the behaviour master for the exchange. Where this
document and that specification disagree, the specification wins and this
document must be corrected.

## 1. Who does what

| Task | Owner |
| ---- | ----- |
| Start and stop the driver process | Core (its shell, never `core/src/domain`) |
| Generate or read traces, invoke Quint, resolve the seed | Core |
| Decode ITF, check action names, compare states, find the first failure | Core |
| Timeouts | Core (its shell) |
| Replay result: report and exit code | Core |
| Read requests, write replies, encode values | Adapter library |
| Execute an action, project the state, fake clock, fault injection | Driver code, written by hand |
| Test verdict | Test harness: the test passes only if the core exits with code 0 |

The *core* is the `quint-connector` program. The *driver* is the child
process: the adapter library plus the driver code. A driver never reads an
ITF file, never invokes Quint, and never compares states. The core never
sends it the specification state.

## 2. Transport

- The core starts the driver and writes requests to its stdin. The driver
  writes replies to its stdout.
- A message is one JSON object on one line, in UTF-8 without a byte order
  mark, ended by `\n`. A `\r` before the `\n` is accepted. An empty line
  is malformed, and so is a last line without `\n`. The core also rejects a
  reply of more than 64 MiB as malformed.
- The core sends one request and waits for its reply before it sends the
  next one. The driver writes exactly one reply for each request, after it
  has read that request, and writes nothing else.
- The driver must flush stdout after each reply. Otherwise both sides wait
  until the timeout.
- Stdout is for replies only. Logs go to stderr, which the core passes
  through to its own stderr. A log line on stdout is a malformed reply, so
  an adapter library should redirect the standard output of the
  implementation under test to stderr.

Message keys are exact. A message with a missing key, an unknown key, a
repeated key, or a value of the wrong type is malformed. So is a message with
more nested arrays and objects than `spec/itf.md` §3.10 allows.
`protocol_version`, `trace_index`, and `step_index` are JSON integers, without
a fraction or an exponent. They are not Quint values.

## 3. Requests and replies

Any request can get an error reply. `error` says what went wrong, and the
core reports it:

```json
{"ok": false, "error": "amount must be positive"}
```

The driver sends this reply when an operation fails, including when the
driver code throws an exception, and when it does not understand a
request. The run then fails.

It also sends an error reply to a request out of order: a second `hello`,
`init` before a successful `hello`, `step` before a successful `init`, or a
`trace_index` or `step_index` that does not follow the previous one. After an
error reply, the trace has ended, and only `init` or `shutdown` can succeed.

### 3.1 `hello`

`hello` is the first request, once for each process.

```json
{"op": "hello", "protocol_version": 1}
{"ok": true, "protocol_version": 1, "compare_fields": ["count"], "known_actions": ["Increment", "Decrement"]}
```

- `protocol_version`: this document defines version 1. The core names the
  one version it speaks, and the driver answers with the one it speaks. If
  they differ, the run fails. There is no fallback to another version. The
  core checks this key before the other keys, so a later version can change
  them. For the same reason, a driver ignores the other keys of a `hello` that
  names another version, and answers with its own version.
- `compare_fields`: the comparison scope (`spec/replay-protocol.md` §5).
  It must not be empty.
- `known_actions`: the actions that `step` accepts. It must not be empty.
  `init` is implied. Listing it is accepted and has no effect on state 0.
- A name that occurs twice in one of the two lists makes the reply malformed.
  It is probably a typing error for a name that is then missing.

### 3.2 `init`

The core sends `init` at the start of every trace, for state 0.

```json
{"op": "init", "trace_index": 0, "picks": {"amount": {"tag": "None", "value": {"#tup": []}}}}
{"ok": true, "state": {"count": {"#bigint": "0"}}}
```

The driver discards everything from the previous trace, creates a fresh
implementation, and replies with its state. The first `trace_index` that a
process sees is not always 0 (see §6).

### 3.3 `step`

The core sends `step` for each later state, in order.

```json
{"op": "step", "trace_index": 0, "step_index": 1, "action": "Decrement", "picks": {"amount": {"tag": "Some", "value": {"#bigint": "2"}}}}
{"ok": true, "state": {"count": {"#bigint": "-2"}}}
```

The driver executes the action and replies with the state after it. The
core has already checked that `action` is in `known_actions`. A driver that
still gets an action that it does not know replies with an error.

### 3.4 `shutdown`

The core sends `shutdown` after the last trace. It also sends it after a
failed replay if the last reply was well-formed, so that the driver can
release its resources.

```json
{"op": "shutdown"}
{"ok": true}
```

A driver accepts `shutdown` at any time, also after a `hello` that failed. If
it cannot release its resources, it sends an error reply and exits with a
non-zero code.

The driver releases its resources, replies, and exits with code 0. The
core then reads stdout to its end. Any further output fails the run, and so
does another exit code. The core reports a pass only after this check.

If stdin ends without `shutdown`, the core has stopped. The driver must
exit with a non-zero code. It does not answer a last line without `\n`.

## 4. Values

- `picks` and `state` map names to values. Each value uses the encoding in
  `spec/itf.md` §3, in both directions. Integers are always
  `{"#bigint": "<decimal>"}`, however small. `null` and JSON numbers are
  not values.
- A name in `picks` or `state` can be `tag`. It cannot start with `#`.
- A record with exactly the fields `tag` (a string) and `value` has the same
  JSON as a variant (`spec/itf.md` §3.7). A driver whose state holds such a
  record replies with an error.
- To encode an integer, write an optional `-` and decimal digits, with no
  leading zeros, and write zero as `0`. Write each element of a set and each key of a map once.
- `picks` holds the nondet picks of the state, as they are in the trace. A
  binding that the action did not use is `None`, and every other one is
  `Some`. Any other value is an error. The driver must reply
  with an error if a pick that it needs is absent or `None`.
- `picks` is always present, and it is `{}` when the specification has no
  `nondet` bindings. If a trace state has no `mbt::nondetPicks`, the core
  fails with `UnreadableStep` and sends nothing (see `spec/itf.md` §2).
  Otherwise a driver that ignores its picks would hide a damaged trace.
- `state` must hold every field in `compare_fields`. Other fields are not
  compared, but their values must still decode.

## 5. Failures

Every failure ends the run, and the first one is reported. Nothing is
retried. The core maps each failure to a `kind` of the failure report:

| What happens | `kind` | Position |
| ------------ | ------ | -------- |
| The driver does not start | `DriverError` | none |
| `hello`: another `protocol_version`, or an empty `compare_fields` or `known_actions` | `InvalidConfig` | none |
| `hello` or `shutdown`: any failure in the list below | `DriverError` | none |
| `init` or `step`: any failure in the list below | `DriverError` | that state |
| A field in `compare_fields` is missing | `MissingField` | that state |
| A field differs from the specification | `Divergence` | that state |
| The trace names an action that is not in `known_actions` | `UnknownAction` | that state |
| A state of the trace cannot be read | `UnreadableStep` | that state |
| The trace has no states | `EmptyTrace` | trace only |

These failures can happen in any operation:

- an `{"ok": false}` reply;
- a malformed reply, including a `state` value that does not decode;
- the reply of another operation, or an extra line;
- the end of stdout before the reply, for example after a crash. This is a
  failure with any exit code, including 0;
- output after the `shutdown` reply, or a non-zero exit code;
- a timeout.

An extra line is read as the reply to the next request. It can equal the
expected state, but then one line too many remains at `shutdown`, and the
run fails there. The core cannot detect a driver that writes a reply before
it reads the request and then leaves that request without a reply. An
adapter library prevents this by writing to stdout only in its request loop.

After a malformed reply, the end of stdout, or a timeout, the core sends
nothing more and kills the driver process and, where the platform allows it,
its child processes. It does the same for a driver that speaks another
`protocol_version`, for a failed `shutdown`, and when SIGHUP, SIGINT, or
SIGTERM, or Ctrl-C, Ctrl-Break, or the end of the console on Windows, stops the
core. If a driver exits as required after a failed replay, the core
still kills the child processes that it left. No driver is therefore left running when the core exits. A
failure during the cleanup after a failed replay goes to stderr and does not
replace the reported failure.

### 5.1 Timeouts

| Option | Covers | Default |
| ------ | ------ | ------- |
| `--init-timeout-ms` | `hello`, and each `init` | 30000 |
| `--step-timeout-ms` | each `step`, and `shutdown` | 10000 |

The time runs from the start of the request to the end of the reply. For
`shutdown`, it runs until the process has exited and stdout has ended. A
child process of the driver that keeps stdout open therefore causes a
timeout. Both values must be positive integers.

### 5.2 Failure report

The report has the fields in `spec/replay-protocol.md` §4 and the seed. The
core writes a readable form of a failure to stderr. With `--json` it also
writes one JSON object to stdout. Values in it use the encoding in
`spec/itf.md` §3. The names are the same as in the `expected.json` files of
`spec/conformance/`.

- `outcome`: `"pass"` or `"fail"`.
- `seed`: present when it is known. `run` always knows it. `replay-file`
  knows it only if the caller passes `--seed`.
- `traces`: for a pass, one record for each trace, in order.
  `steps_checked` does not count state 0.
- `failure`: the fields in §4 under the same names, for a failure. A field
  that does not apply is absent, never `null`.

The exit code is 0 for a pass and non-zero for anything else. If the core
stops before it can replay, for example because Quint is missing, there is
no trace to replay, or an option is wrong, it writes only a message to
stderr. A file that is not an ITF document, or whose `status` is not `"ok"`,
is not a trace to replay. The core reads every trace before it starts the driver, so
an `UnreadableStep` in any trace is reported first.

## 6. Several traces

One process replays all traces in order, and `init` separates them. The run
stops at the first trace that fails. With `--restart-per-trace`, the core
starts a new process for each trace instead, with a full exchange from
`hello` to `shutdown`. Use it when the implementation cannot be reset within
a process. `trace_index` keeps counting across processes.

`trace_index` is the position in the run. `replay-file` takes the `--trace`
options in order. A directory stands for the files directly in it whose
names end in `.itf.json`, and it must have at least one. They are in the
order of their names, with numbers compared as numbers, so `t_2.itf.json`
comes before `t_10.itf.json`.

## 7. Command line

```text
quint-connector run --spec <path> --main <module> [--seed <0x...>]
    [--max-samples <n>] [--max-steps <n>] [--n-traces <n>] --driver-cmd <command> [options]
quint-connector replay-file --trace <file or directory> [--trace ...]
    [--seed <0x...>] --driver-cmd <command> [options]
options: --init-timeout-ms <n>  --step-timeout-ms <n>  --restart-per-trace  --json
quint-connector --version
```

The core splits `<command>` into a program and its arguments with these
rules, which are the same on every platform:

1. Spaces and tabs separate arguments.
2. Text between two `"` or between two `'` is literal, and the quotes are
   removed. Quoted and unquoted parts that touch form one argument. `""`
   is an empty argument.
3. No other character is special. A backslash is a normal character, so
   Windows paths work unchanged.
4. An empty command or a quote without its partner is a usage error.

For example, `"C:\Program Files\Java\bin\java.exe" -cp build\classes Main`
has four arguments after splitting, counting the program.

The core runs the program directly. It does not start a shell, so variables,
wildcards, pipes, and redirections do not work. A program name without a path
separator is looked up on `PATH`. On Windows, name a batch file with its
extension, for example `gradlew.bat`. Windows runs batch files with
`cmd.exe`, so the core must escape their arguments for `cmd.exe`, and it must
not start the driver if it cannot. The driver inherits the working
directory and the environment of the core.

### 7.1 Version

`quint-connector --version` writes one line to stdout and exits with code 0:

```text
quint-connector <version> (Quint <version>)
```

The first version is that of the program, and the second one is the pinned
Quint version. The core, the program, and all adapters are released together
with one version. A test helper that starts the program should ask for the
version first, and accept only its own version. Any other output, also a usage
error, comes from a program that the helper does not know.

## 8. Examples

In each exchange, requests and replies alternate, starting with a request.
The traces are the first states of `spec/conformance/counter_0.itf.json`.

### 8.1 Pass

The trace has two states.

```json
{"op": "hello", "protocol_version": 1}
{"ok": true, "protocol_version": 1, "compare_fields": ["count"], "known_actions": ["Increment", "Decrement"]}
{"op": "init", "trace_index": 0, "picks": {"amount": {"tag": "None", "value": {"#tup": []}}}}
{"ok": true, "state": {"count": {"#bigint": "0"}}}
{"op": "step", "trace_index": 0, "step_index": 1, "action": "Decrement", "picks": {"amount": {"tag": "Some", "value": {"#bigint": "2"}}}}
{"ok": true, "state": {"count": {"#bigint": "-2"}}}
{"op": "shutdown"}
{"ok": true}
```

The driver exits with code 0. The core exits with code 0 and reports:

```json
{"outcome": "pass", "seed": "0x51ab", "traces": [{"trace_index": 0, "steps_checked": 1}]}
```

### 8.2 Divergence

The `Increment` of this driver adds one too many. The handshake and the
first two steps are left out.

```json
{"op": "step", "trace_index": 0, "step_index": 3, "action": "Increment", "picks": {"amount": {"tag": "Some", "value": {"#bigint": "3"}}}}
{"ok": true, "state": {"count": {"#bigint": "1"}}}
{"op": "shutdown"}
{"ok": true}
```

The core exits with a non-zero code and reports:

```json
{"outcome": "fail", "seed": "0x51ab", "failure": {"kind": "Divergence", "trace_index": 0, "step_index": 3, "action": "Increment", "field": "count", "expected": {"#bigint": "0"}, "actual": {"#bigint": "1"}}}
```

If the driver had replied `{"ok": true, "state": {}}`, the report would be:

```json
{"outcome": "fail", "seed": "0x51ab", "failure": {"kind": "MissingField", "trace_index": 0, "step_index": 3, "action": "Increment", "field": "count", "missing_from": "Implementation"}}
```

### 8.3 Driver error

This driver uses another counter, which must not be negative.

```json
{"op": "step", "trace_index": 0, "step_index": 1, "action": "Decrement", "picks": {"amount": {"tag": "Some", "value": {"#bigint": "2"}}}}
{"ok": false, "error": "the counter must not be negative"}
{"op": "shutdown"}
{"ok": true}
```

```json
{"outcome": "fail", "seed": "0x51ab", "failure": {"kind": "DriverError", "trace_index": 0, "step_index": 1, "action": "Decrement", "reason": "the counter must not be negative"}}
```

## 9. Decisions

| Decision | Reason |
| -------- | ------ |
| The core starts the driver, not the reverse | One program owns the replay, the timeouts, and the verdict in every language. The command line works without a test framework. |
| JSON lines over stdin and stdout | Every language can do this with its standard library, plus a JSON parser. No port or address is needed. |
| One reply carries both the outcome and the state | The core compares after every action, so a separate request for the state would only add a way to be out of order. |
| The driver never sees the specification state | A driver cannot echo the expected answer by mistake. |
| One version, no negotiation | Only version 1 exists. A mismatch fails and names both versions. |
| Unknown keys are malformed | A misspelled key fails instead of being ignored. New keys need a new version. |
| Protocol failures are `DriverError` with a `reason` | The report already has this kind, and the remedy is the same: repair the driver. |
| `shutdown` has a reply and an exit check | It is the only way to notice an extra line after the last state. |
| `init` and `step` have separate timeouts | Starting a runtime or a system is much slower than one step. |
| `--driver-cmd` has its own quoting rules | Shell rules differ between platforms, and a backslash escape would break Windows paths. |
| One process for all traces by default | Starting a runtime for every trace is slow. |
