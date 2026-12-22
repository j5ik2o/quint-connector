using System.Buffers;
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
        for (int i = 0, length; i < text.Length; i += length)
        {
            var isCharacter = Rune.DecodeFromUtf16(text.AsSpan(i), out var c, out length) == OperationStatus.Done;
            quoted.Append(c.Value switch
            {
                '"' => "\\\"",
                '\\' => @"\\",
                '\n' => "\\n",
                '\r' => "\\r",
                '\t' => "\\t",
                '\0' => "\\0",
                _ when !isCharacter => $"\\u{{{(int)text[i]:x}}}",
                _ when IsVisible(c) => c.ToString(),
                _ => $"\\u{{{c.Value:x}}}",
            });
        }

        return quoted.Append('"').ToString();
    }

    /// <summary>Two texts that differ only in an invisible character must not look the same.</summary>
    private static bool IsVisible(Rune c) => c.Value == ' ' || Rune.GetUnicodeCategory(c) is not (
        UnicodeCategory.Control
        or UnicodeCategory.Format
        or UnicodeCategory.LineSeparator
        or UnicodeCategory.ParagraphSeparator
        or UnicodeCategory.PrivateUse
        or UnicodeCategory.SpaceSeparator
        or UnicodeCategory.OtherNotAssigned);
}
