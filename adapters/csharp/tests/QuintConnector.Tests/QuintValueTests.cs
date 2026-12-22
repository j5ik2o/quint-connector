using System.Numerics;

namespace QuintConnector.Tests;

public class QuintValueTests
{
    [Fact]
    public void Narrowing_an_integer_fails_when_it_does_not_fit()
    {
        Assert.Equal(int.MinValue, new QuintInteger(int.MinValue).AsInt32());
        Assert.Equal(int.MaxValue, new QuintInteger(int.MaxValue).AsInt32());
        Assert.Equal(long.MinValue, new QuintInteger(long.MinValue).AsInt64());
        Assert.Equal(long.MaxValue, new QuintInteger(long.MaxValue).AsInt64());
        Assert.Throws<QuintValueException>(() => new QuintInteger(int.MaxValue + 1L).AsInt32());
        Assert.Throws<QuintValueException>(() => new QuintInteger(int.MinValue - 1L).AsInt32());
        Assert.Throws<QuintValueException>(() => new QuintInteger((BigInteger)long.MaxValue + 1).AsInt64());
        Assert.Throws<QuintValueException>(() => new QuintInteger((BigInteger)long.MinValue - 1).AsInt64());
    }

    [Fact]
    public void Reading_a_value_as_another_type_fails()
    {
        QuintValue text = "3";
        var error = Assert.Throws<QuintValueException>(() => text.AsInteger());
        Assert.Equal("expected an integer, but the value is a string", error.Message);
    }

    [Theory]
    [InlineData("#set")]
    [InlineData("twice")]
    public void Record_rejects_a_field_that_the_encoding_cannot_hold(string name) =>
        Assert.Throws<QuintValueException>(() => new QuintRecord(("twice", true), (name, true)));

    [Fact]
    public void List_and_tuple_with_equal_elements_differ()
    {
        var list = new QuintList(["a", "b"]);
        QuintValue tuple = new QuintTuple("a", "b");
        Assert.Equal(new QuintList(["a", "b"]), list);
        Assert.NotEqual(new QuintList(["b", "a"]), list);
        Assert.False(tuple.Equals(list));
        Assert.Equal(2, new QuintSet([list, tuple]).AsSet().Count);
        Assert.Equal(["a", "b"], list.AsList());
        Assert.Throws<QuintValueException>(() => list.AsTuple());
        Assert.Throws<QuintValueException>(() => tuple.AsList());
    }

    [Fact]
    public void Collections_of_a_value_cannot_be_changed()
    {
        QuintValue one = 1;
        Assert.Throws<NotSupportedException>(() => ((ISet<QuintValue>)new QuintSet([one]).AsSet()).Add(2));
        Assert.Throws<NotSupportedException>(() => ((IDictionary<QuintValue, QuintValue>)new QuintMap([(one, one)]).AsMap()).Clear());
        Assert.Throws<NotSupportedException>(() => ((IDictionary<string, QuintValue>)new QuintRecord(("a", one)).AsRecord()).Clear());
        Assert.Throws<NotSupportedException>(() => ((IList<QuintValue>)new QuintTuple(one).AsTuple())[0] = 2);
        Assert.Throws<NotSupportedException>(() => ((IList<QuintValue>)new QuintList([one]).AsList())[0] = 2);
    }

    [Fact]
    public void Set_and_map_reject_a_repeated_element()
    {
        Assert.Throws<QuintValueException>(() => new QuintSet([1, 1]));
        Assert.Throws<QuintValueException>(() => new QuintMap([(1, "a"), (1, "b")]));
    }

    [Fact]
    public void Text_of_a_value_uses_the_notation_of_the_core()
    {
        var value = new QuintRecord(
            ("a", new QuintSet([10, 9, "x"])),
            ("b", new QuintMap([("k", new QuintTuple(true, "\"\\\n\0"))])),
            ("c", new QuintVariant("None")),
            ("d", new QuintList([new QuintList([2, 1]), new QuintList([])])));
        Assert.Equal("""{a: Set(10, 9, "x"), b: Map("k" -> (true, "\"\\\n\0")), c: None(()), d: [[2, 1], []]}""", value.ToString());
    }

    [Theory]
    [InlineData("a b\u65e5\ud83d\ude00", "a b\u65e5\ud83d\ude00")]
    [InlineData("\0\u0001\u007f", @"\0\u{1}\u{7f}")]
    [InlineData("\u00a0\u200b\u2028\ue000", @"\u{a0}\u{200b}\u{2028}\u{e000}")]
    [InlineData("\udb40\udc01", @"\u{e0001}")]
    [InlineData("\u00e9 e\u0301", "\u00e9 e\\u{301}")]
    [InlineData("\u0bca \u0bc6\u0bbe", "\u0bca \u0bc6\\u{bbe}")]
    [InlineData("\u2764\ufe0f a\u20dd \u3164", "\u2764\\u{fe0f} a\\u{20dd} \\u{3164}")]
    public void Text_of_a_string_shows_invisible_characters(string value, string expected) =>
        Assert.Equal($"\"{expected}\"", new QuintString(value).ToString());

    // Not a case of the theory: an attribute cannot hold an unpaired surrogate.
    [Fact]
    public void Text_of_a_string_shows_an_unpaired_surrogate() =>
        Assert.Equal(@"""\u{d800}""", new QuintString("\ud800").ToString());
}
