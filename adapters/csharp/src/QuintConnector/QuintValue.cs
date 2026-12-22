using System.Collections.Frozen;
using System.Collections.ObjectModel;
using System.Globalization;
using System.Numerics;

namespace QuintConnector;

/// <summary>
/// A Quint value, as <c>spec/itf.md</c> §3 defines it. Values are immutable and have structural equality.
/// </summary>
/// <remarks>
/// The <c>As</c> methods fail with a <see cref="QuintValueException"/> when the value has another type.
/// Integers, booleans, and strings convert to a <see cref="QuintValue"/> implicitly.
/// </remarks>
public abstract record QuintValue
{
    private protected QuintValue()
    {
    }

    /// <summary>The type of this value with its article, for messages.</summary>
    private protected abstract string TypeName { get; }

    /// <summary>Converts an integer of any size.</summary>
    public static implicit operator QuintValue(BigInteger value) => new QuintInteger(value);

    /// <summary>Converts a fixed-width integer.</summary>
    public static implicit operator QuintValue(long value) => new QuintInteger(value);

    /// <summary>Converts a boolean.</summary>
    public static implicit operator QuintValue(bool value) => new QuintBoolean(value);

    /// <summary>Converts a string.</summary>
    public static implicit operator QuintValue(string value) => new QuintString(value);

    /// <summary>The integer, without loss.</summary>
    public BigInteger AsInteger() => As<QuintInteger>("an integer").Value;

    /// <summary>The integer as an <see cref="int"/>. Fails when it does not fit.</summary>
    public int AsInt32()
    {
        var value = AsInteger();
        return value >= int.MinValue && value <= int.MaxValue ? (int)value : throw DoesNotFit(value, 32);
    }

    /// <summary>The integer as a <see cref="long"/>. Fails when it does not fit.</summary>
    public long AsInt64()
    {
        var value = AsInteger();
        return value >= long.MinValue && value <= long.MaxValue ? (long)value : throw DoesNotFit(value, 64);
    }

    /// <summary>The boolean.</summary>
    public bool AsBoolean() => As<QuintBoolean>("a boolean").Value;

    /// <summary>The string.</summary>
    public string AsString() => As<QuintString>("a string").Value;

    /// <summary>The elements of the tuple, in order.</summary>
    public IReadOnlyList<QuintValue> AsTuple() => As<QuintTuple>("a tuple").Elements;

    /// <summary>The elements of the list, in order.</summary>
    public IReadOnlyList<QuintValue> AsList() => As<QuintList>("a list").Elements;

    /// <summary>The elements of the set.</summary>
    public IReadOnlySet<QuintValue> AsSet() => As<QuintSet>("a set").Elements;

    /// <summary>The entries of the map.</summary>
    public IReadOnlyDictionary<QuintValue, QuintValue> AsMap() => As<QuintMap>("a map").Entries;

    /// <summary>The fields of the record.</summary>
    public IReadOnlyDictionary<string, QuintValue> AsRecord() => As<QuintRecord>("a record").Fields;

    /// <summary>The variant of a sum type.</summary>
    public QuintVariant AsVariant() => As<QuintVariant>("a variant of a sum type");

    /// <summary>The value in the notation of Quint, for messages.</summary>
    public sealed override string ToString() => ValueText.Of(this);

    private T As<T>(string expected)
        where T : QuintValue =>
        this as T ?? throw new QuintValueException($"expected {expected}, but the value is {TypeName}");

    private static QuintValueException DoesNotFit(BigInteger value, int bits) =>
        new($"the integer {value.ToString(CultureInfo.InvariantCulture)} does not fit in {bits} bits");
}

/// <summary>An integer of any size.</summary>
/// <param name="Value">The integer.</param>
public sealed record QuintInteger(BigInteger Value) : QuintValue
{
    private protected override string TypeName => "an integer";
}

/// <summary>A boolean.</summary>
/// <param name="Value">The boolean.</param>
public sealed record QuintBoolean(bool Value) : QuintValue
{
    private protected override string TypeName => "a boolean";
}

