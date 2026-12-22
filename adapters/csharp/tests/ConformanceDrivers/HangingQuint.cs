namespace ConformanceDrivers;

/// <summary>Stands in for Quint. It starts a trace, and never ends.</summary>
internal static class HangingQuint
{
    /// <summary>
    /// Writes the process ID and the directory of the traces to a file, in two lines, and then waits without end.
    /// </summary>
    public static void Run(string file, string[] arguments)
    {
        if (arguments is ["--version"])
        {
            Console.WriteLine("0.35.0");
            return;
        }

        var trace = arguments[Array.IndexOf(arguments, "--out-itf") + 1].Replace("{seq}", "0");
        // The file stays open, because Windows does not remove an open file.
        using var open = File.Create(trace);
        File.WriteAllText(file + ".part", $"{Environment.ProcessId}\n{Path.GetDirectoryName(trace)}");
        File.Move(file + ".part", file);
        Thread.Sleep(Timeout.Infinite);
    }
}
