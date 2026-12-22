using System.Text.Json;

namespace QuintConnector.Xunit;

/// <summary>Reads the <c>--json</c> report (<c>spec/sidecar-protocol.md</c> §5.2).</summary>
internal static class ReportReader
{
    /// <summary>Returns the report of a pass. Everything else is an exception.</summary>
    public static ReplayReport Read(CoreResult result)
    {
        if (result.ExitCode != 0 && string.IsNullOrWhiteSpace(result.Output))
        {
            throw new ReplayFailedException(
                $"quint-connector stopped before it could replay a trace (exit code {result.ExitCode}):\n{result.Errors}");
        }

        try
        {
            using var json = JsonDocument.Parse(
                result.Output, new JsonDocumentOptions { MaxDepth = ValueCodec.MaxDepth });
            var report = ValueCodec.ReadMembers(json.RootElement, "the report");
            var seed = OptionalString(report, "seed");
            switch (RequiredString(report, "outcome"), result.ExitCode)
            {
                case ("pass", 0):
                    var traces = report["traces"].EnumerateArray().Select(ReadTrace).ToArray();
                    return traces.Length > 0
                        ? new ReplayReport(seed, Array.AsReadOnly(traces))
                        : throw new QuintValueException("a pass without a trace");
                case ("fail", not 0):
                    throw new ReplayFailedException(ReadFailure(report["failure"]), seed);
                case var (outcome, exitCode):
                    throw new QuintValueException($"the outcome '{outcome}' does not go with the exit code {exitCode}");
            }
        }
        catch (Exception e) when (e is not ReplayFailedException)
        {
            throw new ReplayFailedException(
                $"cannot read the report of quint-connector (exit code {result.ExitCode}): {e.Message}\n"
                + "Check that the program is quint-connector, and that its version fits this library.\n"
                + $"Standard output:\n{result.Output}\nStandard error:\n{result.Errors}",
                e);
        }
    }

    private static ReplayedTrace ReadTrace(JsonElement json)
    {
        var trace = ValueCodec.ReadMembers(json, "a trace of the report");
        return new ReplayedTrace(trace["trace_index"].GetInt32(), trace["steps_checked"].GetInt32());
    }

    private static ReplayFailure ReadFailure(JsonElement json)
    {
        var failure = ValueCodec.ReadMembers(json, "the failure");
        var kind = RequiredString(failure, "kind");
        var diverged = kind == "Divergence";
        return new ReplayFailure
        {
            Kind = kind,
            TraceIndex = OptionalIndex(failure, "trace_index"),
            StepIndex = OptionalIndex(failure, "step_index"),
            Action = OptionalString(failure, "action"),
            Field = diverged ? RequiredString(failure, "field") : OptionalString(failure, "field"),
            Expected = diverged ? ValueCodec.Read(failure["expected"]) : null,
            Actual = diverged ? ValueCodec.Read(failure["actual"]) : null,
            MissingFrom = OptionalString(failure, "missing_from"),
            Reason = OptionalString(failure, "reason"),
        };
    }

    private static string RequiredString(Dictionary<string, JsonElement> members, string key) =>
        OptionalString(members, key) ?? throw new QuintValueException($"the report has no key '{key}'");

    private static string? OptionalString(Dictionary<string, JsonElement> members, string key) =>
        members.TryGetValue(key, out var value) ? ValueCodec.ReadString(value, key) : null;

    private static int? OptionalIndex(Dictionary<string, JsonElement> members, string key) =>
        members.TryGetValue(key, out var value) ? value.GetInt32() : null;
}
