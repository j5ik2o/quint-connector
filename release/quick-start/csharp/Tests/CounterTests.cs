using QuintConnector.Xunit;
using Xunit;

public class CounterTests
{
    [Fact]
    public async Task The_counter_follows_the_specification()
    {
        var report = await QuintReplay.ReplayFileAsync(DriverCommand.For<CounterDriver>(), ["traces"]);
        Assert.Equal(10, report.Traces.Count);
    }

    [Fact]
    public async Task The_replay_finds_a_bug()
    {
        var error = await Assert.ThrowsAsync<ReplayFailedException>(
            () => QuintReplay.ReplayFileAsync(DriverCommand.For<CounterDriver>("bug"), ["traces"]));
        Assert.Contains("trace 0 step 3 action Increment: field count diverged: expected 0, actual 1", error.Message);
    }
}
