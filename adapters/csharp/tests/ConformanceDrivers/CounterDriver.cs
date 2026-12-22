using QuintConnector;

namespace ConformanceDrivers;

internal sealed class CounterDriver(Counter counter) : IDriver
{
    public static readonly DriverConfig Config = new(["count"], ["Increment", "Decrement"]);

    public void Step(string action, Picks picks)
    {
        switch (action)
        {
            case "Increment":
                counter.Increment(picks["amount"].AsInteger());
                break;
            case "Decrement":
                counter.Decrement(picks["amount"].AsInteger());
                break;
            default:
                throw new ArgumentException($"no handler for the action '{action}'");
        }
    }

    public QuintRecord Project() => new(("count", counter.Count));
}
