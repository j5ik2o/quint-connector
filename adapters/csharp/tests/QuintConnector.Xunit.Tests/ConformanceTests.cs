using System.Text.Json;
using ConformanceDrivers;

namespace QuintConnector.Xunit.Tests;

/// <summary>Runs <c>spec/conformance</c> with the real core, and compares every result with <c>expected.json</c>.</summary>
public class ConformanceTests
{
    private static readonly Suite s_counter = new("conformance", CounterDriver.Config, DriverCommand.For<CounterDriver>);
    private static readonly Suite s_values = new("conformance/values", ValuesDriver.Config, DriverCommand.For<ValuesDriver>);

    public static TheoryData<string> SuiteNames => ["counter", "values"];

    public static TheoryData<string, int> Traces
    {
        get
        {
            var data = new TheoryData<string, int>();
            foreach (var name in new[] { "counter", "values" })
            {
                foreach (var index in Enumerable.Range(0, Load(name).Traces.Length))
                {
                    data.Add(name, index);
                }
            }

            return data;
        }
    }

    [Theory]
    [MemberData(nameof(SuiteNames))]
    public async Task Correct_driver_passes_every_trace(string name)
    {
        var suite = Load(name);
        Assert.Equal(suite.Strings("compare_fields"), suite.Config.CompareFields);
        Assert.Equal(suite.Strings("known_actions"), suite.Config.KnownActions);

        var report = await QuintReplay.ReplayFileAsync(suite.Driver(name), suite.Traces.Select(suite.File));

        Assert.Equal(
            suite.Traces.Select((trace, index) =>
                new ReplayedTrace(index, trace.GetProperty("correct").GetProperty("steps_checked").GetInt32())),
            report.Traces);
    }

    // A run stops at the first failure, so each trace needs a run of its own. Its trace_index is then 0.
    [Theory]
    [MemberData(nameof(Traces))]
    public async Task Broken_driver_fails_as_recorded(string name, int index)
    {
        var suite = Load(name);
        var expected = suite.Traces[index].GetProperty("broken");
        Assert.Equal(index, expected.GetProperty("trace_index").GetInt32());

        var error = await Assert.ThrowsAsync<ReplayFailedException>(
            () => QuintReplay.ReplayFileAsync(suite.Driver(name, "--broken"), [suite.File(suite.Traces[index])]));

        Assert.Equal(
            new ReplayFailure
            {
                Kind = expected.GetProperty("kind").GetString()!,
                TraceIndex = 0,
                StepIndex = expected.GetProperty("step_index").GetInt32(),
                Action = expected.GetProperty("action").GetString(),
                Field = expected.GetProperty("field").GetString(),
                Expected = ValueCodec.Read(expected.GetProperty("expected")),
                Actual = ValueCodec.Read(expected.GetProperty("actual")),
            },
            error.Failure);
    }

    private static Suite Load(string name) => name == "counter" ? s_counter : s_values;

    private sealed class Suite(string directory, DriverConfig config, Func<string[], DriverCommand> driver)
    {
        private readonly JsonElement _expected = JsonDocument.Parse(
            System.IO.File.ReadAllText(Path.Combine(AppContext.BaseDirectory, directory, "expected.json"))).RootElement;

        public DriverConfig Config => config;

        public JsonElement[] Traces => [.. _expected.GetProperty("traces").EnumerateArray()];

        public DriverCommand Driver(params string[] arguments) => driver(arguments);

        public string File(JsonElement trace) => $"{directory}/{trace.GetProperty("file").GetString()}";

        public IEnumerable<string?> Strings(string key) =>
            _expected.GetProperty(key).EnumerateArray().Select(item => item.GetString());
    }
}
