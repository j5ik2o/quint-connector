using QuintConnector.Xunit;
using Warehouse.Driver;
using Xunit;

namespace Warehouse.Tests;

/// <summary>Replays the shared inventory traces against the C# inventory.</summary>
public class InventoryTests
{
    [Fact]
    public async Task The_inventory_follows_the_specification()
    {
        var report = await QuintReplay.ReplayFileAsync(DriverCommand.For<InventoryDriver>(), ["traces"]);

        // A replay proves nothing about traces that are not there.
        Assert.Equal(
            [new ReplayedTrace(0, 20), new ReplayedTrace(1, 20), new ReplayedTrace(2, 20)],
            report.Traces);
    }

    [Fact]
    public async Task Cancelling_twice_is_caught_when_it_returns_the_units_twice()
    {
        var driver = DriverCommand.For<InventoryDriver>("--broken-cancel");

        var error = await Assert.ThrowsAsync<ReplayFailedException>(
            () => QuintReplay.ReplayFileAsync(driver, ["traces"]));

        Assert.Equal(
            """
            trace 0 step 15 action Cancel: field available diverged: expected Map("keyboard" -> 3, "mouse" -> 8), actual Map("keyboard" -> 3, "mouse" -> 9)
            """,
            error.Message);
    }
}
