namespace QuintConnector.Tests;

/// <summary>The exchanges of <c>spec/sidecar-protocol.md</c> §8 and of the conformance suites, with real processes.</summary>
public class DriverProcessTests
{
    private const string Hello = """{"op": "hello", "protocol_version": 1}""";
    private const string Shutdown = """{"op": "shutdown"}""";
    private const string Ok = """{"ok": true}""";

    private static readonly (string, string) s_counterHello = (Hello,
        """{"ok": true, "protocol_version": 1, "compare_fields": ["count"], "known_actions": ["Increment", "Decrement"]}""");

    private static readonly (string, string) s_counterInit = (
        """{"op": "init", "trace_index": 0, "picks": {"amount": {"tag": "None", "value": {"#tup": []}}}}""",
        Count(0));

    [Fact]
    public async Task Counter_answers_the_exchange_of_a_pass()
    {
        using var driver = DriverProcess.Start("counter");
        await driver.Exchange(
            s_counterHello,
            s_counterInit,
            (CounterStep(1, "Decrement", 2), Count(-2)),
            (Shutdown, Ok));
        Assert.Equal(0, await driver.End());
    }

    [Theory]
    [InlineData(false, 0)]
    [InlineData(true, 1)]
    public async Task Broken_counter_differs_at_the_first_increment(bool broken, int countAfterIncrement)
    {
        using var driver = DriverProcess.Start(broken ? ["counter", "--broken"] : ["counter"]);
        await driver.Exchange(
            s_counterHello,
            s_counterInit,
            (CounterStep(1, "Decrement", 2), Count(-2)),
            (CounterStep(2, "Decrement", 1), Count(-3)),
            (CounterStep(3, "Increment", 3), Count(countAfterIncrement)),
            (Shutdown, Ok));
        Assert.Equal(0, await driver.End());
    }

    [Fact]
    public async Task Driver_error_is_reported_and_shutdown_still_succeeds()
    {
        using var driver = DriverProcess.Start("limited");
        await driver.Exchange(
            s_counterHello,
            s_counterInit,
            (CounterStep(1, "Decrement", 2), """{"ok": false, "error": "the counter must not be negative"}"""),
            (Shutdown, Ok));
        Assert.Equal(0, await driver.End());
        await driver.ExpectError("LimitedCounter.Decrement");
    }

