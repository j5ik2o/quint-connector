# C# adapter

Check a .NET implementation against a Quint specification. There are three
packages, for .NET 8 or later:

| Package | Content |
| ------- | ------- |
| `QuintConnector` | The driver side: your code answers the requests of the `quint-connector` core. No package dependencies. |
| `QuintConnector.Xunit` | A helper that starts a replay from an xUnit v3 test and reports the result |
| `QuintConnector.Cli` | The core: the `quint-connector` program for Linux and macOS (x64 and arm64) and Windows (x64). `QuintConnector.Xunit` depends on it, so you need no Rust toolchain. |

The libraries do not read ITF files, start Quint, or compare states. The
core does that, as defined in
[`spec/sidecar-protocol.md`](../../spec/sidecar-protocol.md).

## Quick start

The [inventory sample](../../examples/csharp/README.md) is a complete
project to copy. These are the parts:

1. Write a [driver](#write-a-driver) in a console project of its own, with the
   package `QuintConnector`. The core starts it as a program.
2. Reference the driver project and the package `QuintConnector.Xunit` from the
   test project, and copy the traces to its output directory:

   ```xml
   <None Include="traces/*.itf.json" CopyToOutputDirectory="PreserveNewest" />
   ```

3. Write the test:

   ```csharp
   using QuintConnector.Xunit;
   using Xunit;

   public class CounterTests
   {
       [Fact]
       public Task The_counter_follows_the_specification() =>
           QuintReplay.ReplayFileAsync(DriverCommand.For<CounterDriver>(), ["traces"]);
   }
   ```

[Get the packages](#get-the-packages) shows how to add them. They are not
published yet. Until then, the
[sample](../../examples/csharp/README.md#use-it-for-your-own-code) explains how
to use the source, and you need a Rust toolchain to install the core:

```sh
cargo install --git https://github.com/j5ik2o/quint-connector quint-connector-cli
```

`dotnet test` then replays every trace. A failure names the first step that
differs:

```
trace 0 step 3 action Increment: field count diverged: expected 0, actual 1
```

## Get the packages

The packages are for GitHub Packages, which wants a login. First set
`GITHUB_PACKAGES_USER` and `GITHUB_PACKAGES_TOKEN`, as the
[main README](../../README.md#java-and-c-github-packages) shows. Then put this
`nuget.config` next to your solution. It contains only the names of the
variables, so you can commit it:

```xml
<?xml version="1.0" encoding="utf-8"?>
<configuration>
  <packageSources>
    <clear />
    <add key="nuget.org" value="https://api.nuget.org/v3/index.json" />
    <add key="github" value="https://nuget.pkg.github.com/j5ik2o/index.json" />
  </packageSources>
  <packageSourceCredentials>
    <github>
      <add key="Username" value="%GITHUB_PACKAGES_USER%" />
      <add key="ClearTextPassword" value="%GITHUB_PACKAGES_TOKEN%" />
    </github>
  </packageSourceCredentials>
  <!-- Every package comes from only one of the two. -->
  <packageSourceMapping>
    <packageSource key="nuget.org">
      <package pattern="*" />
    </packageSource>
    <packageSource key="github">
      <package pattern="QuintConnector" />
      <package pattern="QuintConnector.*" />
    </packageSource>
  </packageSourceMapping>
</configuration>
```

Add the packages, the first one to the driver project and the second one to the
test project:

```xml
<PackageReference Include="QuintConnector" Version="0.1.0" />
<PackageReference Include="QuintConnector.Xunit" Version="0.1.0" />
```

The [main README](../../README.md#java-and-c-github-packages) also has the job
for GitHub Actions.

## Write a driver

A driver is a console program with one call to `DriverHost.Run`:

```csharp
using System.Numerics;
using QuintConnector;

DriverHost.Run(
    new DriverConfig(CompareFields: ["count"], KnownActions: ["Increment", "Decrement"]),
    init: picks => new CounterDriver());

public class CounterDriver : IDriver
{
    private readonly Counter _counter = new();

    public void Step(string action, Picks picks)
    {
        switch (action)
        {
            case "Increment":
                _counter.Add(picks["amount"].AsInteger());
                break;
            case "Decrement":
                _counter.Add(-picks["amount"].AsInteger());
                break;
            default:
                throw new ArgumentException($"no handler for the action '{action}'");
        }
    }

    public QuintRecord Project() => new(("count", _counter.Count));
}

class Counter
{
    public BigInteger Count { get; private set; }

    public void Add(BigInteger amount) => Count += amount;
}
```

- `init` runs at the start of every trace, with the picks of state 0. Create
  a new driver and a new implementation there. The library rejects a driver
  that it has used before. It cannot detect static state in your
  implementation, so reset such state in `init`.
- `Step` executes one action. Return only when its effect is complete.
- `Project` returns the state of the implementation. It needs a field for
  each name in `CompareFields`.
- If the driver implements `IDisposable`, the library disposes it when its
  trace ends.
- Throw an exception for anything that goes wrong. The core then fails the
  replay and reports the message. The stack trace goes to standard error.

`DriverHost.Run` does not return. It exits the process with the exit code that
the protocol requires.

## Replay from a test

| Method | Traces |
| ------ | ------ |
| `QuintReplay.ReplayFileAsync(driver, traces)` | Committed files, or directories of them. Quint is not needed. |
| `QuintReplay.RunAsync(driver, spec, main)` | New ones that Quint generates. The pinned Quint must be on `PATH`. |

- **The driver.** `DriverCommand.For<CounterDriver>("--verbose")` starts the
  program that contains the type, with these arguments. For another program,
  use `new DriverCommand("path/to/program", "argument")`. Do not add quotes.
- **The core.** The helper takes the path from `ReplayOptions.CliPath`, then
  from the environment variable `QUINT_CONNECTOR_CLI`, and then takes the
  program from the package `QuintConnector.Cli`. It searches `PATH` only if the
  package does not have the program for your platform, so a program that you
  installed for another project does not change the result. A path that does not
  exist fails the test, and so does a core of another version than the library.
- **The result.** The methods return only if the core exits with code 0 and
  reports a pass of at least one trace. Otherwise they throw a
  `ReplayFailedException`, and the test fails. `Failure` holds the parts of
  the report, for a test that expects a failure.
- **Relative paths** start at the output directory of the test project.
- **The log.** What the driver writes to standard error becomes the output of
  the test.
- **Time limits.** Set `InitTimeout` and `StepTimeout` in `ReplayOptions`.
  If xUnit cancels a test, the helper stops the core, Quint, and the driver. It
  also stops them when the test process ends, on Linux and macOS also on SIGTERM
  and SIGHUP. In these cases, no generated trace stays. If something kills only
  the test process, the core goes on. It waits until Quint ends, which has no
  time limit, and stops the driver at these limits. Then it removes the generated
  traces. If something also kills the core, a directory with the name
  `quint-connector-*` can stay in the temporary directory.

`RunAsync` looks for `quint` on `PATH`. On Windows, it also finds the `quint.cmd`
that npm installs. `RunOptions.QuintPath` names another program.

## Values

| Quint | Read | Write |
| ----- | ---- | ----- |
| integer | `AsInteger()`, a `BigInteger` | a `BigInteger` or `long` |
| boolean | `AsBoolean()` | a `bool` |
| string | `AsString()` | a `string` |
| tuple | `AsTuple()` | `new QuintTuple(a, b)` |
| list | `AsList()` | `new QuintList(elements)` |
| set | `AsSet()` | `new QuintSet(elements)` |
| map | `AsMap()` | `new QuintMap(entries)` |
| record | `AsRecord()` | `new QuintRecord(("name", value))` |
| variant of a sum type | `AsVariant()` | `new QuintVariant("Circle", radius)` or `new QuintVariant("Empty")` |

Each `As` method throws when the value has another type. `AsInt32()` and
`AsInt64()` also throw when the integer does not fit.

`picks["amount"]` throws when the pick is absent or `None`. If only some
branches of an action use a pick, read it with `picks.GetOptional("amount")`.
It returns `null` for `None`, and it still throws for an absent pick.

## Standard streams

Call `DriverHost.Run` before other code. From then on, standard output goes to
standard error, for `Console`, native code, and child processes. Standard input
is empty for all of them.

A process that inherits standard output before that call, and outlives the driver
by more than the step time limit, makes a correct replay fail with a timeout,
even if it writes nothing. Start it after that call.

## Build and test

Run these commands in `adapters/csharp`, with the .NET 10 SDK and the
.NET 8 runtime. The library targets .NET 8, and the tests run on both versions:

```sh
cargo build --package quint-connector-cli
export QUINT_CONNECTOR_CLI="$(git rev-parse --show-toplevel)/target/debug/quint-connector"
dotnet format --verify-no-changes
dotnet test
```

`tests/ConformanceDrivers` holds the correct and the broken drivers of
[the conformance set](../../spec/conformance/README.md).
`QuintConnector.Tests` plays the core against them.
`QuintConnector.Xunit.Tests` replays the whole set with the real core.

One test needs Quint, so it runs only on request:

```sh
dotnet test --project tests/QuintConnector.Xunit.Tests --explicit only
```
