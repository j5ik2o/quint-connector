namespace Warehouse;

public enum ReservationStatus
{
    Open,
    Cancelled,
    Shipped,
}

public sealed record Reservation(string Id, string Product, int Quantity, ReservationStatus Status);

/// <summary>Why the inventory refused a request. A refused request changes nothing.</summary>
public enum Rejection
{
    /// <summary>The reservation identifier was already used.</summary>
    DuplicateReservation,

    /// <summary>Not enough stock is available.</summary>
    InsufficientStock,

    /// <summary>No reservation has this identifier.</summary>
    UnknownReservation,

    /// <summary>The reservation is already cancelled or shipped.</summary>
    ReservationClosed,
}
