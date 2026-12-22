using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace QuintConnector.Tests;

/// <summary>What the library answers for requests, driver code, and values that are wrong.</summary>
public class RequestLoopTests
{
    private const string Hello = """{"op":"hello","protocol_version":1}""";
    private const string Shutdown = """{"op":"shutdown"}""";

    private static readonly DriverConfig s_config = new(["x"], ["Act"]);

    [Fact]
    public void Another_version_is_answered_with_the_version_of_the_library()
    {
        var (replies, exitCode) = Run(_ => new EchoDriver(), """{"op":"hello","protocol_version":2,"new_key":null}""", Init(), Shutdown);
        JsonAssert.Equal("""{"ok":true,"protocol_version":1,"compare_fields":["x"],"known_actions":["Act"]}""", replies[0]);
        AssertError("hello", replies[1]);
        Assert.Equal(0, exitCode);
    }

    [Theory]
    [InlineData("")]
    [InlineData("not json")]
    [InlineData("[]")]
    [InlineData("null")]
    [InlineData("\uFEFF{\"op\":\"shutdown\"}")]
    [InlineData("""{"op":"shutdown"} {}""")]
    [InlineData("""{"op":"shutdown",}""")]
    [InlineData("""{"op":"shutdown","extra":true}""")]
    [InlineData("""{"op":"shutdown","op":"shutdown"}""")]
    [InlineData("""{"op":"Shutdown"}""")]
    [InlineData("""{"op":1}""")]
    [InlineData("""{}""")]
    [InlineData("""{"op":"hello","protocol_version":1}""")]
    [InlineData("""{"op":"init","trace_index":0}""")]
    [InlineData("""{"op":"init","trace_index":0,"picks":null}""")]
    [InlineData("""{"op":"init","trace_index":0.0,"picks":{}}""")]
    [InlineData("""{"op":"init","trace_index":"0","picks":{}}""")]
    [InlineData("""{"op":"init","trace_index":-1,"picks":{}}""")]
    [InlineData("""{"op":"init","trace_index":0,"picks":{"#p":{"tag":"None","value":{"#tup":[]}}}}""")]
    [InlineData("""{"op":"step","trace_index":0,"step_index":1,"action":"Act","picks":{}}""")]
    public void Wrong_request_gets_an_error_reply_and_the_loop_continues(string request)
    {
        var (replies, exitCode) = Run(_ => new EchoDriver(), Hello, request, Shutdown);
        AssertError("", replies[1]);
        JsonAssert.Equal("""{"ok":true}""", replies[2]);
        Assert.Equal(3, replies.Length);
        Assert.Equal(0, exitCode);
    }

    [Fact]
    public void Request_can_end_with_a_carriage_return()
    {
        var (replies, exitCode) = Run(_ => new EchoDriver(), Hello + "\r", Shutdown + "\r");
        Assert.Equal(2, replies.Length);
        Assert.Equal(0, exitCode);
    }

    [Fact]
    public void Driver_is_disposed_after_the_reply_to_a_failed_request()
    {
        var output = new MemoryStream();
        var atDispose = "";
        new RequestLoop(s_config, _ => new DisposableDriver(() => atDispose = Encoding.UTF8.GetString(output.ToArray())), TextWriter.Null)
            .Run(new MemoryStream(Encoding.UTF8.GetBytes($"{Hello}\n{Init()}\nnot json\n{Shutdown}\n")), output);
        AssertError("", atDispose.TrimEnd().Split('\n')[^1]);
    }

    [Fact]
    public void Driver_is_disposed_when_the_error_reply_cannot_be_written()
    {
        var isDisposed = false;
        var input = new MemoryStream(Encoding.UTF8.GetBytes($"{Hello}\n{Init()}\nnot json\n"));
        var output = new BrokenStream(writes: 2);
        var loop = new RequestLoop(s_config, _ => new DisposableDriver(() => isDisposed = true), TextWriter.Null);
        Assert.Throws<IOException>(() => loop.Run(input, output));
        Assert.True(isDisposed);
    }

    [Fact]
    public void Last_request_without_a_line_feed_is_not_answered()
    {
        var output = new MemoryStream();
        var exitCode = new RequestLoop(s_config, _ => new EchoDriver(), TextWriter.Null)
            .Run(new MemoryStream(Encoding.UTF8.GetBytes(Shutdown)), output);
        Assert.Empty(output.ToArray());
        Assert.NotEqual(0, exitCode);
    }

