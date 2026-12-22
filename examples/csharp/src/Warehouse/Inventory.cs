namespace Warehouse;

/// <summary>An inventory that reserves stock for customers.</summary>
/// <remarks>
/// This is ordinary domain code. It does not know that a Quint specification exists. The driver in
/// <c>tests/Warehouse.Driver</c> connects the two.
/// </remarks>
public sealed partial class Inventory
{
    private readonly Dictionary<string, Stock> _stock = [];
    private readonly Dictionary<string, Reservation> _reservations = [];

    /// <summary>Every reservation ever accepted.</summary>
    public IReadOnlyCollection<Reservation> Reservations => _reservations.Values;

    /// <summary>Units in the warehouse, reserved or not.</summary>
    public long OnHand(string product) => StockOf(product).OnHand;

    /// <summary>Units that a new reservation can take.</summary>
    public long Available(string product) => StockOf(product).Available;

    public void Receive(string product, int quantity)
    {
        ArgumentOutOfRangeException.ThrowIfNegativeOrZero(quantity);
        var stock = StockOf(product);
        _stock[product] = new Stock(stock.OnHand + quantity, stock.Available + quantity);
    }

    /// <summary>Sets units aside under an identifier that the caller chooses.</summary>
    /// <returns>The reason for a rejection, or <c>null</c> if the request was accepted.</returns>
    public Rejection? Reserve(string id, string product, int quantity)
    {
        ArgumentOutOfRangeException.ThrowIfNegativeOrZero(quantity);
        if (_reservations.ContainsKey(id))
        {
            return Rejection.DuplicateReservation;
        }

        var stock = StockOf(product);
        if (quantity > stock.Available)
        {
            return Rejection.InsufficientStock;
        }

        _stock[product] = stock with { Available = stock.Available - quantity };
        _reservations[id] = new Reservation(id, product, quantity, ReservationStatus.Open);
        return null;
    }

    /// <summary>Gives the units of an open reservation back.</summary>
    /// <returns>The reason for a rejection, or <c>null</c> if the request was accepted.</returns>
    public Rejection? Cancel(string id)
    {
        if (!_reservations.TryGetValue(id, out var reservation))
        {
            return Rejection.UnknownReservation;
        }

        if (reservation.Status != ReservationStatus.Open)
        {
            return Rejection.ReservationClosed;
        }

        ReturnUnits(reservation);
        return null;
    }

    /// <summary>Sends the units of an open reservation to the customer.</summary>
    /// <returns>The reason for a rejection, or <c>null</c> if the request was accepted.</returns>
    public Rejection? Ship(string id)
    {
        if (!_reservations.TryGetValue(id, out var reservation))
        {
            return Rejection.UnknownReservation;
        }

        if (reservation.Status != ReservationStatus.Open)
        {
            return Rejection.ReservationClosed;
        }

        var stock = StockOf(reservation.Product);
        _stock[reservation.Product] = stock with { OnHand = stock.OnHand - reservation.Quantity };
        _reservations[id] = reservation with { Status = ReservationStatus.Shipped };
        return null;
    }

    private void ReturnUnits(Reservation reservation)
    {
        var stock = StockOf(reservation.Product);
        _stock[reservation.Product] = stock with { Available = stock.Available + reservation.Quantity };
        _reservations[reservation.Id] = reservation with { Status = ReservationStatus.Cancelled };
    }

    private Stock StockOf(string product) => _stock.GetValueOrDefault(product) ?? new Stock(0, 0);

    private sealed record Stock(long OnHand, long Available);
}
