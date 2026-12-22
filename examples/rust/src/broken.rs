//! A deliberately wrong `cancel`, to show that the replay finds a real bug.

use super::{Inventory, Rejection, ReservationStatus};

/// Like [`Inventory::cancel`], but it refuses only shipped reservations.
/// A client that retries a cancellation gets the units returned twice.
///
/// # Errors
///
/// Refuses an unknown reservation, and one that is already shipped.
///
/// # Panics
///
/// Panics if the reserved product was never received, which `reserve` rules
/// out.
pub fn cancel(inventory: &mut Inventory, id: &str) -> Result<(), Rejection> {
  let reservation = inventory.reservations.get_mut(id).ok_or(Rejection::UnknownReservation)?;
  if reservation.status == ReservationStatus::Shipped {
    return Err(Rejection::ReservationClosed);
  }
  reservation.status = ReservationStatus::Cancelled;
  let Some(stock) = inventory.stock.get_mut(&reservation.product) else {
    panic!("a reservation always refers to received stock");
  };
  stock.available += u64::from(reservation.quantity.get());
  Ok(())
}
