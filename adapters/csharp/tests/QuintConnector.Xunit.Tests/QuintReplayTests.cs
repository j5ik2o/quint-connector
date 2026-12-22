using System.Diagnostics;
using ConformanceDrivers;

namespace QuintConnector.Xunit.Tests;

/// <summary>The helper with the real core.</summary>
public class QuintReplayTests
{
    private const string Trace = "conformance/counter_0.itf.json";

    [Fact]
    public async Task Failure_names_the_position_the_values_and_the_seed()
    {
        var error = await Assert.ThrowsAsync<ReplayFailedException>(() => QuintReplay.ReplayFileAsync(
            DriverCommand.For<CounterDriver>("counter", "--broken"), [Trace], new ReplayOptions { Seed = "0x51ab" }));
        Assert.Equal(
            "trace 0 step 3 action Increment: field count diverged: expected 0, actual 1 (seed 0x51ab)", error.Message);
        Assert.Equal("0x51ab", error.Seed);
    }

    [Fact]
    public async Task Driver_error_has_the_reason()
    {
        var error = await Assert.ThrowsAsync<ReplayFailedException>(
            () => QuintReplay.ReplayFileAsync(DriverCommand.For<CounterDriver>("limited"), [Trace]));
        Assert.Equal("trace 0 step 1 action Decrement: DriverError: the counter must not be negative", error.Message);
    }

    [Fact]
    public async Task Driver_that_does_not_start_is_a_failure()
    {
        var error = await Assert.ThrowsAsync<ReplayFailedException>(
            () => QuintReplay.ReplayFileAsync(new DriverCommand("no such program"), [Trace]));
        Assert.Contains("no such program", error.Message);
    }

    [Fact]
    public async Task Timeout_of_the_driver_is_a_failure()
    {
        using var directory = new TemporaryDirectory();
        var error = await Assert.ThrowsAsync<ReplayFailedException>(() => QuintReplay.ReplayFileAsync(
            DriverCommand.For<CounterDriver>("hanging", directory.File("ids")),
            [Trace],
            new ReplayOptions { InitTimeout = TimeSpan.FromSeconds(2) }));
        Assert.Contains("timeout after 2000 ms", error.Message);
    }

    [Fact]
    public async Task Paths_can_contain_spaces_and_quotes()
    {
        using var directory = new TemporaryDirectory();
        var trace = directory.File("a trace.itf.json");
        File.Copy(Path.Combine(AppContext.BaseDirectory, Trace), trace);
        foreach (var file in Directory.EnumerateFiles(AppContext.BaseDirectory, "*.*").Where(file =>
            Path.GetFileName(file).StartsWith("ConformanceDrivers.", StringComparison.Ordinal)
            || Path.GetFileName(file) == "QuintConnector.dll"))
        {
            File.Copy(file, directory.File(Path.GetFileName(file)));
        }

        var report = await QuintReplay.ReplayFileAsync(
            new DriverCommand("dotnet", directory.File("ConformanceDrivers.dll"), "counter"), [trace]);
        Assert.Equal([new ReplayedTrace(0, 10)], report.Traces);
    }

    [Fact]
    public async Task Process_that_the_driver_leaves_behind_does_not_block_a_pass()
    {
        using var directory = new TemporaryDirectory();
        var trace = directory.File("noisy.itf.json");
        await File.WriteAllTextAsync(
            trace,
            """
            {"#meta": {"format": "ITF", "status": "ok"}, "vars": ["inputBytes"], "states": [
              {"inputBytes": {"#bigint": "0"}, "mbt::actionTaken": "init", "mbt::nondetPicks": {}},
              {"inputBytes": {"#bigint": "0"}, "mbt::actionTaken": "LeaveWorkRunning", "mbt::nondetPicks": {}}]}
            """,
            TestContext.Current.CancellationToken);
        var clock = Stopwatch.StartNew();
        await QuintReplay.ReplayFileAsync(DriverCommand.For<CounterDriver>("noisy"), [trace]);
        Assert.True(clock.Elapsed < TimeSpan.FromSeconds(30), $"took {clock.Elapsed}");
    }

    // xUnit closes the output of a test at its time limit, so a log that comes after the replay would be lost.
    [Fact]
    public async Task Log_of_the_driver_is_in_the_output_while_the_replay_runs()
    {
        using var directory = new TemporaryDirectory();
        var replay = QuintReplay.ReplayFileAsync(
            DriverCommand.For<CounterDriver>("hanging", directory.File("ids")),
            [Trace],
            new ReplayOptions { InitTimeout = TimeSpan.FromSeconds(5) });

        await WaitUntil(() => TestContext.Current.TestOutputHelper!.Output.Contains("the driver hangs"));
        Assert.False(replay.IsCompleted);

        await Assert.ThrowsAsync<ReplayFailedException>(() => replay);
    }

