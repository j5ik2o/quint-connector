using QuintConnector;

namespace Warehouse.Driver;

/// <summary>Translates between the Quint specification and <see cref="Inventory"/>.</summary>
/// <remarks>
/// The driver decides nothing about inventories. It calls the implementation, remembers what the implementation
/// answered, and shows the result in the shape of the specification state.
/// </remarks>
public sealed class InventoryDriver(Inventory inventory, Func<Inventory, string, Rejection?> cancel) : IDriver
{
    public static readonly DriverConfig Config = new(
        CompareFields: ["onHand", "available", "reservations", "lastOutcome"],
        KnownActions: ["Receive", "Reserve", "Cancel", "Ship"]);

    // `PRODUCTS` in `inventory.qnt`.
    private static readonly string[] s_products = ["keyboard", "mouse"];

    private string _lastOutcome = "NoRequest";

    public void Step(string action, Picks picks)
    {
        // A rejection is an answer to compare, not a driver error.
        Rejection? rejection = null;
        switch (action)
        {
            case "Receive":
                inventory.Receive(picks["product"].AsString(), picks["quantity"].AsInt32());
                break;
            case "Reserve":
                rejection = inventory.Reserve(
                    picks["id"].AsString(), picks["product"].AsString(), picks["quantity"].AsInt32());
                break;
            case "Cancel":
                rejection = cancel(inventory, picks["id"].AsString());
                break;
            case "Ship":
                rejection = inventory.Ship(picks["id"].AsString());
                break;
            default:
                throw new ArgumentException($"unknown action '{action}'");
        }

        // The names of the rejections are the same on both sides.
        _lastOutcome = rejection?.ToString() ?? "Accepted";
    }

    public QuintRecord Project() => new(
        ("onHand", PerProduct(inventory.OnHand)),
        ("available", PerProduct(inventory.Available)),
        ("reservations", new QuintMap(inventory.Reservations.Select(r => ((QuintValue)r.Id, Reservation(r))))),
        ("lastOutcome", new QuintVariant(_lastOutcome)));

    private static QuintMap PerProduct(Func<string, long> units) =>
        new(s_products.Select(product => ((QuintValue)product, (QuintValue)units(product))));

    private static QuintValue Reservation(Reservation reservation) => new QuintRecord(
        ("product", reservation.Product),
        ("quantity", reservation.Quantity),
        // The names of the statuses are the same on both sides, too.
        ("status", new QuintVariant(reservation.Status.ToString())));
}
