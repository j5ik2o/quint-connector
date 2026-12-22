using System.Diagnostics;
using System.Text;

namespace QuintConnector.Tests;

/// <summary>Plays the core against a driver in a child process, on the raw bytes of the pipes.</summary>
internal sealed class DriverProcess : IDisposable
{
    private static readonly TimeSpan s_timeout = TimeSpan.FromSeconds(30);

    private readonly Process _process;
    private readonly StringBuilder _errors = new();

    private DriverProcess(string[] arguments)
    {
        var start = new ProcessStartInfo("dotnet", [Path.Combine(AppContext.BaseDirectory, "ConformanceDrivers.dll"), .. arguments])
        {
            RedirectStandardInput = true,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
        };
        _process = Process.Start(start)!;
        _process.ErrorDataReceived += (_, line) =>
        {
            lock (_errors)
            {
                _errors.AppendLine(line.Data);
            }
        };
        _process.BeginErrorReadLine();
    }

    public static DriverProcess Start(params string[] arguments) => new(arguments);

    private string Errors
    {
        get
        {
            lock (_errors)
            {
                return _errors.ToString();
            }
        }
    }

    /// <summary>Waits until the driver has written a text to standard error, which is read in the background.</summary>
    public async Task ExpectError(string text)
    {
        var waited = Stopwatch.StartNew();
        while (!Errors.Contains(text, StringComparison.Ordinal) && waited.Elapsed < s_timeout)
        {
            await Task.Delay(10);
        }

        Assert.Contains(text, Errors);
    }

    /// <summary>Sends each request after the reply to the one before it, and checks each reply.</summary>
    public async Task Exchange(params (string Request, string Reply)[] exchange)
    {
        foreach (var (request, reply) in exchange)
        {
            JsonAssert.Equal(reply, await Send(request));
        }
    }

    public async Task<string> Send(string request)
    {
        await _process.StandardInput.BaseStream.WriteAsync(Encoding.UTF8.GetBytes(request + "\n"));
        await _process.StandardInput.BaseStream.FlushAsync();
        return await ReadLine().WaitAsync(s_timeout);
    }

    /// <summary>Ends the requests, checks that the driver writes nothing more, and returns its exit code.</summary>
    public async Task<int> End()
    {
        _process.StandardInput.Close();
        var rest = new MemoryStream();
        await _process.StandardOutput.BaseStream.CopyToAsync(rest).WaitAsync(s_timeout);
        Assert.Empty(rest.ToArray());

        // WaitForExitAsync would also wait for the end of standard error, which a child of the driver can hold.
        Assert.True(_process.WaitForExit(s_timeout));
        return _process.ExitCode;
    }

    public void Dispose()
    {
        if (!_process.HasExited)
        {
            _process.Kill(entireProcessTree: true);
        }

        _process.Dispose();
    }

    private async Task<string> ReadLine()
    {
        var line = new List<byte>();
        var next = new byte[1];
        while (await _process.StandardOutput.BaseStream.ReadAsync(next) == 1)
        {
            if (next[0] == '\n')
            {
                return Encoding.UTF8.GetString([.. line]);
            }

            line.Add(next[0]);
        }

        throw new EndOfStreamException($"the driver ended its output: {Errors}");
    }
}
