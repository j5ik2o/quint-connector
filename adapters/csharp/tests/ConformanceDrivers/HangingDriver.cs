using QuintConnector;

namespace ConformanceDrivers;

/// <summary>A driver that never answers <c>init</c>, with a child process.</summary>
internal static class HangingDriver
{
    /// <summary>Writes the identifiers of both processes to a file, and then waits without end.</summary>
    public static IDriver Init(string processIds)
    {
        using var child = NoisyDriver.StartSleep();
        File.WriteAllText(processIds + ".part", $"{Environment.ProcessId} {child.Id}");
        File.Move(processIds + ".part", processIds);
        Console.Error.WriteLine("the driver hangs");
        Thread.Sleep(Timeout.Infinite);
        throw new InvalidOperationException("not reached");
    }
}