/// <summary>A string.</summary>
public sealed record QuintString : QuintValue
{
    /// <summary>Creates a string value.</summary>
    public QuintString(string value)
    {
        ArgumentNullException.ThrowIfNull(value);
        Value = value;
    }

    /// <summary>The string.</summary>
    public string Value { get; }

    private protected override string TypeName => "a string";
}

/// <summary>A tuple. The order and the number of its elements are part of the value.</summary>
public sealed record QuintTuple : QuintValue
{
    /// <summary>Creates a tuple from its elements, in order.</summary>
    public QuintTuple(params QuintValue[] elements)
    {
        ArgumentNullException.ThrowIfNull(elements);
        Elements = Array.AsReadOnly(elements.Select(NotNull.Checked).ToArray());
    }

    /// <summary>The elements, in order.</summary>
    public IReadOnlyList<QuintValue> Elements { get; }

    private protected override string TypeName => "a tuple";

    /// <inheritdoc/>
    public bool Equals(QuintTuple? other) => other is not null && Elements.SequenceEqual(other.Elements);

    /// <inheritdoc/>
    public override int GetHashCode() => Ordered.Hash(Elements);
}

/// <summary>
/// A list. The order and the number of its elements are part of the value. It never equals a tuple with the same
/// elements.
/// </summary>
public sealed record QuintList : QuintValue
{
    /// <summary>Creates a list from its elements, in order.</summary>
    public QuintList(IEnumerable<QuintValue> elements)
    {
        ArgumentNullException.ThrowIfNull(elements);
        Elements = Array.AsReadOnly(elements.Select(NotNull.Checked).ToArray());
    }

    /// <summary>The elements, in order.</summary>
    public IReadOnlyList<QuintValue> Elements { get; }

    private protected override string TypeName => "a list";

    /// <inheritdoc/>
    public bool Equals(QuintList? other) => other is not null && Elements.SequenceEqual(other.Elements);

    /// <inheritdoc/>
    public override int GetHashCode() => Ordered.Hash(Elements);
}

/// <summary>A set. The order of its elements is not significant.</summary>
public sealed record QuintSet : QuintValue
{
    private readonly FrozenSet<QuintValue> _elements;

    /// <summary>Creates a set. A repeated element is an error, because it can hide a defect.</summary>
    public QuintSet(IEnumerable<QuintValue> elements)
    {
        ArgumentNullException.ThrowIfNull(elements);
        var unique = new HashSet<QuintValue>();
        var inOrder = new List<QuintValue>();
        foreach (var element in elements)
        {
            if (!unique.Add(NotNull.Checked(element)))
            {
                throw new QuintValueException("a set must not contain an element twice");
            }

            inOrder.Add(element);
        }

        _elements = unique.ToFrozenSet();
        InOrder = inOrder;
    }

    /// <summary>The elements, in no particular order.</summary>
    public IReadOnlySet<QuintValue> Elements => _elements;

    /// <summary>The elements as they were given. A message then keeps the order of the core.</summary>
    internal IReadOnlyList<QuintValue> InOrder { get; }

    private protected override string TypeName => "a set";

    /// <inheritdoc/>
    public bool Equals(QuintSet? other) => other is not null && _elements.SetEquals(other._elements);

    /// <inheritdoc/>
    public override int GetHashCode() => _elements.Aggregate(_elements.Count, (hash, e) => hash ^ e.GetHashCode());
}

/// <summary>A map. Its keys are Quint values, and the order of its entries is not significant.</summary>
public sealed record QuintMap : QuintValue
{
    /// <summary>Creates a map. A repeated key is an error.</summary>
    public QuintMap(IEnumerable<(QuintValue Key, QuintValue Value)> entries)
    {
        ArgumentNullException.ThrowIfNull(entries);
        var unique = new Dictionary<QuintValue, QuintValue>();
        foreach (var (key, value) in entries)
        {
            if (!unique.TryAdd(NotNull.Checked(key), NotNull.Checked(value)))
            {
                throw new QuintValueException("a map must not contain a key twice");
            }
        }

        Entries = new ReadOnlyDictionary<QuintValue, QuintValue>(unique);
    }

