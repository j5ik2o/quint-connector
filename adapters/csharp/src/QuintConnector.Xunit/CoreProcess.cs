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

    /// <summary>Runs the program to its end. <c>log</c> gets the text of standard error as soon as it comes.</summary>
    public static async Task<CoreResult> Run(
        string program, IEnumerable<string> arguments, CancellationToken cancellation, Action<string>? log = null)
    {
        cancellation.ThrowIfCancellationRequested();
        using var process = await EndOfThisProcess.Start(() => Start(program, arguments));
        try
        {
            return await ReadToItsEnd(process, cancellation, log);
        }
        finally
        {
            EndOfThisProcess.Forget(process);
        }
    }

    private static async Task<CoreResult> ReadToItsEnd(
        Process process, CancellationToken cancellation, Action<string>? log)
    {
        using var reading = new CancellationTokenSource();
        var output = ReadToEnd(process.StandardOutput, null, reading.Token);
        var errors = ReadToEnd(process.StandardError, log, reading.Token);

        // The callback runs inside Cancel(), so the processes end even if the test runner ends right after it.
        using (cancellation.Register(() => Stop(process)))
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

    private static Process Start(string program, IEnumerable<string> arguments)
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

    private static async Task<string> ReadToEnd(StreamReader reader, Action<string>? log, CancellationToken cancellation)
    {
        var text = new StringBuilder();
        var buffer = new char[4096];
        try
        {
            while (await reader.ReadAsync(buffer, cancellation) is > 0 and var count)
            {
                text.Append(buffer, 0, count);
                log?.Invoke(new string(buffer, 0, count));
            }
        }
        catch (OperationCanceledException)
        {
            // The text so far is complete. See the caller.
        }

        return text.ToString();
    }

    private static void Stop(Process process)
    {
        // SIGTERM lets the core kill the whole process groups of Quint and of the driver, which include processes
        // that lost their parent. Windows has no such signal.
        if (!OperatingSystem.IsWindows())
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
            RemoveTracesOf(process.Id);
        }
    }

    /// <summary>
    /// Removes the traces that Quint was generating for a core that was just killed. The core names their directory
    /// after its process ID.
    /// </summary>
    private static void RemoveTracesOf(int core)
    {
        try
        {
            // All at once, because Windows can give the ID to another process later. GetTempPath looks at TMP first,
            // like the core.
            foreach (var directory in Directory.GetDirectories(Path.GetTempPath(), $"quint-connector-{core}-*"))
            {
                Remove(directory);
            }
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException)
        {
            Console.Error.WriteLine($"quint-connector: cannot remove the generated traces: {e.Message}");
        }
    }

    /// <summary>
    /// Tries again for 2 seconds, because Windows can need a moment to close the files of a killed process.
    /// </summary>
    private static void Remove(string directory)
    {
        for (var attempt = 1; ; attempt++)
        {
            try
            {
                Directory.Delete(directory, recursive: true);
                return;
            }
            catch (DirectoryNotFoundException)
            {
                return;
            }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException && attempt < 20)
            {
                Thread.Sleep(100);
            }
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

    /// <summary>
    /// Stops the programs when this process ends before their replays. xUnit cancels a test only on Ctrl+C and on a
    /// time limit.
    /// </summary>
    private static class EndOfThisProcess
    {
        private static readonly HashSet<Process> s_running = [];
        private static Task s_end = Task.CompletedTask;

        // .NET leaves a signal alone that the process was started to ignore, for example with `nohup`.
        private static readonly PosixSignalRegistration[] s_registrations =
        [
            PosixSignalRegistration.Create(PosixSignal.SIGTERM, _ => StopAll(Task.Delay(s_grace))),
            PosixSignalRegistration.Create(PosixSignal.SIGHUP, _ => StopAll(Task.Delay(s_grace))),
        ];

        // Nothing starts after this event, however long the other handlers take.
        static EndOfThisProcess() =>
            AppDomain.CurrentDomain.ProcessExit += (_, _) => StopAll(new TaskCompletionSource().Task);

        /// <summary>
        /// Starts a program that the end stops. A replay can come here after the end began. It then waits, so that
        /// it goes on only if the code under test handled the signal and this process lives.
        /// </summary>
        public static async Task<Process> Start(Func<Process> start)
        {
            while (true)
            {
                Task end;
                lock (s_running)
                {
                    end = s_end;
                    if (end.IsCompleted)
                    {
                        var process = start();
                        s_running.Add(process);
                        return process;
                    }
                }

                await end;
            }
        }

        public static void Forget(Process process)
        {
            lock (s_running)
            {
                s_running.Remove(process);
            }
        }

        private static void StopAll(Task end)
        {
            lock (s_running)
            {
                s_end = end;
                foreach (var process in s_running)
                {
                    Stop(process);
                }
            }
        }
    }
}
