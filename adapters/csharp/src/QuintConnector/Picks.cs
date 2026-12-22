namespace QuintConnector;

/// <summary>The nondeterministic picks of one state of a trace.</summary>
public sealed class Picks
{
    private readonly Dictionary<string, QuintValue?> _picks = new(StringComparer.Ordinal);

    internal Picks(IReadOnlyDictionary<string, QuintValue> picks)
    {
        var none = new QuintVariant("None");
        foreach (var (name, pick) in picks)
        {
            _picks.Add(name, pick switch
            {
                QuintVariant { Tag: "Some" } some => some.Value,
                QuintVariant variant when variant == none => null,
                _ => throw new QuintValueException($"the pick '{name}' is neither Some nor None"),
            });
        }
    }

    /// <summary>The value of a pick that the action needs. Fails when the pick is absent or <c>None</c>.</summary>
    /// <param name="name">The name of the <c>nondet</c> binding.</param>
    public QuintValue this[string name] =>
        GetOptional(name) ?? throw new QuintValueException($"the pick '{name}' is None, but the action needs it");

    /// <summary>
    /// The value of a pick that only some branches of the action use, or <c>null</c> when it is <c>None</c>.
    /// Fails when the pick is absent, because the name is then wrong.
    /// </summary>
    /// <param name="name">The name of the <c>nondet</c> binding.</param>
    public QuintValue? GetOptional(string name) =>
        _picks.TryGetValue(name, out var value)
            ? value
            : throw new QuintValueException($"the request has no pick '{name}'");
}
