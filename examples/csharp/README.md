# Inventory sample in C#

The C# implementation of the [inventory sample](../inventory/README.md).
Read that guide first. It explains the specification, the traces, and how
to read a failure.

You need the .NET 10 SDK. You do not need Quint. In this repository, the sample
builds the library from the source, so it also needs the `quint-connector`
program. [A copy](#use-it-for-your-own-code) does not, except on Windows on
arm64, which the package does not contain. Install the program with a Rust
toolchain:

```
cargo install --git https://github.com/j5ik2o/quint-connector quint-connector-cli
```

Then run the tests in this directory:

```
dotnet test
```

If `quint-connector` is not on `PATH`, set the environment variable
`QUINT_CONNECTOR_CLI` to the path of the program.

| File | Content |
| ---- | ------- |
| `src/Warehouse/` | The inventory. Ordinary code that knows nothing about Quint. |
| `src/Warehouse/Inventory.Broken.cs` | A `Cancel` with a deliberate bug |
| `tests/Warehouse.Driver/InventoryDriver.cs` | The driver: calls the inventory and projects its state |
| `tests/Warehouse.Driver/Program.cs` | The driver program: creates a new inventory for each trace |
| `tests/Warehouse.Tests/InventoryTests.cs` | The tests: replay the traces, catch the bug |

`quint-connector` starts the driver as a separate program. The driver is
therefore a project of its own. Only the projects in `tests/` use the
library, so it never becomes part of your application.

## See it fail

In `src/Warehouse/Inventory.cs`, change `Cancel` so that it refuses only
shipped reservations:

```csharp
if (reservation.Status == ReservationStatus.Shipped)
```

Run the tests again. `The_inventory_follows_the_specification` fails with
the message that the guide explains:

```
trace 0 step 15 action Cancel: field available diverged: expected Map("keyboard" -> 3, "mouse" -> 8), actual Map("keyboard" -> 3, "mouse" -> 9)
```

## Use it for your own code

1. Copy this directory. Copy your specification and its traces, or
   `../inventory`, next to your code.
2. In `Directory.Build.props`, change `SpecificationDirectory` to the directory that
   holds `traces/`, and remove `QuintConnectorSource`.
3. Use the published packages, which bring the program with them. Replace the
   `ProjectReference` lines that contain `$(QuintConnectorSource)`:

   ```xml
   <!-- tests/Warehouse.Driver/Warehouse.Driver.csproj -->
   <PackageReference Include="QuintConnector" Version="0.1.0" />
   <!-- tests/Warehouse.Tests/Warehouse.Tests.csproj -->
   <PackageReference Include="QuintConnector.Xunit" Version="0.1.0" />
   ```

   Add the `nuget.config` and set the two variables, as the
   [adapter guide](https://github.com/j5ik2o/quint-connector/blob/main/adapters/csharp/README.md#get-the-packages) shows.
   Unset `QUINT_CONNECTOR_CLI`, which comes before the program in the package.
4. Run `dotnet test`. The tests of the inventory must still pass.
5. Replace `src/Warehouse` with your code. If you have a project already,
   change the reference in `Warehouse.Driver.csproj` instead.
6. In `InventoryDriver.cs`, change `Config`, `Step`, and `Project`. In
   `Program.cs`, create your implementation. Remove the `cancel` parameter
   from both. It exists only for the deliberate bug.
7. In `InventoryTests.cs`, change the expected number of traces and steps.
   Break your code on purpose once, and check that the test fails.

The [adapter guide](../../adapters/csharp/README.md) explains the values,
the options, and how to replay newly generated traces.
