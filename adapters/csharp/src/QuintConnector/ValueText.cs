using System.Buffers;
using System.Globalization;
using System.Text;

namespace QuintConnector;

/// <summary>Writes a value in the notation of Quint, as the reports of the core do.</summary>
internal static class ValueText
{
    /// <summary>Letters without a shape.</summary>
    private static readonly int[] s_hangulFillers = [0x115F, 0x1160, 0x3164, 0xFFA0];

    /// <summary>
    /// The spacing marks with the Unicode property Other_Grapheme_Extend, which .NET does not offer. Many of them
    /// form one letter with the mark before them, for example in Tamil.
    /// </summary>
    private static readonly HashSet<int> s_joiningSpacingMarks =
    [
        0x9BE, 0x9D7, 0xB3E, 0xB57, 0xBBE, 0xBD7, 0xCC0, 0xCC2, 0xCC7, 0xCC8, 0xCCA, 0xCCB, 0xCD5, 0xCD6, 0xD3E,
        0xD57, 0xDCF, 0xDDF, 0x1715, 0x1734, 0x1B35, 0x1B3B, 0x1B3D, 0x1B43, 0x1B44, 0x1BAA, 0x1BF2, 0x1BF3, 0x302E,
        0x302F, 0xA953, 0xA9C0, 0x111C0, 0x11235, 0x1133E, 0x1134D, 0x11357, 0x113B8, 0x113C2, 0x113C5, 0x113C7,
        0x113C8, 0x113C9, 0x113CF, 0x114B0, 0x114BD, 0x115AF, 0x116B6, 0x11930, 0x1193D, 0x11F41, 0x16FF0, 0x16FF1,
        0x1D165, 0x1D166, 0x1D16D, 0x1D16E, 0x1D16F, 0x1D170, 0x1D171, 0x1D172,
    ];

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
    private static bool IsVisible(Rune c) =>
        c.Value == ' '
        || !s_hangulFillers.Contains(c.Value)
        && !s_joiningSpacingMarks.Contains(c.Value)
        && Rune.GetUnicodeCategory(c) is not (
            UnicodeCategory.Control
            or UnicodeCategory.EnclosingMark
            or UnicodeCategory.Format
            or UnicodeCategory.LineSeparator
            or UnicodeCategory.NonSpacingMark
            or UnicodeCategory.ParagraphSeparator
            or UnicodeCategory.PrivateUse
            or UnicodeCategory.SpaceSeparator
            or UnicodeCategory.OtherNotAssigned);
}
