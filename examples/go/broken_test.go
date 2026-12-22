package inventory

// brokenCancel has a deliberate bug, to show that the replay finds a real one. It refuses only shipped reservations.
// A client that retries a cancellation gets the units returned twice.
func brokenCancel(i *Inventory, id string) error {
	reservation, exists := i.reservations[id]
	if !exists {
		return ErrUnknownReservation
	}
	if reservation.Status == Shipped {
		return ErrReservationClosed
	}
	i.available[reservation.Product] += reservation.Quantity
	i.close(id, Cancelled)
	return nil
}
