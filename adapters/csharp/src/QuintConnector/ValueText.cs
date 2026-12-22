using System.Globalization;
using System.Text;

namespace QuintConnector;

/// <summary>Writes a value in the notation of Quint, as the reports of the core do.</summary>
internal static class ValueText
{
    public static string Of(QuintValue value) => value switch
    {
        QuintInteger integer => integer.Value.ToString(CultureInfo.InvariantCulture),
        QuintBoolean boolean => boolean.Value ? "true" : "false",
        QuintString text => Quote(text.Value),
        QuintTuple tuple => $"({Join(tuple.Elements.Select(Of))})",
        QuintSet set => $"Set({Join(Sorted(set.Elements).Select(Of))})",
        QuintMap map => $"Map({Join(map.Entries.Select(entry => $"{Of(entry.Key)} -> {Of(entry.Value)}"))})",
        QuintRecord record => $"{{{Join(record.Fields.Select(field => $"{field.Key}: {Of(field.Value)}"))}}}",
        QuintVariant variant => $"{variant.Tag}({Of(variant.Value)})",
        _ => throw new QuintValueException($"{value.GetType()} is not a Quint value"),
    };

    // The elements of a set have no order of their own, but a message must always be the same.
    private static IEnumerable<QuintValue> Sorted(IEnumerable<QuintValue> elements) =>
        elements.OrderBy(element => (element as QuintInteger)?.Value).ThenBy(Of, StringComparer.Ordinal);

    private static string Join(IEnumerable<string> items) => string.Join(", ", items);

    private static string Quote(string text)
    {
        var quoted = new StringBuilder("\"");
        foreach (var c in text)
        {
            quoted.Append(c switch
            {
                '"' => "\\\"",
                '\\' => @"\\",
                '\n' => "\\n",
                '\r' => "\\r",
                '\t' => "\\t",
                _ when char.IsControl(c) => $"\\u{{{(int)c:x}}}",
                _ => c.ToString(),
            });
        }

        return quoted.Append('"').ToString();
    }
}
