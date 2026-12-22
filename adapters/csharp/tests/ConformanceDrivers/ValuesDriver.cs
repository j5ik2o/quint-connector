using System.Numerics;
using QuintConnector;

namespace ConformanceDrivers;

internal sealed class ValuesDriver(Values values) : IDriver
{
    public static readonly DriverConfig Config = new(
        ["number", "flag", "text", "pair", "members", "labels", "profile", "shape", "rows"],
        [
            "SetNumber", "SetFlag", "SetText", "SwapPair", "AddMembers", "MergeLabels", "InvertProfile", "RotateShape",
            "AppendRows",
        ]);

    public void Step(string action, Picks picks)
    {
        switch (action)
        {
            case "SetNumber":
                values.Number = picks["newNumber"].AsInteger();
                break;
            case "SetFlag":
                values.Flag = picks["newFlag"].AsBoolean();
                break;
            case "SetText":
                values.Text = picks["newText"].AsString();
                break;
            case "SwapPair":
                var pair = picks["newPair"].AsTuple();
                values.SwapPair(pair[0].AsInteger(), pair[1].AsString());
                break;
            case "AddMembers":
                values.AddMembers(picks["newMembers"].AsSet().Select(member => member.AsInteger()));
                break;
            case "MergeLabels":
                values.MergeLabels(picks["newLabels"].AsMap()
                    .Select(label => KeyValuePair.Create(label.Key.AsInteger(), label.Value.AsString())));
                break;
            case "InvertProfile":
                var profile = picks["newProfile"].AsRecord();
                values.InvertProfile(new Profile(profile["name"].AsString(), profile["active"].AsBoolean()));
                break;
            case "RotateShape":
                values.RotateShape(ReadShape(picks["newShape"].AsVariant()));
                break;
            case "AppendRows":
                values.AppendRows(picks["newRows"].AsList()
                    .Select(row => row.AsList().Select(item => item.AsInteger()).ToArray()));
                break;
            default:
                throw new ArgumentException($"no handler for the action '{action}'");
        }
    }

    public QuintRecord Project() => new(
        ("number", values.Number),
        ("flag", values.Flag),
        ("text", values.Text),
        ("pair", new QuintTuple(values.Pair.Name, values.Pair.Number)),
        ("members", new QuintSet(values.Members.Select(member => (QuintValue)member))),
        ("labels", new QuintMap(values.Labels.Select(label => ((QuintValue)label.Key, (QuintValue)label.Value)))),
        ("profile", new QuintRecord(("name", values.Profile.Name), ("active", values.Profile.Active))),
        ("shape", WriteShape(values.Shape)),
        ("rows", new QuintList(values.Rows.Select(WriteRow))));

    private static QuintList WriteRow(IReadOnlyList<BigInteger> row) => new(row.Select(item => (QuintValue)item));

    private static Shape ReadShape(QuintVariant shape)
    {
        switch (shape.Tag)
        {
            case "Empty":
                return new Shape.Empty();
            case "Circle":
                return new Shape.Circle(shape.Value.AsInteger());
            case "Rect":
                var size = shape.Value.AsRecord();
                return new Shape.Rect(size["width"].AsInteger(), size["height"].AsInteger());
            default:
                throw new ArgumentException($"unknown shape '{shape.Tag}'");
        }
    }

    private static QuintVariant WriteShape(Shape shape) => shape switch
    {
        Shape.Empty => new("Empty"),
        Shape.Circle circle => new("Circle", circle.Radius),
        Shape.Rect rect => new("Rect", new QuintRecord(("width", rect.Width), ("height", rect.Height))),
        _ => throw new ArgumentException($"unknown shape {shape}"),
    };
}