    /// <summary>The entries, in no particular order.</summary>
    public IReadOnlyDictionary<QuintValue, QuintValue> Entries { get; }

    private protected override string TypeName => "a map";

    /// <inheritdoc/>
    public bool Equals(QuintMap? other) => other is not null && Unordered.Equal(Entries, other.Entries);

    /// <inheritdoc/>
    public override int GetHashCode() => Unordered.Hash(Entries);
}

/// <summary>A record. The state of an implementation is a record too, with one field for each variable.</summary>
public sealed record QuintRecord : QuintValue
{
    /// <summary>
    /// Creates a record. A repeated name is an error. So is a name that starts with <c>#</c>, because the encoding
    /// cannot represent such a field. A record with exactly the fields <c>tag</c> (a string) and <c>value</c> has the
    /// same JSON as a variant. A state can have these two variables, but a record inside a state cannot have exactly
    /// these fields, and the library reports it when it writes the state.
    /// </summary>
    public QuintRecord(params (string Name, QuintValue Value)[] fields)
    {
        ArgumentNullException.ThrowIfNull(fields);
        var unique = new Dictionary<string, QuintValue>(StringComparer.Ordinal);
        foreach (var (name, value) in fields)
        {
            ArgumentNullException.ThrowIfNull(name);
            if (name.StartsWith('#'))
            {
                throw new QuintValueException($"a record must not have a field with the name '{name}'");
            }

            if (!unique.TryAdd(name, NotNull.Checked(value)))
            {
                throw new QuintValueException($"a record must not contain the field '{name}' twice");
            }
        }

        Fields = new ReadOnlyDictionary<string, QuintValue>(unique);
    }

    /// <summary>The fields.</summary>
    public IReadOnlyDictionary<string, QuintValue> Fields { get; }

    private protected override string TypeName => "a record";

    /// <inheritdoc/>
    public bool Equals(QuintRecord? other) => other is not null && Unordered.Equal(Fields, other.Fields);

    /// <inheritdoc/>
    public override int GetHashCode() => Unordered.Hash(Fields);
}

/// <summary>A variant of a sum type, for example <c>Circle(3)</c>.</summary>
public sealed record QuintVariant : QuintValue
{
    /// <summary>Creates a variant with a payload.</summary>
    public QuintVariant(string tag, QuintValue value)
    {
        ArgumentNullException.ThrowIfNull(tag);
        ArgumentNullException.ThrowIfNull(value);
        Tag = tag;
        Value = value;
    }

    /// <summary>Creates a variant without a payload. The encoding uses the empty tuple for it.</summary>
    public QuintVariant(string tag)
        : this(tag, new QuintTuple())
    {
    }

    /// <summary>The name of the variant.</summary>
    public string Tag { get; }

    /// <summary>The payload.</summary>
    public QuintValue Value { get; }

    private protected override string TypeName => "a variant of a sum type";
}

/// <summary>A value has another type than the driver expects, does not fit, or cannot exist in Quint.</summary>
/// <param name="message">What is wrong.</param>
public sealed class QuintValueException(string message) : Exception(message);

file static class NotNull
{
    public static QuintValue Checked(QuintValue value) =>
        value ?? throw new QuintValueException("null is not a Quint value");
}

file static class Ordered
{
    public static int Hash(IEnumerable<QuintValue> elements)
    {
        var hash = new HashCode();
        foreach (var element in elements)
        {
            hash.Add(element);
        }

        return hash.ToHashCode();
    }
}

file static class Unordered
{
    public static bool Equal<TKey>(
        IReadOnlyDictionary<TKey, QuintValue> left, IReadOnlyDictionary<TKey, QuintValue> right)
        where TKey : notnull =>
        left.Count == right.Count
        && left.All(entry => right.TryGetValue(entry.Key, out var value) && entry.Value.Equals(value));

    public static int Hash<TKey>(IReadOnlyDictionary<TKey, QuintValue> entries)
        where TKey : notnull =>
        entries.Aggregate(entries.Count, (hash, entry) => hash ^ HashCode.Combine(entry.Key, entry.Value));
}
