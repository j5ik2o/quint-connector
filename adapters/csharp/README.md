# C# adapter

`QuintConnector` is a library for .NET 8 or later. You write a driver that
connects your implementation to the actions of a Quint specification. The
library answers the requests of the `quint-connector` core, as defined in
[`spec/sidecar-protocol.md`](../../spec/sidecar-protocol.md). It has no
package dependencies.

The library does not read ITF files, start Quint, or compare states. The
core does that.

## Write a driver

A driver is a console program with one call to `DriverHost.Run`:

```csharp
using System.Numerics;
using QuintConnector;

DriverHost.Run(
    new DriverConfig(CompareFields: ["count"], KnownActions: ["Increment", "Decrement"]),
    init: picks => new CounterDriver());

class CounterDriver : IDriver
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
  that it has just used. It cannot detect static state in your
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

## Values

| Quint | Read | Write |
| ----- | ---- | ----- |
| integer | `AsInteger()`, a `BigInteger` | a `BigInteger` or `long` |
| boolean | `AsBoolean()` | a `bool` |
| string | `AsString()` | a `string` |
| tuple | `AsTuple()` | `new QuintTuple(a, b)` |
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

There is one exception. On Windows, a `printf` in native code still writes to
standard output. The core reads that text as a malformed reply, so the replay
fails.

## Build and test

Run these commands in `adapters/csharp`, with the .NET 8 SDK:

```sh
dotnet format --verify-no-changes
dotnet test
```

`tests/ConformanceDrivers` holds the correct and the broken drivers of
[the conformance set](../../spec/conformance/README.md). The tests start them
as child processes and play the core.