    [Theory]
    [InlineData(0, 2, "Act")]
    [InlineData(1, 1, "Act")]
    [InlineData(0, 1, "act")]
    public void Step_out_of_order_or_with_an_unknown_action_does_not_reach_the_driver(int trace, int step, string action)
    {
        var steps = 0;
        var (replies, _) = Run(_ => new EchoDriver { OnStep = _ => steps++ }, Hello, Init(), Step("true", trace, step, action), Shutdown);
        AssertError("", replies[2]);
        Assert.Equal(0, steps);
    }

    public static TheoryData<string> Values => new(
        """{"#bigint":"0"}""",
        """{"#bigint":"-2"}""",
        """{"#bigint":"123456789012345678901234567890"}""",
        "true",
        "false",
        "\"\"",
        "\"3\"",
        "\"\\\"\\\\\\n\\u0000\\u2028日本😀\"",
        """{"#tup":[]}""",
        """{"#tup":[{"#bigint":"1"},{"#bigint":"1"}]}""",
        "[]",
        """[[],["a","a"],[{"#tup":[[]]}]]""",
        """{"#set":[[],["b","a"]]}""",
        """{"#set":[[true],{"#tup":[true]}]}""",
        """{"#map":[[[],[]]]}""",
        """{"xs":[true,false]}""",
        """{"tag":"Bag","value":[]}""",
        """{"#set":[]}""",
        """{"#set":[{"#bigint":"3"},"3",{"#tup":["3"]},{"#set":["3"]}]}""",
        """{"#map":[]}""",
        """{"#map":[[{"#set":["a","b"]},{"#map":[[true,false]]}],["k","v"]]}""",
        "{}",
        """{"value":true,"mbt::x":{"nested":{"#set":[]}}}""",
        """{"tag":"Some","value":{"tag":"None","value":{"#tup":[]}}}""",
        """{"tag":"","value":{"tag":"x","value":{}}}""",
        """{"tag":"a"}""",
        """{"tag":"a","other":{"#bigint":"1"}}""",
        """{"tag":"a","value":true,"other":true}""",
        """{"tag":true,"value":true}""",
        """{"tag":{"tag":"a","value":true},"value":true}""");

    [Theory]
    [MemberData(nameof(Values))]
    public void Value_round_trips_without_loss(string value)
    {
        var (replies, _) = Run(_ => new EchoDriver(), Hello, Init(), Step(value), Shutdown);
        JsonAssert.Equal($$$$$"""{"ok":true,"state":{"x":{{{{{value}}}}}}}""", replies[2]);
    }

    [Theory]
    [InlineData("null")]
    [InlineData("3")]
    [InlineData("[3]")]
    [InlineData("[null]")]
    [InlineData("""{"#set":[[],[]]}""")]
    [InlineData("""{"#map":[[]]}""")]
    [InlineData("""{"#bigint":3}""")]
    [InlineData("""{"#bigint":""}""")]
    [InlineData("""{"#bigint":"-"}""")]
    [InlineData("""{"#bigint":"+1"}""")]
    [InlineData("""{"#bigint":"01"}""")]
    [InlineData("""{"#bigint":"-0"}""")]
    [InlineData("""{"#bigint":" 1"}""")]
    [InlineData("""{"#bigint":"1.0"}""")]
    [InlineData("""{"#bigint":"0x1"}""")]
    [InlineData("""{"#bigint":"١"}""")]
    [InlineData("""{"#bigint":"1","x":true}""")]
    [InlineData("""{"#tup":{}}""")]
    [InlineData("""{"#tup":[null]}""")]
    [InlineData("""{"#set":[1]}""")]
    [InlineData("""{"#set":["a","a"]}""")]
    [InlineData("""{"#set":[{"#set":["a","b"]},{"#set":["b","a"]}]}""")]
    [InlineData("""{"#set":[{"#map":[["a",true],["b",true]]},{"#map":[["b",true],["a",true]]}]}""")]
    [InlineData("""{"#set":[{"a":true,"b":true},{"b":true,"a":true}]}""")]
    [InlineData("""{"#set":[{"#tup":["a"]},{"#tup":["a"]}]}""")]
    [InlineData("""{"#set":[{"tag":"A","value":"a"},{"tag":"A","value":"a"}]}""")]
    [InlineData("""{"#map":[["k",true],["k",false]]}""")]
    [InlineData("""{"#map":[["k"]]}""")]
    [InlineData("""{"#map":[["k","v","w"]]}""")]
    [InlineData("""{"#map":{"k":"v"}}""")]
    [InlineData("""{"#meta":{}}""")]
    [InlineData("""{"#unserializable":"x"}""")]
    [InlineData("""{"a":true,"#x":true}""")]
    [InlineData("""{"a":true,"a":true}""")]
    [InlineData("""{"a":true,"\u0061":true}""")]
    [InlineData("""{"a":null}""")]
    [InlineData("""{"tag":"A","#x":true}""")]
    [InlineData("""{"tag":"A","value":null}""")]
    [InlineData("\"\\ud800\"")]
    public void Value_that_is_not_in_the_encoding_is_an_error(string value)
    {
        var steps = 0;
        var (replies, _) = Run(_ => new EchoDriver { OnStep = _ => steps++ }, Hello, Init(), Step(value), Shutdown);
        AssertError("", replies[2]);
        Assert.Equal(0, steps);
    }

