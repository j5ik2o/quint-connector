namespace QuintConnector.Xunit;

/// <summary>Settings of a replay. A setting that is <c>null</c> keeps the default of the core.</summary>
/// <remarks>A relative path starts at the output directory of the test project.</remarks>
public record ReplayOptions
{
    /// <summary>
    /// The <c>quint-connector</c> program. Without it, the environment variable <c>QUINT_CONNECTOR_CLI</c> decides,
    /// then the package <c>QuintConnector.Cli</c>, and then <c>PATH</c>. Its version must be the version of this
    /// library.
    /// </summary>
    public string? CliPath { get; init; }

    /// <summary>
    /// The seed, for example <c>0x51ab</c>. <c>run</c> generates the traces from it. <c>replay-file</c> only shows
    /// it in the report.
    /// </summary>
    public string? Seed { get; init; }

    /// <summary>The limit for the start of the driver, and for each <c>init</c>.</summary>
    public TimeSpan? InitTimeout { get; init; }

    /// <summary>The limit for each step, and for the end of the driver.</summary>
    public TimeSpan? StepTimeout { get; init; }

    /// <summary>Starts a new driver process for each trace.</summary>
    public bool RestartPerTrace { get; init; }
}

/// <summary>Settings of a replay of newly generated traces.</summary>
public sealed record RunOptions : ReplayOptions
{
    /// <summary>How many runs Quint simulates.</summary>
    public int? MaxSamples { get; init; }

    /// <summary>The largest number of steps in a trace.</summary>
    public int? MaxSteps { get; init; }

    /// <summary>How many traces Quint writes.</summary>
    public int? TraceCount { get; init; }

    /// <summary>The <c>quint</c> program: a path, or a name on <c>PATH</c>.</summary>
    public string? QuintPath { get; init; }
}
