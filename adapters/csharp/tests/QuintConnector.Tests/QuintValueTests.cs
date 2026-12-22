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
}