    [Fact]
    public void Bytes_that_are_not_utf_8_are_an_error()
    {
        byte[] input = [.. Encoding.UTF8.GetBytes(Hello + "\n{\"op\":\""), 0xFF, .. "\"}\n"u8];
        var output = new MemoryStream();
        new RequestLoop(s_config, _ => new EchoDriver(), TextWriter.Null).Run(new MemoryStream(input), output);
        AssertError("", Encoding.UTF8.GetString(output.ToArray()).Split('\n')[1]);
    }

    [Fact]
    public void Nesting_beyond_the_limit_is_an_error()
    {
        var value = string.Concat(Enumerable.Repeat("{\"#tup\":[", 100_000)) + string.Concat(Enumerable.Repeat("]}", 100_000));
        var (replies, _) = Run(_ => new EchoDriver(), Hello, Init(), Step(value), Shutdown);
        AssertError("", replies[2]);
    }

    [Theory]
    [InlineData(127, true)]
    [InlineData(128, false)]
    public void Message_has_at_most_127_nested_arrays_and_objects(int depth, bool isAccepted)
    {
        // The pick is inside the request, `picks`, and the variant. The state is inside the reply and `state`.
        var pick = Nested(depth - 3);
        var state = Enumerable.Range(0, depth - 2).Aggregate((QuintValue)true, (value, _) => new QuintList([value]));
        var (replies, _) = Run(_ => new EchoDriver(), Hello, Init(), Step(pick), Shutdown);
        Assert.Equal(isAccepted, ReplyIsOk(replies[2]));
        (replies, _) = Run(_ => new EchoDriver { State = state }, Hello, Init(), Shutdown);
        Assert.Equal(isAccepted, ReplyIsOk(replies[1]));

        static string Nested(int count) => new string('[', count) + new string(']', count);

        static bool ReplyIsOk(string reply) => reply.StartsWith("""{"ok":true""", StringComparison.Ordinal);
    }

    [Theory]
    [InlineData("{}", "no pick 'p'")]
    [InlineData("""{"p":{"tag":"None","value":{"#tup":[]}}}""", "'p' is None")]
    [InlineData("""{"p":{"tag":"None","value":true}}""", "neither Some nor None")]
    [InlineData("""{"p":{"tag":"None"}}""", "neither Some nor None")]
    [InlineData("""{"p":{"tag":"Some"}}""", "neither Some nor None")]
    [InlineData("""{"p":{"tag":"Some","value":true,"x":true}}""", "neither Some nor None")]
    [InlineData("""{"p":true}""", "neither Some nor None")]
    [InlineData("""{"p":null}""", "Null is not a Quint value")]
    public void Pick_that_the_action_needs_must_have_a_value(string picks, string error)
    {
        var (replies, _) = Run(
            _ => new EchoDriver(), Hello, Init(), $$$$$"""{"op":"step","trace_index":0,"step_index":1,"action":"Act","picks":{{{{{picks}}}}}}""", Shutdown);
        AssertError(error, replies[2]);
    }

    [Fact]
    public void Optional_pick_can_be_None_but_not_absent()
    {
        var picks = new Picks(new Dictionary<string, QuintValue> { ["p"] = new QuintVariant("None") });
        Assert.Null(picks.GetOptional("p"));
        Assert.Throws<QuintValueException>(() => picks.GetOptional("q"));
    }

