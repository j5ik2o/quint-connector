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
        QuintList list => $"[{Join(list.Elements.Select(Of))}]",
        QuintSet set => $"Set({Join(set.InOrder.Select(Of))})",
        QuintMap map => $"Map({Join(map.Entries.Select(entry => $"{Of(entry.Key)} -> {Of(entry.Value)}"))})",
        QuintRecord record => $"{{{Join(record.Fields.Select(field => $"{field.Key}: {Of(field.Value)}"))}}}",
        QuintVariant variant => $"{variant.Tag}({Of(variant.Value)})",
        _ => throw new QuintValueException($"{value.GetType()} is not a Quint value"),
    };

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

    /// <summary>
    /// Two texts that differ only in an invisible character, or in a mark that joins the character before it,
    /// must not look the same.
    /// </summary>
    private static bool IsVisible(Rune c) => c.Value == ' ' || !IsHangulFiller(c) && Rune.GetUnicodeCategory(c) is not (
        UnicodeCategory.Control
        or UnicodeCategory.EnclosingMark
        or UnicodeCategory.Format
        or UnicodeCategory.LineSeparator
        or UnicodeCategory.NonSpacingMark
        or UnicodeCategory.ParagraphSeparator
        or UnicodeCategory.PrivateUse
        or UnicodeCategory.SpaceSeparator
        or UnicodeCategory.OtherNotAssigned);

    /// <summary>A letter without a shape.</summary>
    private static bool IsHangulFiller(Rune c) => c.Value is 0x115F or 0x1160 or 0x3164 or 0xFFA0;
}
