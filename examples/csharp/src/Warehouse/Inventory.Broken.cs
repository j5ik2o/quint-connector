namespace Warehouse;

// Only for the negative control of the sample. Your own code does not need this file.
public sealed partial class Inventory
{
    /// <summary>
    /// A deliberately wrong <see cref="Cancel"/>, to show that the replay finds a real bug. It refuses only shipped
    /// reservations, so a client that retries a cancellation gets the units returned twice.
    /// </summary>
    public Rejection? BrokenCancel(string id)
    {
        if (!_reservations.TryGetValue(id, out var reservation))
        {
            return Rejection.UnknownReservation;
        }

        if (reservation.Status == ReservationStatus.Shipped)
        {
            return Rejection.ReservationClosed;
        }

        ReturnUnits(reservation);
        return null;
    }
}