    [Fact]
    public void Each_init_gets_its_picks_after_the_driver_of_the_previous_trace_is_disposed()
    {
        var events = new List<string>();
        var (replies, exitCode) = Run(
            picks =>
            {
                var name = picks["p"].AsString();
                events.Add($"init {name}");
                return new DisposableDriver(() => events.Add($"dispose {name}"));
            },
            Hello, Init("\"a\"", 4), Init("\"b\"", 5), Shutdown);
        Assert.Equal(["init a", "dispose a", "init b", "dispose b"], events);
        Assert.All(replies, reply => Assert.True(JsonNode.Parse(reply)!["ok"]!.GetValue<bool>()));
        Assert.Equal(0, exitCode);
    }

    [Fact]
    public void Init_that_reuses_a_driver_is_an_error()
    {
        EchoDriver[] pool = [new(), new()];
        var next = 0;
        var (replies, _) = Run(_ => pool[next++ % 2], Hello, Init(), Init(trace: 1), Init(trace: 2), Shutdown);
        JsonAssert.Equal(replies[1], replies[2]);
        AssertError("new driver", replies[3]);
    }

    [Theory]
    [InlineData(0)]
    [InlineData(6)]
    [InlineData(7)]
    [InlineData(9)]
    public void Init_that_does_not_follow_the_previous_one_is_an_error(int trace)
    {
        var drivers = 0;
        var disposed = 0;
        var (replies, _) = Run(
            _ =>
            {
                drivers++;
                return new DisposableDriver(() => disposed++);
            },
            Hello, Init(trace: 7), Init(trace: trace), Step("true", trace: 7), Init(trace: 8), Shutdown);
        AssertError($"expected trace 8, but got trace {trace}", replies[2]);
        AssertError("without a trace", replies[3]);
        JsonAssert.Equal(replies[1], replies[4]);
        Assert.Equal((2, 2), (drivers, disposed));
    }

    [Fact]
    public void Init_that_fails_still_uses_its_trace_index()
    {
        var calls = 0;
        var (replies, _) = Run(
            _ => calls++ == 0 ? throw new InvalidOperationException("no stock") : new EchoDriver(),
            Hello, Init(), Init(), Init(trace: 1), Shutdown);
        AssertError("no stock", replies[1]);
        AssertError("expected trace 1", replies[2]);
        JsonAssert.Equal("""{"ok":true,"state":{"x":false}}""", replies[3]);
    }

    [Theory]
    [InlineData("not json")]
    [InlineData("""{"op":"hello"}""")]
    [InlineData("""{"op":"init","trace_index":0,"picks":{}}""")]
    public void Hello_cannot_follow_a_failure(string first)
    {
        var (replies, exitCode) = Run(_ => new EchoDriver(), first, Hello, Init(), Shutdown);
        AssertError("", replies[0]);
        AssertError("not the first request", replies[1]);
        AssertError("init came before", replies[2]);
        JsonAssert.Equal("""{"ok":true}""", replies[3]);
        Assert.Equal(0, exitCode);
    }

    [Fact]
    public void Shutdown_can_follow_a_hello_that_failed()
    {
        var (replies, exitCode) = Run(_ => new EchoDriver(), """{"op":"hello"}""", Shutdown);
        AssertError("protocol_version", replies[0]);
        JsonAssert.Equal("""{"ok":true}""", replies[1]);
        Assert.Equal(0, exitCode);
    }

    [Fact]
    public void Config_does_not_change_after_its_creation()
    {
        var actions = new List<string> { "Act" };
        var config = new DriverConfig(["x"], actions);
        actions.Add("Other");
        Assert.Equal(["Act"], config.KnownActions);
    }

    [Fact]
    public void Failure_ends_the_trace_until_the_next_init()
    {
        var disposed = 0;
        var (replies, _) = Run(
            _ => new DisposableDriver(() => disposed++) { OnStep = _ => throw new InvalidOperationException() },
            Hello, Init(), Step("true"), Step("true", step: 2), Init(trace: 1), Shutdown);
        AssertError("", replies[2]);
        AssertError("without a trace", replies[3]);
        JsonAssert.Equal(replies[1], replies[4]);
        Assert.Equal(2, disposed);
    }

    [Fact]
    public void Exception_without_a_message_is_reported_by_its_type()
    {
        var (replies, _) = Run(_ => throw new EmptyException(), Hello, Init(), Shutdown);
        AssertError(nameof(EmptyException), replies[1]);
    }

    [Fact]
    public void Failure_to_release_resources_fails_the_shutdown()
    {
        var (replies, exitCode) = Run(
            _ => new DisposableDriver(() => throw new InvalidOperationException("still busy")), Hello, Init(), Shutdown);
        AssertError("still busy", replies[2]);
        Assert.NotEqual(0, exitCode);
    }

