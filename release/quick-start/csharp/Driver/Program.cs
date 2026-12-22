// The driver from adapters/csharp/README.md, with a bug that an argument switches on.
using System.Numerics;
using QuintConnector;

DriverHost.Run(
    new DriverConfig(CompareFields: ["count"], KnownActions: ["Increment", "Decrement"]),
    init: picks => new CounterDriver(bug: args.Length));

public class CounterDriver(int bug) : IDriver
{
    private readonly Counter _counter = new();

    public void Step(string action, Picks picks)
    {
        switch (action)
        {
            case "Increment":
                _counter.Add(picks["amount"].AsInteger() + bug);
                break;
            case "Decrement":
                _counter.Add(-picks["amount"].AsInteger());
                break;
            default:
                throw new ArgumentException($"no handler for the action '{action}'");
        }
    }

    public QuintRecord Project() => new(("count", _counter.Count));
}

class Counter
{
    public BigInteger Count { get; private set; }

    public void Add(BigInteger amount) => Count += amount;
}
