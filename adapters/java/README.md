# Java adapter

Replay traces of a Quint specification against your Java code, from a JUnit
test. You need Java 17 or later.

| Module | Use |
| ------ | --- |
| `quint-connector` | The driver: connects your code to the actions and the state of the specification. It has no dependencies. |
| `quint-connector-junit` | `QuintReplay`: starts the `quint-connector` program from a test and reports the result. |
| `quint-connector-cli` | The `quint-connector` program for Linux and macOS (x64 and arm64) and Windows (x64). `quint-connector-junit` depends on it, so you need no Rust toolchain. |

The library does not read ITF files, start Quint, or compare states. The
`quint-connector` program does that work, and it talks to the driver with the
[sidecar protocol](../../spec/sidecar-protocol.md).

## Quick start

The [inventory sample](../../examples/java/README.md) is a complete project to
copy. These are the steps for an existing project:

1. Add the test dependency `io.github.j5ik2o:quint-connector-junit`. It brings
   the `quint-connector` program with it. [Get the packages](#get-the-packages)
   shows how, for Gradle and Maven.

   The library is not published yet. Until then, the sample
   [explains how to get it](../../examples/java/README.md#use-it-for-your-own-code),
   and you need a Rust toolchain to install the program:

   ```
   cargo install --git https://github.com/j5ik2o/quint-connector quint-connector-cli
   ```

2. Write a driver in your test sources, as the next section shows.
3. Replay your traces in a test:

   ```java
   @Test
   void theCounterFollowsTheSpecification() {
     QuintReplay.withDriver(CounterDriver.class).replayFiles(Path.of("src/test/resources/traces"));
   }
   ```

A difference fails the test with the position, the field, and both values:

```
trace 0 step 3 action Increment: field count diverged: expected 0, actual 1
```

## Get the packages

The packages are for GitHub Packages, which wants a login. First set
`GITHUB_PACKAGES_USER` and `GITHUB_PACKAGES_TOKEN`, as the
[main README](../../README.md#java-and-c-github-packages) shows. The files below
contain only the names of these variables, so you can commit them.

### Gradle

In `build.gradle.kts`:

```kotlin
repositories {
  mavenCentral()
  maven("https://maven.pkg.github.com/j5ik2o/quint-connector") {
    credentials {
      username = providers.environmentVariable("GITHUB_PACKAGES_USER").orNull
      password = providers.environmentVariable("GITHUB_PACKAGES_TOKEN").orNull
    }
    content { includeGroup("io.github.j5ik2o") }
  }
}

dependencies {
  testImplementation("io.github.j5ik2o:quint-connector-junit:0.1.0")
}
```

If `settings.gradle.kts` declares the repositories of your project, add the
`maven` block there.

### Maven

In `~/.m2/settings.xml`, refer to the variables:

```xml
<settings>
  <servers>
    <server>
      <id>github</id>
      <username>${env.GITHUB_PACKAGES_USER}</username>
      <password>${env.GITHUB_PACKAGES_TOKEN}</password>
    </server>
  </servers>
</settings>
```

In `pom.xml`, name the repository with the same `id`. Keep Maven Central first,
so that Maven looks for other libraries there:

```xml
<repositories>
  <repository>
    <id>central</id>
    <url>https://repo.maven.apache.org/maven2</url>
  </repository>
  <repository>
    <id>github</id>
    <url>https://maven.pkg.github.com/j5ik2o/quint-connector</url>
  </repository>
</repositories>

<dependencies>
  <dependency>
    <groupId>io.github.j5ik2o</groupId>
    <artifactId>quint-connector-junit</artifactId>
    <version>0.1.0</version>
    <scope>test</scope>
  </dependency>
</dependencies>
```

In GitHub Actions, `actions/setup-java` writes the settings file. The rest of the
job is in the [main README](../../README.md#java-and-c-github-packages):

```yaml
- uses: actions/setup-java@v6
  with:
    distribution: temurin
    java-version: 17
    server-id: github
    server-username: GITHUB_PACKAGES_USER
    server-password: GITHUB_PACKAGES_TOKEN
- run: mvn --batch-mode verify
  env:
    GITHUB_PACKAGES_USER: ${{ github.actor }}
    GITHUB_PACKAGES_TOKEN: ${{ github.token }}
```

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

[`ValuesDriver`](src/testFixtures/java/io/github/j5ik2o/quint/connector/conformance/ValuesDriver.java)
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
  `asSet()`, `asMap()`, `asRecord()`, `field(name)`, and `asVariant()` read a
  value. They throw if the value has another type.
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
Without that, a child process that outlives the driver by more than the step
time limit makes a correct replay fail with a timeout, even if it writes nothing.

The JVM itself also logs warnings to standard output, even before `main`
starts. On Linux this can happen when several JVMs start at the same time.
`QuintReplay.withDriver` moves these warnings to standard error. If you write
the `java` command yourself, for `withDriverCommand` or `--driver-cmd`, add the
same options:

```
java -Xlog:all=off:stdout -Xlog:all=warning:stderr -cp <class path> <main class>
```

## Replay from a test

`QuintReplay` looks for the `quint-connector` program in this order:

1. the path given to `executable(path)`
2. the environment variable `QUINT_CONNECTOR_CLI`
3. the package `quint-connector-cli`
4. `PATH`, if the package does not have the program for your platform

A setting that names no program fails the test. The search does not continue.
The package comes before `PATH`, so a program that you installed for another
project does not change the result of your test.

The program must have the version of the library. `QuintReplay` asks it with
`--version` and fails the test if the versions differ.

A program from the package is copied to a new directory in `java.io.tmpdir`, and
deleted when the JVM ends. If programs cannot run there, set `java.io.tmpdir` to
another directory.

| Method | Effect |
| ------ | ------ |
| `withDriver(main, arguments...)` | Starts the driver with the Java version and the class path of the test. |
| `withDriverCommand(command)` | Starts any program as the driver. Give the program and each argument as one element, without quotes. |
| `replayFiles(paths...)` | Replays trace files, or all `.itf.json` files of a directory. This does not need Quint. |
| `run(simulation)` | Generates new traces and replays them. This needs Quint on `PATH`, in the version of [`QUINT_VERSION`](../../QUINT_VERSION). |
| `seed(seed)` | For `run`, the seed of the traces. For `replayFiles`, the seed to show in a failure. |
| `initTimeout(limit)`, `stepTimeout(limit)` | Limit the driver. The defaults are 30 and 10 seconds. |
| `restartPerTrace()` | Starts a new driver process for each trace. |

The test passes only if the program reports a pass with at least one trace and
exits with code 0. There are two kinds of failure:

- `ReplayFailedError`: the program replayed the traces and found a problem.
  `failure()` returns the parts of the report. Expect this type in a test with a
  deliberately broken implementation.
- `AssertionFailedError`: there is no result, for example because the program or
  the traces are missing. The message says why.

If a JUnit timeout interrupts the test, `QuintReplay` stops the program, Quint,
and the driver. It also stops them when the JVM ends. In both cases, no generated
trace stays. If something kills only the JVM, the program goes on. It waits until
Quint ends, which has no time limit, and stops the driver at the limits of
`initTimeout` and `stepTimeout`. Then it removes the generated traces. If something
also kills the program, a directory with the name `quint-connector-*` can stay in
the temporary directory. The output of the driver appears in the output of the test.

`run` looks for `quint` on `PATH`. On Windows, it also finds the `quint.cmd` that npm
installs.

Gradle does not run a test again if none of its inputs changed, and it does not
know the `quint-connector` program. Call `doNotTrackState` in the test task, as
the sample does, so that a new version of the program or a trace outside the
project always runs the tests.

## Build and test

Build the program first, because the tests use it:

```
cargo build --package quint-connector-cli
cd adapters/java
./gradlew check
```

The tests replay both suites of the
[conformance set](../../spec/conformance/README.md) and compare the results with
`expected.json`. The drivers are in `src/testFixtures`, each with a broken
variant, which `--broken` selects. `./gradlew quintTest` also generates new
traces. It needs Quint.