    [Fact]
    public void State_that_cannot_be_encoded_without_loss_is_an_error()
    {
        var (replies, _) = Run(_ => new EchoDriver { State = "\ud800" }, Hello, Init(), Shutdown);
        AssertError("", replies[1]);
    }

    [Fact]
    public void Record_that_looks_like_a_variant_cannot_be_a_part_of_a_state()
    {
        var ambiguous = new QuintRecord(("tag", "a"), ("value", true));
        QuintValue[] holders =
        [
            ambiguous,
            new QuintTuple(ambiguous),
            new QuintList([ambiguous]),
            new QuintSet([ambiguous]),
            new QuintMap([(ambiguous, true)]),
            new QuintMap([(true, ambiguous)]),
            new QuintVariant("Some", ambiguous),
            new QuintRecord(("a", ambiguous)),
        ];
        foreach (var holder in holders)
        {
            var (replies, _) = Run(_ => new EchoDriver { State = holder }, Hello, Init(), Shutdown);
            AssertError("the same JSON as a variant", replies[1]);
        }
    }

    [Fact]
    public void Variables_can_have_the_names_tag_and_value()
    {
        var (replies, _) = Run(_ => new TagDriver(), Hello, Init(), Shutdown);
        JsonAssert.Equal("""{"ok":true,"state":{"tag":"a","value":true}}""", replies[1]);
    }

    [Theory]
    [InlineData("""{"tag":"Some"}""")]
    [InlineData("""{"value":true}""")]
    [InlineData("""{"tag":"Some","value":true,"x":true}""")]
    public void Damaged_variant_is_a_record_and_differs_from_the_variant(string json)
    {
        using var document = JsonDocument.Parse(json);
        var damaged = ValueCodec.Read(document.RootElement);
        Assert.IsType<QuintRecord>(damaged);
        Assert.NotEqual<QuintValue>(new QuintVariant("Some", true), damaged);
    }

    private static string Init(string pick = "true", int trace = 0) =>
        $$$$$"""{"op":"init","trace_index":{{{{{trace}}}}},"picks":{"p":{"tag":"Some","value":{{{{{pick}}}}}}}}""";

    private static string Step(string pick, int trace = 0, int step = 1, string action = "Act") =>
        $$$$$"""{"op":"step","trace_index":{{{{{trace}}}}},"step_index":{{{{{step}}}}},"action":"{{{{{action}}}}}","picks":{"p":{"tag":"Some","value":{{{{{pick}}}}}}}}""";

    private static (string[] Replies, int ExitCode) Run(Func<Picks, IDriver> init, params string[] requests)
    {
        var output = new MemoryStream();
        var input = new MemoryStream(Encoding.UTF8.GetBytes(string.Concat(requests.Select(request => request + "\n"))));
        var exitCode = new RequestLoop(s_config, init, TextWriter.Null).Run(input, output);
        var text = Encoding.UTF8.GetString(output.ToArray());
        Assert.EndsWith("\n", text);
        var replies = text[..^1].Split('\n');
        Assert.Equal(requests.Length, replies.Length);
        return (replies, exitCode);
    }

    private static void AssertError(string expected, string reply)
    {
        var json = JsonNode.Parse(reply)!.AsObject();
        Assert.Equal(2, json.Count);
        Assert.False(json["ok"]!.GetValue<bool>());
        Assert.Contains(expected, json["error"]!.GetValue<string>());
    }

    private class EchoDriver : IDriver
    {
        public Action<Picks> OnStep { get; init; } = _ => { };

        public QuintValue State { get; set; } = false;

        public void Step(string action, Picks picks)
        {
            OnStep(picks);
            State = picks["p"];
        }

        public QuintRecord Project() => new(("x", State));
    }

    private sealed class TagDriver : IDriver
    {
        public void Step(string action, Picks picks)
        {
        }

        public QuintRecord Project() => new(("tag", "a"), ("value", true));
    }

    private sealed class DisposableDriver(Action onDispose) : EchoDriver, IDisposable
    {
        public void Dispose() => onDispose();
    }

    /// <summary>Its reader ends after some writes.</summary>
    private sealed class BrokenStream(int writes) : MemoryStream
    {
        private int _left = writes;

        public override void Write(ReadOnlySpan<byte> buffer)
        {
            if (_left-- == 0)
            {
                throw new IOException("broken pipe");
            }
        }

        public override void Write(byte[] buffer, int offset, int count) => Write(buffer.AsSpan(offset, count));
    }

    private sealed class EmptyException() : Exception("");
}
