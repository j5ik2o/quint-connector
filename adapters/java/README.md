# Java adapter

This library turns your handwritten driver code into a process that the
`quint-connector` core can replay traces against. It speaks the
[sidecar protocol](../../spec/sidecar-protocol.md). It needs Java 17 or
later and has no dependencies.

The library does not read ITF files, start Quint, or compare states. The
core does that work.

The JUnit 5 helper and a sample project are not here yet. See
[issue 11](https://github.com/j5ik2o/quint-connector/issues/11).

## Write a driver

A driver has four parts:

| Part | Where | What you write |
| ---- | ----- | -------------- |
| `config` | `DriverConfig` | The state fields to compare, and the actions that `step` accepts. |
| `init` | `DriverFactory.init(picks)` | Create a new driver over a new implementation. |
| `step` | `Driver.step(action, picks)` | Call the implementation for one action. |
| `project` | `Driver.project()` | Return the observable state of the implementation. |

```java
public final class CounterDriver implements Driver {
  private final Counter counter = new Counter();

  public static void main(String[] args) {
    DriverProcess.run(
        new DriverConfig(List.of("count"), List.of("Increment", "Decrement")),
        picks -> new CounterDriver());
  }

  @Override
  public void step(String action, Picks picks) {
    BigInteger amount = picks.get("amount").asInteger();
    switch (action) {
      case "Increment" -> counter.increment(amount);
      case "Decrement" -> counter.decrement(amount);
      default -> throw new IllegalArgumentException("unknown action " + action);
    }
  }

  @Override
  public Map<String, Value> project() {
    return Map.of("count", Value.of(counter.count()));
  }
}
```

The core starts the class with `--driver-cmd`, for example
`--driver-cmd "java -cp build/classes/java/main:quint-connector-0.1.0.jar CounterDriver"`.
The current CLI does not start external drivers yet. Until
[issue 8](https://github.com/j5ik2o/quint-connector/issues/8) is done, a
pass of `quint-connector` says nothing about a Java driver.

[`ValuesDriver`](src/test/java/io/github/j5ik2o/quint/connector/conformance/ValuesDriver.java)
is a complete example that uses every value type and a pick in `init`.

## Start every trace from nothing

`init` runs once for each trace. Keep the implementation in fields of the
driver, and create it in the constructor. Then nothing can remain from the
trace before. The library fails the run if `init` returns a driver
that it returned before. It cannot see static fields, files, or databases, so reset
those in `init`.

If the driver holds resources, release them in `close()`. The library calls
it before the next `init` and at the end of the run.

## Read picks and values

- `picks.get(name)` returns the value of a pick. It throws if the pick is
  absent or `None`.
- `picks.find(name)` is for a pick that the action does not always use. It
  returns an empty `Optional` for `None`, and throws if the pick is absent.
- `asInteger()`, `asBoolean()`, `asString()`, `asTuple()`, `asList()`,
  `asSet()`, `asMap()`, `asRecord()`, `field(name)`, and `asVariant()` read a value.
  They throw if the value has another type.
- Integers are `BigInteger`. `asIntExact()` and `asLongExact()` narrow an
  integer and throw if it does not fit. Do not call `intValue()` or
  `longValue()` on a `BigInteger`, because they truncate it.

The library reports every exception from the driver code to the core, which
fails the run. The stack trace goes to standard error.

## Keep standard output for replies

Call `DriverProcess.run` as the first statement of `main`. From then on,
`System.out` writes to standard error, and `System.in` is empty. The method
ends the JVM and sets the exit code.

The library cannot redirect output that bypasses `System.out`. That is
output from native code, from a stream on `FileDescriptor.out`, and from a
child process that inherits standard output. Such output fails the run. For
a child process, use `ProcessBuilder.Redirect` to send its output elsewhere.

## Build and test

```
./gradlew check
```

The tests start the counter driver and the values driver of the
[conformance set](../../spec/conformance/README.md) as child processes and
check their replies. Each driver has a broken variant, which `--broken`
selects.
