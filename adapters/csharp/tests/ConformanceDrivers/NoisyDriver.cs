using System.Diagnostics;
using QuintConnector;

namespace ConformanceDrivers;

/// <summary>An implementation that uses the standard streams, and that does not clean up.</summary>
internal sealed class NoisyDriver : IDriver
{
    public static readonly DriverConfig Config = new(["inputBytes"], ["WriteToStdout", "LeaveWorkRunning"]);

    private int _inputBytes;

    public void Step(string action, Picks picks)
    {
        switch (action)
        {
            case "WriteToStdout":
                Console.WriteLine("noise from Console");
                using (var output = Console.OpenStandardOutput())
                {
                    output.Write("noise from a stream\n"u8);
                }

                using (var input = Console.OpenStandardInput())
                {
                    _inputBytes += input.Read(new byte[1]);
                }

                // The child reads its standard input too. It must not take a request.
                using (var child = OperatingSystem.IsWindows()
                    ? Process.Start("cmd.exe", "/c findstr x & echo noise from a child")
                    : Process.Start("/bin/sh", ["-c", "cat; echo noise from a child"]))
                {
                    child.WaitForExit();
                }

                break;
            case "LeaveWorkRunning":
                new Thread(() => Thread.Sleep(Timeout.Infinite)).Start();
                using (OperatingSystem.IsWindows()
                    ? Process.Start("ping.exe", "-n 60 127.0.0.1")
                    : Process.Start("/bin/sleep", "60"))
                {
                }

                break;
            default:
                throw new ArgumentException($"no handler for the action '{action}'");
        }
    }

    public QuintRecord Project() => new(("inputBytes", _inputBytes));
}
