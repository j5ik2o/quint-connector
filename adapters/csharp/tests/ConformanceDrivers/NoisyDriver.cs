using System.Diagnostics;
using System.Runtime.InteropServices;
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

                var noise = "noise from native code\n"u8.ToArray();
                if (OperatingSystem.IsWindows())
                {
                    _ = _write(1, noise, noise.Length);
                    _inputBytes += _read(0, new byte[1], 1);
                }
                else
                {
                    _ = write(1, noise, noise.Length);
                    _inputBytes += (int)read(0, new byte[1], 1);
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
                StartSleep().Dispose();

                break;
            default:
                throw new ArgumentException($"no handler for the action '{action}'");
        }
    }

    /// <summary>Starts a child process that runs for a minute.</summary>
    public static Process StartSleep() => OperatingSystem.IsWindows()
        ? Process.Start("ping.exe", "-n 60 127.0.0.1")
        : Process.Start("/bin/sleep", "60");

    public QuintRecord Project() => new(("inputBytes", _inputBytes));

    [DllImport("libc")]
    private static extern nint write(int descriptor, byte[] buffer, nint count);

    [DllImport("libc")]
    private static extern nint read(int descriptor, byte[] buffer, nint count);

    [DllImport("ucrtbase", CallingConvention = CallingConvention.Cdecl)]
    private static extern int _write(int descriptor, byte[] buffer, int count);

    [DllImport("ucrtbase", CallingConvention = CallingConvention.Cdecl)]
    private static extern int _read(int descriptor, byte[] buffer, int count);
}
