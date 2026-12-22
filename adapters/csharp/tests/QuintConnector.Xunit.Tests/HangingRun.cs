using System.Diagnostics;
using ConformanceDrivers;

namespace QuintConnector.Xunit.Tests;

/// <summary>A run with a stand-in for Quint that generates a trace without end.</summary>
internal sealed record HangingRun(int Quint, string Traces)
{
    /// <summary>Creates the program that stands in for Quint. It writes to the file when it has started a trace.</summary>
    public static string CreateQuint(string directory, string file)
    {
        // The paths of the tests have no double quote, so the shells understand the command.
        var command = DriverCommand.For<CounterDriver>("hanging-quint", file).ToString();
        if (OperatingSystem.IsWindows())
        {
            var batch = Path.Combine(directory, "quint.cmd");
            File.WriteAllText(batch, $"@{command} %*\r\n");
            return batch;
        }

        var script = Path.Combine(directory, "quint");
        File.WriteAllText(script, $"#!/bin/sh\nexec {command} \"$@\"\n");
        File.SetUnixFileMode(script, UnixFileMode.UserRead | UnixFileMode.UserWrite | UnixFileMode.UserExecute);
        return script;
    }

    public static async Task<HangingRun> Read(string file)
    {
        await WaitUntil(() => File.Exists(file), "Quint did not start");
        var lines = await File.ReadAllLinesAsync(file, TestContext.Current.CancellationToken);
        return new HangingRun(int.Parse(lines[0]), lines[1]);
    }

    public async Task AssertEnded()
    {
        await WaitUntil(
            () =>
            {
                try
                {
                    using var process = Process.GetProcessById(Quint);
                    return process.HasExited;
                }
                catch (ArgumentException)
                {
                    return true;
                }
            },
            "Quint still runs");
        Assert.False(Directory.Exists(Traces), $"{Traces} stays");
    }

    private static async Task WaitUntil(Func<bool> condition, string message)
    {
        var clock = Stopwatch.StartNew();
        while (!condition())
        {
            Assert.True(clock.Elapsed < TimeSpan.FromSeconds(30), message);
            await Task.Delay(20, TestContext.Current.CancellationToken);
        }
    }
}
