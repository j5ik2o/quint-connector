# C adapter

This library turns your handwritten driver code into a process that the
`quint-connector` core can replay traces against. It speaks the
[sidecar protocol](../../spec/sidecar-protocol.md). It needs a C11 compiler
and CMake 3.21 or later, and has no dependencies. It works on Linux, macOS,
and Windows.

The library does not read ITF files, start Quint, or compare states. The
core does that work.

## Quick start

The [inventory sample](../../examples/c/README.md) is a complete project to
copy. To add the library to your own project:

1. Install the core with a Rust toolchain:

   ```
   cargo install --git https://github.com/j5ik2o/quint-connector quint-connector-cli
   ```

2. Get this repository, for example as a Git submodule in
   `third_party/quint-connector`.
3. Write a driver, as shown below.
4. Add the driver and a test to your `CMakeLists.txt`:

   ```cmake
   include(CTest)
   add_subdirectory(third_party/quint-connector/adapters/c)

   add_executable(counter_driver counter_driver.c)
   target_link_libraries(counter_driver PRIVATE counter quint_connector::quint_connector)

   quint_connector_add_test(NAME counter_follows_the_specification
     DRIVER counter_driver
     TRACES traces)
   ```

5. Build, and run the test:

   ```
   cmake -S . -B build
   cmake --build build
   ctest --test-dir build --output-on-failure
   ```

The driver is a program on your development machine. To test code for a
device, compile the code that does not depend on the hardware for this machine.

## Write a driver

A driver fills in a `qc_driver` and passes it to `qc_run`:

| Member | What you write |
| ------ | -------------- |
| `compare_fields`, `known_actions` | The state fields to compare, and the actions that `step` accepts. Each has a count. |
| `init` | Create a new implementation and return it. |
| `step` | Call the implementation for one action. |
| `project` | Put the observable state of the implementation into `state`. |
| `close` | Release what `init` returned. Optional. |
| `user_data` | A pointer that `init` gets. Optional. |

```c
#include "counter.h"
#include "quint_connector.h"

#include <string.h>

static void *init(qc_context *context, void *user_data) {
  (void)context;
  (void)user_data;
  return counter_create();
}

static void step(qc_context *context, void *instance, const char *action) {
  int64_t amount;
  if (!qc_as_int64(context, qc_pick(context, "amount"), &amount)) {
    return;
  }
  if (strcmp(action, "Increment") == 0) {
    counter_increment(instance, amount);
  } else if (strcmp(action, "Decrement") == 0) {
    counter_decrement(instance, amount);
  } else {
    qc_fail(context, "unknown action %s", action);
  }
}

static void project(qc_context *context, void *instance, qc_value *state) {
  qc_put_field(context, state, "count", qc_integer(context, counter_value(instance)));
}

static void close_counter(qc_context *context, void *instance) {
  (void)context;
  counter_destroy(instance);
}

int main(void) {
  static const char *const fields[] = {"count"};
  static const char *const actions[] = {"Increment", "Decrement"};
  const qc_driver driver = {
      .compare_fields = fields,
      .compare_field_count = 1,
      .known_actions = actions,
      .known_action_count = 2,
      .init = init,
      .step = step,
      .project = project,
      .close = close_counter,
  };
  return qc_run(&driver);
}
```

[`values_driver.c`](tests/values_driver.c) uses every value type and a pick in
`init`. [`quint_connector.h`](include/quint_connector.h) describes every
function.

### Start every trace from nothing

`init` runs once for each trace. The library cannot see whether something
remains from the trace before, so reset static variables, files, and
devices in `init`.

### Report failures

`qc_fail` reports a failure, and the run fails. Return from the callback
after it. Every function of the library reports its own failures the same way,
for example when a pick is absent or a value has another type. Only the first
failure of a request counts, so a driver that forgets to check a result still
fails the run.

A rejection by the implementation is not a failure. Put it into the state, and
let the core compare it.

### Read picks and values

- `qc_pick` returns the value of a pick. It fails if the pick is absent or
  `None`. `qc_pick_optional` returns `NULL` for `None`.
- `qc_as_decimal` returns an integer of any size as a string of digits.
- `qc_as_int8` to `qc_as_int64` and `qc_as_uint8` to `qc_as_uint64` convert an
  integer. They return `false` and report a failure if it does not fit. They
  never cut off a number.