    [Fact]
    public async Task Cancellation_stops_the_driver_and_its_children()
    {
        using var directory = new TemporaryDirectory();
        var file = directory.File("ids");
        using var cancellation = new CancellationTokenSource();
        var replay = CoreProcess.Run(
            CoreLocator.Find(null, Environment.GetEnvironmentVariable, AppContext.BaseDirectory).Path,
            [
                "replay-file", "--trace", Path.Combine(AppContext.BaseDirectory, Trace),
                "--driver-cmd", DriverCommand.For<CounterDriver>("hanging", file).ToString(), "--json",
            ],
            cancellation.Token);
        await WaitUntil(() => File.Exists(file));
        var ids = (await File.ReadAllTextAsync(file, TestContext.Current.CancellationToken)).Split(' ').Select(int.Parse).ToArray();
        Assert.Equal(2, ids.Length);
        Assert.All(ids, id => Assert.True(IsRunning(id)));

        await cancellation.CancelAsync();

        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => replay);
        await WaitUntil(() => !ids.Any(IsRunning));
    }

    [Fact]
    public async Task Cancellation_stops_quint_and_leaves_no_trace()
    {
        using var directory = new TemporaryDirectory();
        var file = directory.File("started");
        using var cancellation = new CancellationTokenSource();
        var run = CoreProcess.Run(
            CoreLocator.Find(null, Environment.GetEnvironmentVariable, AppContext.BaseDirectory).Path,
            [
                "run", "--quint", HangingRun.CreateQuint(Path.GetDirectoryName(file)!, file), "--spec", "s.qnt",
                "--main", "m", "--driver-cmd", "none", "--json",
            ],
            cancellation.Token);
        var quint = await HangingRun.Read(file);
        Assert.True(Directory.Exists(quint.Traces));

        await cancellation.CancelAsync();

        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => run);
        await quint.AssertEnded();
    }

    [Fact]
    public async Task Cancellation_stops_quint_and_a_process_without_a_parent()
    {
        Assert.SkipWhen(OperatingSystem.IsWindows(), "the stand-in for Quint is a shell script");
        using var directory = new TemporaryDirectory();
        var file = directory.File("ids");
        var quint = directory.File("quint");
        await File.WriteAllTextAsync(
            quint,
            $"""
            #!/bin/sh
            if [ "$1" = --version ]; then echo 0.35.0; exit; fi
            cd "$(dirname "$0")"
            orphan=$(sleep 600 > /dev/null 2>&1 & echo $!)
            echo "$$ $orphan" > new && mv new ids
            exec sleep 600
            """,
            TestContext.Current.CancellationToken);
        if (!OperatingSystem.IsWindows())
        {
            File.SetUnixFileMode(quint, UnixFileMode.UserRead | UnixFileMode.UserWrite | UnixFileMode.UserExecute);
        }

        using var cancellation = new CancellationTokenSource();
        var run = CoreProcess.Run(
            CoreLocator.Find(null, Environment.GetEnvironmentVariable, AppContext.BaseDirectory).Path,
            ["run", "--quint", quint, "--spec", "s.qnt", "--main", "m", "--driver-cmd", "none", "--json"],
            cancellation.Token);
        await WaitUntil(() => File.Exists(file));
        var ids = (await File.ReadAllTextAsync(file, TestContext.Current.CancellationToken)).Split(' ').Select(int.Parse).ToArray();
        Assert.Equal(2, ids.Length);
        Assert.All(ids, id => Assert.True(IsRunning(id)));

        await cancellation.CancelAsync();

        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => run);
        await WaitUntil(() => !ids.Any(IsRunning));
    }

    [Fact]
    public async Task Missing_quint_fails_a_run()
    {
        var error = await Assert.ThrowsAsync<ReplayFailedException>(() => QuintReplay.RunAsync(
            DriverCommand.For<CounterDriver>("counter"),
            "conformance/counter.qnt",
            "counter",
            new RunOptions { QuintPath = "no-such-quint" }));
        Assert.Contains("no-such-quint", error.Message);
    }

    // Needs the pinned Quint on PATH. CI starts this test on its own, after the tests that prove that the others
    // do not need Quint.
    [Fact(Explicit = true)]
    public async Task Run_replays_new_traces()
    {
        var options = new RunOptions
        {
            Seed = "0x51ab",
            MaxSamples = 10,
            MaxSteps = 10,
            TraceCount = 3,
            QuintPath = OperatingSystem.IsWindows() ? "quint.cmd" : null,
        };
        var report = await QuintReplay.RunAsync(
            DriverCommand.For<CounterDriver>("counter"), "conformance/counter.qnt", "counter", options);
        Assert.Equal(3, report.Traces.Count);
        Assert.Equal("0x51ab", report.Seed);

        var error = await Assert.ThrowsAsync<ReplayFailedException>(() => QuintReplay.RunAsync(
            DriverCommand.For<CounterDriver>("counter", "--broken"), "conformance/counter.qnt", "counter", options));
        Assert.Equal("Divergence", error.Failure?.Kind);
        Assert.Equal("0x51ab", error.Seed);
    }

    private static bool IsRunning(int id)
    {
        try
        {
            using var process = Process.GetProcessById(id);
            return !process.HasExited;
        }
        catch (ArgumentException)
        {
            return false;
        }
    }

    private static async Task WaitUntil(Func<bool> condition)
    {
        var clock = Stopwatch.StartNew();
        while (!condition())
        {
            Assert.True(clock.Elapsed < TimeSpan.FromSeconds(20), "the condition did not become true");
            await Task.Delay(20, TestContext.Current.CancellationToken);
        }
    }

    private sealed class TemporaryDirectory : IDisposable
    {
        private readonly DirectoryInfo _directory = Directory.CreateTempSubdirectory("quint 'connector' ");

        public string File(string name) => Path.Combine(_directory.FullName, name);

        public void Dispose() => _directory.Delete(recursive: true);
    }
}
