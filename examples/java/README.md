# Inventory sample in Java

The Java implementation of the [inventory sample](../inventory/README.md).
Read that guide first. It explains the specification, the traces, and how
to read a failure.

You need Java 17 or later. You do not need Quint. In this repository, the sample
builds the library from the source, so it also needs the `quint-connector`
program and a Rust toolchain. [A copy](#use-it-for-your-own-code) needs neither,
except on Windows on arm64, which the package does not contain.
From the root of this repository:

```
cargo install --path cli
cd examples/java
./gradlew check
```

If the program is not on `PATH`, set the environment variable
`QUINT_CONNECTOR_CLI` to its path.

| File | Content |
| ---- | ------- |
| `src/main/.../Inventory.java` | The inventory. Ordinary code that knows nothing about Quint. |
| `src/test/.../InventoryDriver.java` | The driver: calls the inventory and projects its state |
| `src/test/.../InventoryReplayTest.java` | The tests: replay the traces, and catch the bug |
| `src/test/.../BrokenInventory.java` | A `cancel` with a deliberate bug |

quint-connector is a test dependency only, so it never becomes part of your
application.

## How the parts fit together

The test is an ordinary JUnit test:

```java
QuintReplay.withDriver(InventoryDriver.class).replayFiles(TRACES);
```

`QuintReplay` starts the `quint-connector` program. The program reads the
traces and starts `InventoryDriver.main` in a second JVM, with the class path
of the test. It then sends the steps to the driver and compares the state
after each step. The driver runs in another process, so a breakpoint in the
driver or in the inventory does not stop there when you debug the test.

## See it fail

In `Inventory.java`, change `openReservation` so that it refuses only shipped
reservations:

```java
if (reservation.status() == ReservationStatus.SHIPPED) {
```

Run the tests again. `theInventoryFollowsTheSpecification` fails with the
message that the guide explains:

```
trace 0 step 15 action Cancel: field available diverged: expected Map("keyboard" -> 3, "mouse" -> 8), actual Map("keyboard" -> 3, "mouse" -> 9)
```

## Use it for your own code

1. Copy this directory.
2. In `settings.gradle.kts`, remove the line with `includeBuild`. Gradle then takes
   the library and the program from GitHub Packages. That needs a login, so set
   `GITHUB_PACKAGES_USER` and `GITHUB_PACKAGES_TOKEN`, as the
   [main README](https://github.com/j5ik2o/quint-connector/blob/main/README.md#java-and-c-github-packages) shows. For Maven, see
   [the adapter README](https://github.com/j5ik2o/quint-connector/blob/main/adapters/java/README.md#maven).
   Unset `QUINT_CONNECTOR_CLI`, which comes before the program in the package.
3. Write your specification, and generate traces from it. The
   [guide](../inventory/README.md) shows how. Put the traces into
   `src/test/resources/traces`.
4. In `InventoryReplayTest.java`, change `TRACES` to
   `Path.of("src/test/resources/traces")`, and change the expected number of
   traces and steps.
5. Replace the inventory with your code. In the driver, change `CONFIG`,
   `main`, `step`, and `project`. The helper methods at the end convert between
   Quint values and Java types.
6. Break your code on purpose, and check that the test fails. Keep that
   negative control, as `BrokenInventory` does here.

[The adapter README](../../adapters/java/README.md) describes the driver, the
values, and the options of `QuintReplay`.