    [Theory]
    [InlineData(false, "-9223372036854775809")]
    [InlineData(true, "0")]
    public async Task Values_handles_every_type_and_starts_again_with_each_trace(bool broken, string firstNumber)
    {
        const string noPick = """{"tag": "None", "value": {"#tup": []}}""";
        const string init = """{"op": "init", "trace_index": 0, "picks": {"firstNumber": {"tag": "Some", "value": {"#bigint": "-9223372036854775809"}}, "newFlag": {"tag": "None", "value": {"#tup": []}}}}""";
        var state = new Dictionary<string, string>
        {
            ["number"] = $$$$$"""{"#bigint": "{{{{{firstNumber}}}}}"}""",
            ["flag"] = "false",
            ["text"] = "\"\"",
            ["pair"] = """{"#tup": ["", {"#bigint": "0"}]}""",
            ["members"] = """{"#set": []}""",
            ["labels"] = """{"#map": []}""",
            ["profile"] = """{"name": "", "active": false}""",
            ["shape"] = """{"tag": "Empty", "value": {"#tup": []}}""",
            ["rows"] = "[]",
        };
        var initialState = Reply();
        var step = 0;

        using var driver = DriverProcess.Start(broken ? ["values", "--broken"] : ["values"]);
        await driver.Exchange(
            (Hello, """{"ok": true, "protocol_version": 1, "compare_fields": ["number", "flag", "text", "pair", "members", "labels", "profile", "shape", "rows"], "known_actions": ["SetNumber", "SetFlag", "SetText", "SwapPair", "AddMembers", "MergeLabels", "InvertProfile", "RotateShape", "AppendRows"]}"""),
            (init, initialState));
        await Step("SetNumber", "newNumber", """{"#bigint": "1000000000000000000000000000000"}""", "number");
        await Step("SetFlag", "newFlag", "true", "flag");
        await Step("SetText", "newText", "\"a\\b\\\"\\n日本 😀\"", "text");
        await Step("SwapPair", "newPair", """{"#tup": [{"#bigint": "-2"}, "two"]}""", "pair", """{"#tup": ["two", {"#bigint": "-2"}]}""");
        await Step("AddMembers", "newMembers", """{"#set": [{"#bigint": "1"}, {"#bigint": "2"}]}""", "members");
        await Step("AddMembers", "newMembers", """{"#set": [{"#bigint": "2"}, {"#bigint": "3"}]}""", "members", """{"#set": [{"#bigint": "1"}, {"#bigint": "2"}, {"#bigint": "3"}]}""");
        await Step("MergeLabels", "newLabels", """{"#map": [[{"#bigint": "1"}, "a"], [{"#bigint": "2"}, "b"]]}""", "labels");
        await Step("MergeLabels", "newLabels", """{"#map": [[{"#bigint": "2"}, "c"]]}""", "labels", """{"#map": [[{"#bigint": "1"}, "a"], [{"#bigint": "2"}, "c"]]}""");
        await Step("InvertProfile", "newProfile", """{"name": "bob", "active": false}""", "profile", """{"name": "bob", "active": true}""");
        await Step("RotateShape", "newShape", """{"tag": "Circle", "value": {"#bigint": "3"}}""", "shape");
        await Step("RotateShape", "newShape", """{"tag": "Rect", "value": {"width": {"#bigint": "1"}, "height": {"#bigint": "2"}}}""", "shape", """{"tag": "Rect", "value": {"width": {"#bigint": "2"}, "height": {"#bigint": "1"}}}""");
        await Step("AppendRows", "newRows", """[[{"#bigint": "2"}, {"#bigint": "1"}], []]""", "rows");
        await Step("AppendRows", "newRows", "[[]]", "rows", """[[{"#bigint": "2"}, {"#bigint": "1"}], [], []]""");
        await driver.Exchange(
            (init.Replace("\"trace_index\": 0", "\"trace_index\": 1", StringComparison.Ordinal), initialState),
            (Shutdown, Ok));
        Assert.Equal(0, await driver.End());

        async Task Step(string action, string pick, string value, string field, string? result = null)
        {
            state[field] = result ?? value;
            await driver.Exchange((
                $$$$$"""{"op": "step", "trace_index": 0, "step_index": {{{{{++step}}}}}, "action": "{{{{{action}}}}}", "picks": {"firstNumber": {{{{{noPick}}}}}, "{{{{{pick}}}}}": {"tag": "Some", "value": {{{{{value}}}}}}}}""",
                Reply()));
        }

        string Reply() =>
            "{\"ok\": true, \"state\": {" + string.Join(", ", state.Select(field => $"\"{field.Key}\": {field.Value}")) + "}}";
    }

    [Fact]
    public async Task Standard_streams_belong_to_the_protocol()
    {
        using var driver = DriverProcess.Start("noisy");
        const string state = """{"ok": true, "state": {"inputBytes": {"#bigint": "0"}}}""";
        await driver.Exchange(
            (Hello, """{"ok": true, "protocol_version": 1, "compare_fields": ["inputBytes"], "known_actions": ["WriteToStdout", "LeaveWorkRunning"]}"""),
            ("""{"op": "init", "trace_index": 0, "picks": {}}""", state),
            ("""{"op": "step", "trace_index": 0, "step_index": 1, "action": "WriteToStdout", "picks": {}}""", state),
            (Shutdown, Ok));
        Assert.Equal(0, await driver.End());
        await driver.ExpectError("noise from Console");
        await driver.ExpectError("noise from a stream");
        await driver.ExpectError("noise from native code");
        await driver.ExpectError("noise from a child");
    }

    [Fact]
    public async Task Work_that_the_implementation_leaves_running_does_not_delay_the_exit()
    {
        using var driver = DriverProcess.Start("noisy");
        await driver.Send(Hello);
        await driver.Send("""{"op": "init", "trace_index": 0, "picks": {}}""");
        await driver.Send("""{"op": "step", "trace_index": 0, "step_index": 1, "action": "LeaveWorkRunning", "picks": {}}""");
        JsonAssert.Equal(Ok, await driver.Send(Shutdown));
        Assert.Equal(0, await driver.End());
    }

    [Fact]
    public async Task End_of_input_without_shutdown_is_a_failure()
    {
        using var driver = DriverProcess.Start("counter");
        await driver.Exchange(s_counterHello, s_counterInit);
        Assert.NotEqual(0, await driver.End());
    }

    private static string CounterStep(int index, string action, int amount) =>
        $$$$$"""{"op": "step", "trace_index": 0, "step_index": {{{{{index}}}}}, "action": "{{{{{action}}}}}", "picks": {"amount": {"tag": "Some", "value": {"#bigint": "{{{{{amount}}}}}"}}}}""";

    private static string Count(int count) => $$$$$"""{"ok": true, "state": {"count": {"#bigint": "{{{{{count}}}}}"}}}""";
}
