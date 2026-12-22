using System.Diagnostics;
using ConformanceDrivers;

namespace QuintConnector.Xunit.Tests;

/// <summary>
/// What a replay leaves running when the test process ends before it. The first four tests run only in
/// the test processes that the others start.
/// </summary>
public class EndOfTheTestProcessTests
{
    /// <summary>The test process that a test starts has this variable. It names the file for the process IDs.</summary>
    private const string Variable = "QUINT_CONNECTOR_TEST_IDS";

    private const string Shell = "/bin/sh";

    public static bool IsStarted { get; } = Environment.GetEnvironmentVariable(Variable) is not null;

    [Fact(Skip = "another test starts this one", SkipUnless = nameof(IsStarted))]
    public Task Replay_that_hangs() => StartReplayThatHangs();

    [Fact(Skip = "another test starts this one", SkipUnless = nameof(IsStarted))]
    public async Task Test_that_does_not_wait_for_its_replay()
    {
        _ = StartReplayThatHangs();
        await TestProcess.ReadIds(Environment.GetEnvironmentVariable(Variable)!);
    }

    [Fact(Skip = "another test starts this one", SkipUnless = nameof(IsStarted))]
    public async Task Test_whose_process_starts_a_replay_during_a_long_end()
    {
        await QuintReplay.ReplayFileAsync(
            DriverCommand.For<CounterDriver>("counter"), ["conformance/counter_0.itf.json"]);
        AppDomain.CurrentDomain.ProcessExit += (_, _) =>
        {
            _ = StartReplayThatHangs();
            Thread.Sleep(5000);
        };
    }

    [Fact(Skip = "another test starts this one", SkipUnless = nameof(IsStarted))]
    public async Task Test_that_does_not_wait_for_its_run()
    {
        var file = Environment.GetEnvironmentVariable(Variable)!;
        _ = QuintReplay.RunAsync(
            DriverCommand.For<CounterDriver>("counter"),
            "conformance/counter.qnt",
            "counter",
            new RunOptions { QuintPath = HangingRun.CreateQuint(Path.GetDirectoryName(file)!, file) });
        await HangingRun.Read(file);
    }

    [Theory]
    [InlineData("TERM", 128 + 15)]
    [InlineData("HUP", 128 + 1)]
    public async Task Signal_stops_the_driver_and_still_ends_the_process(string signal, int exitCode)
    {
        Assert.SkipWhen(OperatingSystem.IsWindows(), "Windows has no signals");
        Assert.SkipWhen(signal == "HUP" && await IgnoresHangup(), "the test process ignores SIGHUP");
        using var test = new TestProcess(nameof(Replay_that_hangs));
        var ids = await test.ReadIds();

        await test.Send(signal);

        Assert.Equal(exitCode, await test.End());
        await WaitUntilEnded(ids);
    }

    [Fact]
    public async Task Ignored_signal_does_not_stop_the_replay()
    {
        Assert.SkipWhen(OperatingSystem.IsWindows(), "Windows has no signals");
        using var test = new TestProcess(nameof(Replay_that_hangs), ignoresHangup: true);
        var ids = await test.ReadIds();

        await test.Send("HUP");

        await Task.Delay(1000, TestContext.Current.CancellationToken);
        Assert.All(ids, id => Assert.True(IsRunning(id)));
        await test.Send("TERM");
        await WaitUntilEnded(ids);
    }

    [Fact]
    public async Task End_of_the_process_stops_the_driver()
    {
        using var test = new TestProcess(nameof(Test_that_does_not_wait_for_its_replay));
        var ids = await test.ReadIds();

        await test.End();

        await WaitUntilEnded(ids);
    }

    [Fact]
    public async Task End_of_the_process_stops_quint_and_leaves_no_trace()
    {
        using var test = new TestProcess(nameof(Test_that_does_not_wait_for_its_run));

        await test.End();

        await (await HangingRun.Read(test.File)).AssertEnded();
    }

    [Fact]
    public async Task No_replay_starts_during_the_end_of_the_process()
    {
        using var test = new TestProcess(nameof(Test_whose_process_starts_a_replay_during_a_long_end));

        await test.End();

        if (test.HasStartedTheDriver)
        {
            await WaitUntilEnded(await test.ReadIds());
        }
    }

    private static Task StartReplayThatHangs() => QuintReplay.ReplayFileAsync(
        DriverCommand.For<CounterDriver>("hanging", Environment.GetEnvironmentVariable(Variable)!),
        ["conformance/counter_0.itf.json"]);

    private static async Task<bool> IgnoresHangup()
    {
        using var shell = Process.Start(new ProcessStartInfo(Shell, ["-c", "kill -HUP $$; echo ignored"])
        {
            RedirectStandardOutput = true,
        })!;
        return (await shell.StandardOutput.ReadToEndAsync()).Length > 0;
    }

    private static async Task WaitUntilEnded(int[] ids)
    {
        var clock = Stopwatch.StartNew();
        while (ids.Any(IsRunning))
        {
            // The driver would run into the limit of 30 seconds for `init`.
            Assert.True(clock.Elapsed < TimeSpan.FromSeconds(10), "the driver or its child still runs");
            await Task.Delay(20, TestContext.Current.CancellationToken);
        }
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

    /// <summary>This test program again, for one test.</summary>
    private sealed class TestProcess : IDisposable
    {
        private readonly DirectoryInfo _directory = Directory.CreateTempSubdirectory();
        private readonly Process _process;

        public TestProcess(string method, bool ignoresHangup = false)
        {
            string[] command =
            [
                Path.ChangeExtension(typeof(TestProcess).Assembly.Location, OperatingSystem.IsWindows() ? "exe" : null),
                "-method", $"{typeof(EndOfTheTestProcessTests)}.{method}",
            ];
            if (ignoresHangup)
            {
                command = [Shell, "-c", "trap '' HUP; exec \"$0\" \"$@\"", .. command];
            }

            // The output is not redirected, because a driver that stays would hold the pipe open.
            _process = Process.Start(new ProcessStartInfo(command[0], command[1..])
            {
                Environment = { [Variable] = File },
            })!;
        }

        public string File => Path.Combine(_directory.FullName, "ids");

        public bool HasStartedTheDriver => System.IO.File.Exists(File);

        public Task<int[]> ReadIds() => ReadIds(File);

        /// <summary>The IDs of the driver and its child, when both run.</summary>
        public static async Task<int[]> ReadIds(string file)
        {
            var clock = Stopwatch.StartNew();
            while (!System.IO.File.Exists(file))
            {
                Assert.True(clock.Elapsed < TimeSpan.FromSeconds(30), "the driver did not start");
                await Task.Delay(20);
            }

            return (await System.IO.File.ReadAllTextAsync(file)).Split(' ').Select(int.Parse).ToArray();
        }

        public async Task Send(string signal)
        {
            using var kill = Process.Start("/bin/kill", [$"-{signal}", $"{_process.Id}"]);
            await kill.WaitForExitAsync();
        }

        public async Task<int> End()
        {
            await _process.WaitForExitAsync().WaitAsync(TimeSpan.FromSeconds(20));
            return _process.ExitCode;
        }

        public void Dispose()
        {
            if (!_process.HasExited)
            {
                _process.Kill(entireProcessTree: true);
            }

            _process.Dispose();
            _directory.Delete(recursive: true);
        }
    }
}