- `qc_as_string` returns a C string. It fails for a string with a zero byte
  inside. `qc_as_bytes` returns any string, with its length.
- `qc_count` and `qc_item` go through a tuple, a list, a set, a map, or a
  record. `qc_key` returns the key of a map entry.
- `qc_field`, `qc_variant_tag`, and `qc_variant_payload` read a record and a
  variant of a sum type.

The library owns the values and strings that it returns. They are valid only
until the callback returns, so copy what the implementation keeps.

### Create values

Create an empty collection with `qc_tuple`, `qc_list`, `qc_set`, `qc_map`, or
`qc_record`. Fill it with `qc_add`, `qc_put`, or `qc_put_field`, and then put it
into another value or into the state. It cannot change after that.

A set does not accept an element twice, and a map does not accept a key twice.
A record with only the fields `tag`, a string, and `value` is an error, because
its encoding is the same as that of a variant.

### Keep standard output for replies

Call `qc_run` first in `main`, and return its result. From then on, standard
output goes to standard error, and standard input is empty. This covers
`printf`, the descriptors 0 and 1, the standard handles on Windows, and the
programs that the implementation starts.

The library cannot protect the replies from these cases. The first four fail
the run:

- output before `qc_run`, for example from a constructor in a linked library
- code that writes to every open descriptor, or closes them all
- a process that the implementation creates with `fork` and without `exec`, if
  it still runs after the driver has ended
- on Windows, a process that the driver starts before `qc_run`, if it outlives the
  driver by more than the step time limit, even if it writes nothing. Start it
  after that call.
- code that deliberately writes a correct reply to the private descriptor

## Replay from a test

`quint_connector_add_test` adds a test to CTest. The test starts the
`quint-connector` program, which starts the driver. It looks for the program in
the environment variable `QUINT_CONNECTOR_CLI`, which must be an absolute path,
and then on `PATH`. A variable that names no program fails the test. The search
does not continue.

| Argument | Meaning |
| -------- | ------- |
| `NAME <test>` | The name of the test. |
| `DRIVER <target or program> [<argument>...]` | The driver and its arguments. |
| `TRACES <file or directory>...` | Trace files, or directories with `.itf.json` files. This does not need Quint. |
| `STEPS_CHECKED <number>...` | The test also expects this number of steps for each trace, in order. |
| `FAILS_WITH <message>` | The test passes only if the replay fails with exactly this message. Use it for a deliberately broken implementation. |
| `SEED <0x...>` | The seed to show in a failure. |
| `INIT_TIMEOUT_MS <n>`, `STEP_TIMEOUT_MS <n>` | Limits for the driver. The defaults are 30000 and 10000. |
| `RESTART_PER_TRACE` | Starts a new driver process for each trace. |

A relative path starts at the current source directory. A `DRIVER` without a path
separator is a target or a program on `PATH`. The test passes only if
the program reports a pass with at least one trace and exits with code 0. A
missing program or trace fails the test.

On Windows, the test also waits for every process that the implementation starts
and leaves running, even if its standard streams are `NUL`, because it holds the
standard error of the driver. End such a process in `close`.

To generate new traces instead, replace `TRACES` with `SPEC <file>` and
`MAIN <module>`. This needs `quint` on `PATH`, in the version of
[`QUINT_VERSION`](../../QUINT_VERSION). `SEED`, `MAX_SAMPLES`, `MAX_STEPS`,
`N_TRACES`, and `QUINT <program>` are optional.

Without CMake, compile `src/*.c` with `include/` on the include path, and start
the core yourself. Its exit code is 0 only for a pass:

```
quint-connector replay-file --trace traces --driver-cmd ./counter_driver
```

## Build and test

Build the core first, because the tests use it:

```
cargo build --package quint-connector-cli
cd adapters/c
cmake -S . -B build
cmake --build build
QUINT_CONNECTOR_CLI="$PWD/../../target/debug/quint-connector" ctest --test-dir build --output-on-failure
```

The tests replay both suites of the
[conformance set](../../spec/conformance/README.md) and compare the reports
with `expected.json`. Each driver has a broken variant, which `--broken`
selects. CI also runs the tests with the address and undefined-behaviour
sanitizers. `-DQUINT_CONNECTOR_TEST_QUINT=ON` adds a test that generates new
traces. It needs Quint.

`src/json.c` is a JSON reader for this library. Common small parsers accept a
repeated key or turn a number into a `double`, and both would hide an error.
