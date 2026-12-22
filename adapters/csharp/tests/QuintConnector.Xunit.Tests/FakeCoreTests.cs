namespace QuintConnector.Xunit.Tests;

/// <summary>What the helper does when the core is missing or gives an answer that it must not trust.</summary>
public class FakeCoreTests
{
    private const string Trace = "conformance/counter_0.itf.json";

    private static readonly string s_program = Path.Combine(
        AppContext.BaseDirectory, OperatingSystem.IsWindows() ? "FakeCore.exe" : "FakeCore");

    [Theory]
    [InlineData("pass-with-exit-code-1")]
    [InlineData("fail-with-exit-code-0")]
    [InlineData("pass-without-traces")]
    [InlineData("divergence-without-values")]
    [InlineData("no-output")]
    [InlineData("not-json")]
    [InlineData("two-reports")]
    [InlineData("unknown-outcome")]
    public async Task Report_that_proves_nothing_is_a_failure(string answer)
    {
        var error = await Assert.ThrowsAsync<ReplayFailedException>(() => Replay(answer));
        Assert.Null(error.Failure);
        Assert.Contains("cannot read the report of quint-connector", error.Message);
        Assert.Contains("--driver-cmd", error.Message);
    }

    [Fact]
    public async Task Much_output_on_both_streams_does_not_block()
    {
        var report = await Replay("much-output");
        Assert.Single(report.Traces);
    }

    [Fact]
    public async Task Deeply_nested_value_in_the_report_is_read()
    {
        var error = await Assert.ThrowsAsync<ReplayFailedException>(() => Replay("deep-divergence"));
        Assert.Equal("Divergence", error.Failure?.Kind);
    }

    [Fact]
    public async Task Options_become_arguments()
    {
        var error = await Assert.ThrowsAsync<ReplayFailedException>(() => QuintReplay.RunAsync(
            new DriverCommand("arguments"),
            Trace,
            "main",
            new RunOptions
            {
                CliPath = s_program,
                Seed = "0x1",
                InitTimeout = TimeSpan.FromSeconds(1),
                StepTimeout = TimeSpan.FromMilliseconds(1.5),
                RestartPerTrace = true,
                MaxSamples = 2,
                MaxSteps = 3,
                TraceCount = 4,
                QuintPath = "q",
            }));
        Assert.Contains("before it could replay a trace", error.Message);
        Assert.Equal(
            "run --spec " + Path.GetFullPath(Trace, AppContext.BaseDirectory)
            + " --main main --max-samples 2 --max-steps 3 --n-traces 4 --quint q --driver-cmd \"arguments\" --json"
            + " --seed 0x1 --init-timeout-ms 1000 --step-timeout-ms 2 --restart-per-trace",
            string.Join(' ', error.Message.Split('\n', StringSplitOptions.TrimEntries | StringSplitOptions.RemoveEmptyEntries)[1..]));
    }

    [Fact]
    public async Task Missing_traces_are_a_failure()
    {
        var none = await Assert.ThrowsAsync<ReplayFailedException>(() => QuintReplay.ReplayFileAsync(new DriverCommand("pass"), []));
        Assert.Contains("no trace to replay", none.Message);
        var missing = await Assert.ThrowsAsync<ReplayFailedException>(
            () => QuintReplay.ReplayFileAsync(new DriverCommand("pass"), [Trace, "missing.itf.json"]));
        Assert.Contains("missing.itf.json does not exist", missing.Message);
        Assert.Contains("CopyToOutputDirectory", missing.Message);
    }

    [Fact]
    public void Core_is_found_by_the_setting_then_the_variable_then_PATH()
    {
        var directory = Directory.CreateTempSubdirectory();
        try
        {
            var onPath = Path.Combine(directory.FullName, OperatingSystem.IsWindows() ? "quint-connector.exe" : "quint-connector");
            File.WriteAllText(onPath, "");
            var environment = new Dictionary<string, string?>
            {
                ["PATH"] = $"{directory.FullName}-missing{Path.PathSeparator}{directory.FullName}",
            };
            string Find(string? setting) => CoreLocator.Find(setting, environment.GetValueOrDefault);

            Assert.Equal(onPath, Find(null));
            environment["QUINT_CONNECTOR_CLI"] = s_program;
            Assert.Equal(s_program, Find(null));
            Assert.Equal(onPath, Find(onPath));

            environment.Remove("QUINT_CONNECTOR_CLI");
            environment["PATH"] = Path.GetRelativePath(Environment.CurrentDirectory, directory.FullName);
            Assert.True(Path.IsPathFullyQualified(Find(null)));

            // A wrong setting does not fall back.
            Assert.Contains("ReplayOptions.CliPath", Assert.Throws<ReplayFailedException>(() => Find("missing")).Message);
            environment["QUINT_CONNECTOR_CLI"] = "missing";
            Assert.Contains("QUINT_CONNECTOR_CLI names", Assert.Throws<ReplayFailedException>(() => Find(null)).Message);

            environment.Clear();
            Assert.Contains("cargo install", Assert.Throws<ReplayFailedException>(() => Find(null)).Message);
        }
        finally
        {
            directory.Delete(recursive: true);
        }
    }

    [Fact]
    public void Driver_must_be_a_program_of_its_own()
    {
        Assert.Contains("console project", Assert.Throws<ArgumentException>(() => DriverCommand.For<FakeCoreTests>()).Message);
        Assert.Contains("console project", Assert.Throws<ArgumentException>(() => DriverCommand.For<IDriver>()).Message);
    }

    [Fact]
    public void Driver_command_quotes_every_argument() =>
        Assert.Equal(
            """
            "C:\a b\x.exe" "" "it's" "say "'"'"hi"'"'"" "$HOME"
            """,
            new DriverCommand(@"C:\a b\x.exe", "", "it's", "say \"hi\"", "$HOME").ToString());

    private static Task<ReplayReport> Replay(string answer) =>
        QuintReplay.ReplayFileAsync(new DriverCommand(answer), [Trace], new ReplayOptions { CliPath = s_program });
}
