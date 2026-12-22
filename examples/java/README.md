# Inventory sample in Java

The Java implementation of the [inventory sample](../inventory/README.md).
Read that guide first. It explains the specification, the traces, and how
to read a failure.

You need Java 17 or later and the `quint-connector` program. You do not need
Quint. From the root of this repository:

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
2. Get the library. It is not published yet, so clone this repository. Then
   choose one way:
   - **Gradle builds it from the clone.** In `settings.gradle.kts`, change the
     path in `includeBuild` to `adapters/java` in your clone.
   - **Maven, or Gradle without `includeBuild`.** Run
     `./gradlew publishToMavenLocal` in `adapters/java` of your clone. This
     puts version 0.1.0 into your local Maven repository. In Gradle, remove
     `includeBuild` and add `mavenLocal()` to `repositories`. In Maven, add the
     dependency:

     ```xml
     <dependency>
       <groupId>io.github.j5ik2o</groupId>
       <artifactId>quint-connector-junit</artifactId>
       <version>0.1.0</version>
       <scope>test</scope>
     </dependency>
     ```

3. Write your specification, and generate traces from it. The
   [guide](../inventory/README.md) shows how. Put the traces into
   `src/test/resources/traces`.
4. In `InventoryReplayTest.java`, change `TRACES` to
   `Path.of("src/test/resources/traces")`, and change the expected number of
   traces and steps. In `build.gradle.kts`, remove the `inputs.dir` line. Gradle
   tracks the files in `src/test/resources` itself.
5. Replace the inventory with your code. In the driver, change `CONFIG`,
   `main`, `step`, and `project`. The helper methods at the end convert between
   Quint values and Java types.
6. Break your code on purpose, and check that the test fails. Keep that
   negative control, as `BrokenInventory` does here.

[The adapter README](../../adapters/java/README.md) describes the driver, the
values, and the options of `QuintReplay`.
