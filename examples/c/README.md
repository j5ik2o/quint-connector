# Inventory sample in C

The C implementation of the [inventory sample](../inventory/README.md).
Read that guide first. It explains the specification, the traces, and how
to read a failure.

You need a C11 compiler, CMake 3.21 or later, and the `quint-connector`
program. You do not need Quint. Install `quint-connector` with a Rust
toolchain:

```
cargo install --git https://github.com/j5ik2o/quint-connector quint-connector-cli
```

Then run the tests in this directory:

```
cmake -S . -B build
cmake --build build
ctest --test-dir build --output-on-failure
```

With Visual Studio, add `--config Debug` to the second command and `-C Debug`
to the third. If `quint-connector` is not on `PATH`, set the environment
variable `QUINT_CONNECTOR_CLI` to the absolute path of the program.

| File | Content |
| ---- | ------- |
| `src/inventory.h`, `src/inventory.c` | The inventory. Ordinary code that knows nothing about Quint and allocates no memory. |
| `tests/inventory_driver.c` | The driver: calls the inventory and projects its state |
| `tests/broken_cancel.c` | A `cancel` with a deliberate bug |
| `CMakeLists.txt` | The build and the tests: replay the traces, catch the bug |

Only the driver uses the library, so it never becomes part of your
application.

## See it fail

In `src/inventory.c`, change `inventory_cancel` so that it refuses only
shipped reservations:

```c
if (found->status == RESERVATION_SHIPPED) {
```

Build and run the tests again. `inventory_follows_the_specification` fails with
the message that the guide explains:

```
trace 0 step 15 action Cancel: field available diverged: expected Map("keyboard" -> 3, "mouse" -> 8), actual Map("keyboard" -> 3, "mouse" -> 9)
```

## Use it for your own code

1. Copy this directory. Copy your specification and its traces, or
   `../inventory`, next to your code.
2. Get the library, for example as a Git submodule:

   ```
   git submodule add https://github.com/j5ik2o/quint-connector third_party/quint-connector
   ```

3. In `CMakeLists.txt`, change the two paths at the top:

   | Variable | Value |
   | -------- | ----- |
   | `QUINT_CONNECTOR_SOURCE` | The directory `adapters/c` of the library |
   | `TRACES` | The directory with your `.itf.json` files |

4. Run the tests. The tests of the inventory must still pass.
5. Replace `src/` with your code.
6. In `inventory_driver.c`, change `init`, `step`, `project`, and the two lists
   in `main`.
7. In `CMakeLists.txt`, change the expected number of steps. There is one number
   for each trace.
8. Break your code on purpose, and check that the test fails. Keep that
   negative control, as `broken_cancel.c` does here.

The [adapter guide](../../adapters/c/README.md) explains the values, the
options, and how to replay newly generated traces.
