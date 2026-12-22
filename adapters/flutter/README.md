# Dart and Flutter adapter

Check a Dart implementation against a Quint specification, from `dart test` or
`flutter test`. The package `quint_connector` has two libraries:

| Library | Content |
| ------- | ------- |
| `quint_connector.dart` | The driver side: your code answers the requests of the `quint-connector` program |
| `replay.dart` | The test side: starts a replay and reports the result |

The package needs Dart 3.7 or later. Its only dependency is `test_api`, which `test`
and `flutter_test` also use. It does not depend on Flutter. It does not read ITF files, start Quint, or compare states.
The `quint-connector` program does that, as defined in
[`spec/sidecar-protocol.md`](../../spec/sidecar-protocol.md).

## Quick start

The [inventory sample](../../examples/flutter/README.md) is a complete project
to copy. These are the parts:

1. Install the program. This needs a Rust toolchain:

   ```sh
   cargo install --git https://github.com/j5ik2o/quint-connector quint-connector-cli
   ```

2. Add the package to `pubspec.yaml`. It is not on pub.dev yet:

   ```yaml
   dev_dependencies:
     quint_connector:
       git:
         url: https://github.com/j5ik2o/quint-connector
         path: adapters/flutter
   ```

3. Write a [driver](#write-a-driver), for example `test/counter_driver.dart`.
4. Write a test, and put the traces into `test/traces`:

   ```dart
   import 'package:quint_connector/replay.dart';
   import 'package:test/test.dart'; // Flutter: package:flutter_test/flutter_test.dart

   void main() {
     test('the counter follows the specification', () async {
       await replayFiles(['test/traces'], driver: DriverCommand.dart('test/counter_driver.dart'));
     });
   }
   ```

`dart test` or `flutter test` then replays every trace. A failure names the first
step that differs:

```
trace 0 step 3 action Increment: field count diverged: expected 0, actual 1
```

## Write a driver

A driver is a Dart program with one call to `runDriver`:

```dart
import 'package:quint_connector/quint_connector.dart';

Future<void> main() => runDriver(
  compareFields: ['count'],
  knownActions: ['Increment', 'Decrement'],
  init: (picks) => CounterDriver(),
);

class CounterDriver extends Driver {
  final _counter = Counter();

  @override
  void step(String action, Picks picks) {
    final amount = picks['amount'].asInteger();
    switch (action) {
      case 'Increment':
        _counter.add(amount);
      case 'Decrement':
        _counter.add(-amount);
      default:
        throw ArgumentError.value(action, 'action');
    }
  }

  @override
  Map<String, QuintValue> project() => {'count': QuintInteger(_counter.count)};
}

/// The implementation. It belongs in `lib/`.
class Counter {
  BigInt count = BigInt.zero;

  void add(BigInt amount) => count += amount;
}
```

- `init` runs at the start of every trace, with the picks of state 0. Create a new
  driver and a new implementation there. The library rejects a driver that it has
  used before. It cannot detect global state in your implementation, so reset such
  state in `init`.
- `step` executes one action. If the implementation is asynchronous, return a
  `Future` that completes when the effect is complete.
- `project` returns the state of the implementation. It needs a value for each name
  in `compareFields`. It can return a `Future` too.
- Override `close` to release resources at the end of a trace.
- Throw for anything that goes wrong. The core then fails the replay and reports the
  text of the exception. The stack trace goes to standard error. An asynchronous
  error that nobody handles ends the driver, and the replay fails.

`runDriver` ends the process with the exit code that the protocol requires.

### Drivers and Flutter

`quint-connector` starts the driver as a separate program. A Flutter test cannot be
that program, because `flutter test` starts it and uses its standard output. The
driver is therefore always a plain Dart program, also in a Flutter project:

- The driver and the code that it calls must not import `dart:ui` or
  `package:flutter`, not even indirectly. Otherwise the driver does not compile, and
  the replay fails. Keep the logic in files without Flutter imports, and let the
  widgets use them.
- Call `replayFiles` in `test`, not in `testWidgets`. The fake clock of
  `testWidgets` never lets the replay finish.

## Replay from a test

| Function | Traces |
| -------- | ------ |
| `replayFiles(traces, driver: ...)` | Recorded files, or directories of them. Quint is not needed. |
| `replayGenerated(spec, main: ..., driver: ...)` | New ones that Quint generates. The version in [`QUINT_VERSION`](../../QUINT_VERSION) must be on `PATH`, or named by `quint`. |

- **The driver.** `DriverCommand.dart(script, arguments)` runs a Dart file with the SDK
  of the test. `DriverCommand(program, arguments)` runs any program, for example one
  from `dart compile exe`. Do not add quotes.
- **The program.** `quint-connector` comes from `ReplayOptions.cli`, then from the
  environment variable `QUINT_CONNECTOR_CLI`, and then from `PATH`. A setting that names
  no program is an error.
- **Relative paths** start at the root of the package.
- **The result.** The future completes only if the program exits with code 0 and reports
  a pass of at least one trace. Otherwise it fails with one of two exceptions:
  - `ReplayFailedException`: the program found a problem. `failure` holds the parts of
    the report. Expect this type in a test with a deliberately broken implementation.
  - `ReplayNotRunException`: there is no result, for example because the program or a
    trace is missing. The message says why.
- **Time limits.** `ReplayOptions` has `initTimeout` and `stepTimeout`. The test
  framework has its own limit of 30 seconds for each test. For a slow
  implementation, also raise that one with `timeout:`. When a test ends before its
  replay, the program, Quint, and the driver stop.

### Interrupted tests

Call `replayFiles` and `replayGenerated` only from a test, `setUp`, or `setUpAll`,
because they register a tear-down that stops the replay. Elsewhere they fail with a
`StateError`. When the tear-down stops the program, the program stops Quint and the
driver.

On Linux and macOS, a small `/bin/sh` process also watches the test process during the
replay. If the test process ends in any way, the shell stops the program. On Windows, the
program runs in a job object, and Windows ends the processes in it together with the test
process. The package installs no signal handler, so your own code reacts to signals as
before.

| Event | Linux and macOS | Windows |
| ----- | --------------- | ------- |
| The test reaches its time limit | The replay stops | The replay stops |
| Ctrl+C in the terminal | The replay stops | With `flutter test`, the replay stops. `dart test` waits for the current test, at most until its time limit. A second Ctrl+C stops the replay at once. |
| SIGTERM or SIGINT to `flutter test` | The replay stops | |
| SIGTERM or SIGINT to `dart test` | `dart test` waits for the current test, at most until its time limit. A second signal stops the replay at once. | |
| Something kills the test process | The replay stops | The replay stops |
| Something kills only the `flutter` tool | The replay goes on until its test ends, at most until the time limit of the test | Not tested |
| The terminal closes (SIGHUP to all its processes) | The replay stops | |

On Windows, if the test process ends while Quint generates traces, for example after
Ctrl+C, nothing can remove these. A directory with the name `quint-connector-*` then stays
in the temporary directory.

What the driver writes to standard error appears in the output of the test.

## Values

| Quint | Read | Write |
| ----- | ---- | ----- |
| integer | `asInteger()`, a `BigInt` | `QuintInteger(bigInt)` or `QuintInteger.fromInt(1)` |
| boolean | `asBool()` | `QuintBool(true)` |
| string | `asString()` | `QuintString('a')` |
| tuple | `asTuple()` | `QuintTuple([a, b])` |
| list | `asList()` | `QuintList([a, b])` |
| set | `asSet()` | `QuintSet([a, b])` |
| map | `asMap()` | `QuintMap({key: value})` |
| record | `asRecord()['name']` | `QuintRecord({'name': value})` |
| variant of a sum type | `asVariant()` | `QuintVariant('Circle', radius)` or `QuintVariant('Empty')` |

- Each `as` method throws when the value has another type. `asInt()` returns an `int`,
  and it throws when the integer does not fit into 64 bits.
- `picks['amount']` throws when the pick is absent or `None`. If only some branches of an
  action use a pick, read it with `picks.optional('amount')`. It returns null for `None`,
  and it still throws for an absent pick.
- `QuintSet` throws an `ArgumentError` when an element occurs twice, and the replay fails
  with this reason. Pass the elements as your implementation holds them. A conversion with
  `toSet()` before that drops the repeated element, and hides the defect.
- `QuintRecord` throws for a record with exactly the fields `tag`, a string, and `value`.
  Its encoding is the same as that of a variant.

## Standard streams

Standard output belongs to the protocol. Make `runDriver` the first statement of
`main`, because it cannot protect what runs before it. From then on:

| Output from | Linux and macOS | Windows |
| ----------- | --------------- | ------- |
| `print` and `stdout` | goes to standard error | goes to standard error |
| other isolates, native code, and child processes with `inheritStdio` | goes to standard error | reaches the core, and the replay fails |

Reading `stdin` in the implementation throws. Native code, another isolate, or a child
process with `inheritStdio` can still take a request away. The replay then fails after
the time limit.

On Windows, a child process with `inheritStdio` that outlives the driver by more than
`stepTimeout` makes a correct replay fail with a timeout, even if it writes nothing. Start
it in another mode, for example `ProcessStartMode.detached`.

## Build and test

Run these commands in `adapters/flutter`:

```sh
cargo build --package quint-connector-cli
export QUINT_CONNECTOR_CLI="$(git rev-parse --show-toplevel)/target/debug/quint-connector"
dart pub get
dart format --output=none --set-exit-if-changed .
dart analyze --fatal-infos
dart test
flutter test
```

The tests replay both suites of the [conformance set](../../spec/conformance/README.md)
and compare the results with `expected.json`. The drivers are in `test/drivers`, and
`--broken` selects the broken variant. One test needs Quint, so it runs only on request:

```sh
dart test --run-skipped --tags quint
```
