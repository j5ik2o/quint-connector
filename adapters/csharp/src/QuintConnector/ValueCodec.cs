using System.Globalization;
using System.Numerics;
using System.Text;
using System.Text.Json;

namespace QuintConnector;

/// <summary>Reads and writes values in the encoding of <c>spec/itf.md</c> §3.</summary>
internal static class ValueCodec
{
    /// <summary>The limit of <c>spec/itf.md</c> §3.10 for the nested arrays and objects of one message.</summary>
    public const int MaxDepth = 127;

    // Utf8JsonWriter replaces an unpaired surrogate without an error, so strings are encoded here first.
    private static readonly UTF8Encoding s_strictUtf8 = new(false, throwOnInvalidBytes: true);

    public static QuintValue Read(JsonElement json) => json.ValueKind switch
    {
        JsonValueKind.True => true,
        JsonValueKind.False => false,
        JsonValueKind.String => ReadString(json, "a string"),
        JsonValueKind.Array => new QuintList(json.EnumerateArray().Select(Read)),
        JsonValueKind.Object => ReadObject(json),
        _ => throw new QuintValueException($"JSON {json.ValueKind} is not a Quint value"),
    };

    /// <summary>The members of a JSON object. A repeated key is an error.</summary>
    public static Dictionary<string, JsonElement> ReadMembers(JsonElement json, string what)
    {
        if (json.ValueKind != JsonValueKind.Object)
        {
            throw new QuintValueException($"{what} must be a JSON object");
        }

        var members = new Dictionary<string, JsonElement>(StringComparer.Ordinal);
        foreach (var member in json.EnumerateObject())
        {
            if (!members.TryAdd(member.Name, member.Value))
            {
                throw new QuintValueException($"{what} contains the key '{member.Name}' twice");
            }
        }

        return members;
    }

    public static string ReadString(JsonElement json, string what) =>
        json.ValueKind == JsonValueKind.String
            ? json.GetString()!
            : throw new QuintValueException($"{what} must be a JSON string");

    private static QuintValue ReadObject(JsonElement json)
    {
        var members = ReadMembers(json, "a value");
        if (members.Keys.FirstOrDefault(key => key.StartsWith('#')) is { } marker)
        {
            if (members.Count != 1)
            {
                throw new QuintValueException($"a value with the key '{marker}' must have no other key");
            }

            var content = members[marker];
            return marker switch
            {
                "#bigint" => ReadInteger(ReadString(content, marker)),
                "#tup" => new QuintTuple([.. ReadArray(content, marker).Select(Read)]),
                "#set" => new QuintSet(ReadArray(content, marker).Select(Read)),
                "#map" => new QuintMap(ReadArray(content, marker).Select(ReadEntry)),
                _ => throw new QuintValueException($"unknown key '{marker}' in a value"),
            };
        }

        if (members.Count == 2
            && members.TryGetValue("tag", out var tag)
            && tag.ValueKind == JsonValueKind.String
            && members.TryGetValue("value", out var value))
        {
            return new QuintVariant(ReadString(tag, "tag"), Read(value));
        }

        // Every other object is a record, also when it has a field `tag`.
        return new QuintRecord([.. members.Select(member => (member.Key, Read(member.Value)))]);
    }

    private static JsonElement.ArrayEnumerator ReadArray(JsonElement json, string marker) =>
        json.ValueKind == JsonValueKind.Array
            ? json.EnumerateArray()
            : throw new QuintValueException($"{marker} must be a JSON array");

    private static (QuintValue Key, QuintValue Value) ReadEntry(JsonElement json) =>
        ReadArray(json, "an entry of #map").ToArray() is [var key, var value]
            ? (Read(key), Read(value))
            : throw new QuintValueException("an entry of #map must have a key and a value");

    // BigInteger.Parse alone accepts more spellings, for example leading zeros and "-0".
    private static QuintInteger ReadInteger(string text) =>
        BigInteger.TryParse(text, NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out var value)
        && value.ToString(CultureInfo.InvariantCulture) == text
            ? new QuintInteger(value)
            : throw new QuintValueException($"'{text}' is not a decimal integer");

    public static void Write(Utf8JsonWriter json, QuintValue value)
    {
        switch (value)
        {
            case QuintInteger integer:
                json.WriteStartObject();
                json.WriteString("#bigint", integer.Value.ToString(CultureInfo.InvariantCulture));
                json.WriteEndObject();
                break;
            case QuintBoolean boolean:
                json.WriteBooleanValue(boolean.Value);
                break;
            case QuintString text:
                WriteString(json, text.Value);
                break;
            case QuintTuple tuple:
                WriteTagged(json, "#tup", tuple.Elements, Write);
                break;
            case QuintList list:
                json.WriteStartArray();
                foreach (var item in list.Elements)
                {
                    Write(json, item);
                }

                json.WriteEndArray();
                break;
            case QuintSet set:
                WriteTagged(json, "#set", set.Elements, Write);
                break;
            case QuintMap map:
                WriteTagged(json, "#map", map.Entries, WriteEntry);
                break;
            case QuintRecord record:
                if (record.Fields.Count == 2
                    && record.Fields.TryGetValue("tag", out var tag)
                    && tag is QuintString
                    && record.Fields.ContainsKey("value"))
                {
                    throw new QuintValueException(
                        "a record with exactly the fields 'tag' (a string) and 'value' has the same JSON as a variant");
                }

                WriteFields(json, record);
                break;
            case QuintVariant variant:
                json.WriteStartObject();
                json.WritePropertyName("tag");
                WriteString(json, variant.Tag);
                json.WritePropertyName("value");
                Write(json, variant.Value);
                json.WriteEndObject();
                break;
            default:
                throw new QuintValueException($"{value.GetType()} is not a Quint value");
        }
    }

    /// <summary>Writes a state, or a record that does not look like a variant. A state is never a variant.</summary>
    public static void WriteFields(Utf8JsonWriter json, QuintRecord record)
    {
        json.WriteStartObject();
        foreach (var (name, field) in record.Fields)
        {
            json.WritePropertyName(s_strictUtf8.GetBytes(name));
            Write(json, field);
        }

        json.WriteEndObject();
    }

    public static void WriteString(Utf8JsonWriter json, string text) =>
        json.WriteStringValue(s_strictUtf8.GetBytes(text));

    private static void WriteTagged<T>(
        Utf8JsonWriter json, string marker, IEnumerable<T> items, Action<Utf8JsonWriter, T> write)
    {
        json.WriteStartObject();
        json.WriteStartArray(marker);
        foreach (var item in items)
        {
            write(json, item);
        }

        json.WriteEndArray();
        json.WriteEndObject();
    }

    private static void WriteEntry(Utf8JsonWriter json, KeyValuePair<QuintValue, QuintValue> entry)
    {
        json.WriteStartArray();
        Write(json, entry.Key);
        Write(json, entry.Value);
        json.WriteEndArray();
    }
}
