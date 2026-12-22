using System.Globalization;
using Xunit;

namespace QuintConnector.Xunit;

/// <summary>Replays Quint traces against an implementation, from an xUnit test.</summary>
/// <remarks>
/// Each method returns only if the core exits with code 0 and reports a pass of at least one trace. Otherwise it
/// throws, and the test fails. When xUnit cancels the test, the core and the driver are stopped. A relative path
/// starts at the output directory of the test project.
/// </remarks>
public static class QuintReplay
{
    /// <summary>Replays committed traces. This does not need Quint.</summary>
    /// <param name="driver">The driver program.</param>
    /// <param name="traces">Files, or directories that contain <c>.itf.json</c> files.</param>
    /// <param name="options">Settings, if the defaults do not fit.</param>
    /// <exception cref="ReplayFailedException">The replay failed or could not take place.</exception>
    public static Task<ReplayReport> ReplayFileAsync(
        DriverCommand driver, IEnumerable<string> traces, ReplayOptions? options = null)
    {
        ArgumentNullException.ThrowIfNull(traces);
        var paths = traces.Select(trace => Existing(trace, "trace")).ToArray();
        return paths.Length > 0
            ? Replay("replay-file", paths.SelectMany(path => new[] { "--trace", path }), driver, options ?? new())
            : throw new ReplayFailedException("there is no trace to replay. Name at least one file or directory.");
    }

    /// <summary>Generates new traces with Quint and replays them. This needs the pinned version of Quint.</summary>
    /// <param name="driver">The driver program.</param>
    /// <param name="spec">The specification, a <c>.qnt</c> file.</param>
    /// <param name="main">The main module of the specification.</param>
    /// <param name="options">Settings, if the defaults do not fit.</param>
    /// <exception cref="ReplayFailedException">The replay failed or could not take place.</exception>
    public static Task<ReplayReport> RunAsync(DriverCommand driver, string spec, string main, RunOptions? options = null)
    {
        options ??= new();
        string[] arguments =
        [
            "--spec", Existing(spec, "specification"),
            "--main", main,
            .. Option("--max-samples", options.MaxSamples),
            .. Option("--max-steps", options.MaxSteps),
            .. Option("--n-traces", options.TraceCount),
            .. Option("--quint", options.QuintPath),
        ];
        return Replay("run", arguments, driver, options);
    }

    private static async Task<ReplayReport> Replay(
        string subcommand, IEnumerable<string> arguments, DriverCommand driver, ReplayOptions options)
    {
        ArgumentNullException.ThrowIfNull(driver);
        var program = CoreLocator.Find(options.CliPath, Environment.GetEnvironmentVariable, AppContext.BaseDirectory);
        string[] command =
        [
            subcommand,
            .. arguments,
            "--driver-cmd", driver.ToString(),
            "--json",
            .. Option("--seed", options.Seed),
            .. Option("--init-timeout-ms", Milliseconds(options.InitTimeout)),
            .. Option("--step-timeout-ms", Milliseconds(options.StepTimeout)),
            .. options.RestartPerTrace ? ["--restart-per-trace"] : Array.Empty<string>(),
        ];
        var test = TestContext.Current;
        await CoreVersion.Require(program, test.CancellationToken);
        // The driver inherits the standard error of the core, so this includes its log.
        return ReportReader.Read(await CoreProcess.Run(program.Path, command, test.CancellationToken, Show));

        void Show(string log)
        {
            try
            {
                test.TestOutputHelper?.Write(log);
            }
            catch (InvalidOperationException)
            {
                // The test has ended without its replay.
            }
        }
    }

    private static string Existing(string path, string what)
    {
        var fullPath = Path.GetFullPath(path, AppContext.BaseDirectory);
        return Path.Exists(fullPath)
            ? fullPath
            : throw new ReplayFailedException(
                $"the {what} {fullPath} does not exist. A relative path starts at the output directory of the test "
                + "project. Copy the file there with CopyToOutputDirectory, or use an absolute path.");
    }

    private static string[] Option(string name, object? value) =>
        value is null ? [] : [name, Convert.ToString(value, CultureInfo.InvariantCulture)!];

    private static long? Milliseconds(TimeSpan? limit) =>
        limit is null ? null : (long)Math.Ceiling(limit.Value.TotalMilliseconds);
}
