using QuintConnector;
using Warehouse;
using Warehouse.Driver;

// The negative control passes --broken-cancel. Your own driver needs only one cancel.
Func<Inventory, string, Rejection?> cancel = args switch
{
    [] => (inventory, id) => inventory.Cancel(id),
    ["--broken-cancel"] => (inventory, id) => inventory.BrokenCancel(id),
    _ => throw new ArgumentException($"unknown arguments: {string.Join(' ', args)}"),
};

// `init` runs at the start of every trace, so each trace gets a new, empty inventory. The specification picks
// nothing in `init`.
DriverHost.Run(InventoryDriver.Config, init: _ => new InventoryDriver(new Inventory(), cancel));
