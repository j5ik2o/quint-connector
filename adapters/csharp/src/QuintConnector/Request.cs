using System.Text.Json;

namespace QuintConnector;

/// <summary>A request of the core (<c>spec/sidecar-protocol.md</c> §3).</summary>
internal abstract record Request
{
    // Deep enough for real states, and far from the end of the stack.
    private static readonly JsonDocumentOptions s_options = new() { MaxDepth = 256 };

    public sealed record Hello(long ProtocolVersion) : Request;

    public sealed record Init(long TraceIndex, Picks Picks) : Request;

    public sealed record Step(long TraceIndex, long StepIndex, string Action, Picks Picks) : Request;

    public sealed record Shutdown : Request;

    public static Request Parse(ReadOnlyMemory<byte> line)
    {
        using var json = JsonDocument.Parse(line, s_options);
        var members = ValueCodec.ReadMembers(json.RootElement, "a request");
        var op = ValueCodec.ReadString(Take(members, "op"), "op");
        Request request = op switch
        {
            "hello" => new Hello(ReadIndex(members, "protocol_version")),
            "init" => new Init(ReadIndex(members, "trace_index"), ReadPicks(members)),
            "step" => new Step(
                ReadIndex(members, "trace_index"),
                ReadIndex(members, "step_index"),
                ValueCodec.ReadString(Take(members, "action"), "action"),
                ReadPicks(members)),
            "shutdown" => new Shutdown(),
            _ => throw new QuintValueException($"unknown op '{op}'"),
        };

        // Another version can have other keys in `hello`. The core must still learn which version this is.
        if (members.Count > 0 && request is not Hello { ProtocolVersion: not RequestLoop.ProtocolVersion })
        {
            throw new QuintValueException($"unknown key '{members.Keys.First()}' in the request '{op}'");
        }

        return request;
    }

    private static JsonElement Take(Dictionary<string, JsonElement> members, string key) =>
        members.Remove(key, out var value)
            ? value
            : throw new QuintValueException($"the request has no key '{key}'");

    private static long ReadIndex(Dictionary<string, JsonElement> members, string key) =>
        Take(members, key) is { ValueKind: JsonValueKind.Number } json && json.TryGetInt64(out var value) && value >= 0
            ? value
            : throw new QuintValueException($"{key} must be a JSON integer that is not negative");

    private static Picks ReadPicks(Dictionary<string, JsonElement> members)
    {
        var picks = ValueCodec.ReadMembers(Take(members, "picks"), "picks");
        return picks.Keys.FirstOrDefault(name => name.StartsWith('#')) is { } name
            ? throw new QuintValueException($"unknown key '{name}' in picks")
            : new Picks(picks.ToDictionary(pick => pick.Key, pick => ValueCodec.Read(pick.Value)));
    }
}
