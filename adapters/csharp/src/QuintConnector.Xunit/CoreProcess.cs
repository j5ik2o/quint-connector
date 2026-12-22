using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;

namespace QuintConnector.Xunit;

internal sealed record CoreResult(int ExitCode, string Output, string Errors);

/// <summary>Runs the <c>quint-connector</c> program.</summary>
internal static class CoreProcess
{
    private static readonly TimeSpan s_grace = TimeSpan.FromSeconds(2);

    public static async Task<CoreResult> Run(string program, IEnumerable<string> arguments, CancellationToken cancellation)
    {
        cancellation.ThrowIfCancellationRequested();
        var command = arguments.ToArray();
        using var process = Start(program, command);
        using var reading = new CancellationTokenSource();
        var output = ReadToEnd(process.StandardOutput, reading.Token);
        var errors = ReadToEnd(process.StandardError, reading.Token);

        // The callback runs inside Cancel(), so the processes end even if the test runner ends right after it.
        using (cancellation.Register(() => Stop(process, command[0])))
        {
            try
            {
                await process.WaitForExitAsync(cancellation);
            }
            catch (OperationCanceledException)
            {
                await WaitOrKill(process);
                throw;
            }
            finally
            {
                // The process has ended, so its output is complete. A process that the driver left behind on
                // purpose can still hold the pipes open.
                reading.CancelAfter(s_grace);
                await Task.WhenAll(output, errors);
            }
        }

        return new CoreResult(process.ExitCode, await output, await errors);
    }

    private static Process Start(string program, string[] arguments)
    {
        try
        {
            var process = Process.Start(new ProcessStartInfo(program, arguments)
            {
                WorkingDirectory = AppContext.BaseDirectory,
                RedirectStandardInput = true,
                RedirectStandardOutput = true,
                RedirectStandardError = true,
                StandardOutputEncoding = Encoding.UTF8,
                StandardErrorEncoding = Encoding.UTF8,
            })!;
            process.StandardInput.Close();
            return process;
        }
        catch (Win32Exception e)
        {
            throw new ReplayFailedException($"cannot start {program}: {e.Message}", e);
        }
    }

    private static async Task<string> ReadToEnd(StreamReader reader, CancellationToken cancellation)
    {
        var text = new StringBuilder();
        var buffer = new char[4096];
        try
        {
            while (await reader.ReadAsync(buffer, cancellation) is > 0 and var count)
            {
                text.Append(buffer, 0, count);
            }
        }
        catch (OperationCanceledException)
        {
            // The text so far is complete. See the caller.
        }

        return text.ToString();
    }

    private static void Stop(Process process, string subcommand)
    {
        // SIGTERM lets the core kill the whole process group of the driver, which includes processes that lost their
        // parent. The core does not stop Quint, so `run` needs the walk over the process tree.
        if (!OperatingSystem.IsWindows() && subcommand != "run")
        {
            const int sigTerm = 15;
            if (!process.HasExited)
            {
                _ = kill(process.Id, sigTerm);
            }
        }
        else
        {
            KillTree(process);
        }
    }

    private static void KillTree(Process process)
    {
        try
        {
            process.Kill(entireProcessTree: true);
        }
        catch (InvalidOperationException)
        {
            // The process ended in the meantime.
        }
    }

    private static async Task WaitOrKill(Process process)
    {
        try
        {
            await process.WaitForExitAsync().WaitAsync(s_grace);
        }
        catch (TimeoutException)
        {
            KillTree(process);
            await process.WaitForExitAsync().WaitAsync(s_grace);
        }
    }

    [DllImport("libc")]
    private static extern int kill(int process, int signal);
}
