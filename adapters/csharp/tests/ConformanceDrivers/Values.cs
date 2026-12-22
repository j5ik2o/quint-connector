using System.Numerics;

namespace ConformanceDrivers;

internal sealed record Profile(string Name, bool Active);

internal abstract record Shape
{
    public sealed record Empty : Shape;

    public sealed record Circle(BigInteger Radius) : Shape;

    public sealed record Rect(BigInteger Width, BigInteger Height) : Shape;
}

/// <summary>The implementation of the <c>values</c> suite in <c>spec/conformance/README.md</c>.</summary>
internal sealed class Values(BigInteger firstNumber)
{
    private readonly HashSet<BigInteger> _members = [];
    private readonly Dictionary<BigInteger, string> _labels = [];
    private readonly List<IReadOnlyList<BigInteger>> _rows = [];

    public BigInteger Number { get; set; } = firstNumber;

    public bool Flag { get; set; }

    public string Text { get; set; } = "";

    public (string Name, BigInteger Number) Pair { get; private set; } = ("", 0);

    public IReadOnlyCollection<BigInteger> Members => _members;

    public IReadOnlyDictionary<BigInteger, string> Labels => _labels;

    public Profile Profile { get; private set; } = new("", false);

    public Shape Shape { get; private set; } = new Shape.Empty();

    public IReadOnlyList<IReadOnlyList<BigInteger>> Rows => _rows;

    public void SwapPair(BigInteger number, string name) => Pair = (name, number);

    public void AddMembers(IEnumerable<BigInteger> members) => _members.UnionWith(members);

    public void MergeLabels(IEnumerable<KeyValuePair<BigInteger, string>> labels)
    {
        foreach (var (key, label) in labels)
        {
            _labels[key] = label;
        }
    }

    public void InvertProfile(Profile profile) => Profile = profile with { Active = !profile.Active };

    public void RotateShape(Shape shape) =>
        Shape = shape is Shape.Rect rect ? new Shape.Rect(rect.Height, rect.Width) : shape;

    public void AppendRows(IEnumerable<IReadOnlyList<BigInteger>> rows) => _rows.AddRange(rows);
}
