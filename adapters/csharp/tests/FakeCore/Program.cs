using System.Reflection;

// Stands in for quint-connector and gives answers that the real one never gives. The driver command names the answer.
const string pass = """{"outcome": "pass", "traces": [{"trace_index": 0, "steps_checked": 1}]}""";
const string fail = """{"outcome": "fail", "failure": {"kind": "DriverError", "reason": "a reason"}}""";

if (args is ["--version"])
{
    // All projects here have the version of the library.
    var version = typeof(Program).Assembly.GetCustomAttribute<AssemblyInformationalVersionAttribute>()!;
    Console.WriteLine($"quint-connector {version.InformationalVersion.Split('+')[0]} (Quint 0.0.0)");
    return 0;
}

var (output, exitCode) = args[Array.IndexOf(args, "--driver-cmd") + 1].Trim('"') switch
{
    "pass" => (pass, 0),
    "pass-with-exit-code-1" => (pass, 1),
    "fail-with-exit-code-0" => (fail, 0),
    "pass-without-traces" => ("""{"outcome": "pass", "traces": []}""", 0),
    "divergence-without-values" => ("""{"outcome": "fail", "failure": {"kind": "Divergence", "field": "count"}}""", 1),
    "no-output" => ("", 0),
    "not-json" => ("pass", 0),
    "two-reports" => (pass + pass, 0),
    "unknown-outcome" => ("""{"outcome": "skipped", "traces": []}""", 0),
    // As deep as the protocol allows: the report and the failure are two of the 127 levels.
    "deep-divergence" => ($$$"""{"outcome": "fail", "failure": {"kind": "Divergence", "field": "count", "expected": {{{new string('[', 125) + new string(']', 125)}}}, "actual": true}}""", 1),
    "arguments" => ("", 1),
    "much-output" => (new string(' ', 1_000_000) + pass, 0),
    var other => throw new ArgumentException(other),
};

Console.Error.WriteLine(string.Join('\n', args));
if (output.Length > 1_000_000)
{
    Console.Error.Write(new string('e', 1_000_000));
}

Console.Write(output);
return exitCode;
