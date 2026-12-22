// SPDX-License-Identifier: Apache-2.0 OR MIT
package com.example.inventory;

import com.example.inventory.RequestRejectedException.Reason;

/**
 * An inventory with a deliberate bug, to show that the replay finds a real one.
 *
 * <p>{@code cancel} refuses only shipped reservations. A client that retries a cancellation gets
 * the units returned twice.
 */
class BrokenInventory extends Inventory {
  @Override
  public void cancel(String id) {
    Reservation reservation = reservations.get(id);
    if (reservation == null) {
      throw new RequestRejectedException(Reason.UNKNOWN_RESERVATION);
    }
    if (reservation.status() == ReservationStatus.SHIPPED) {
      throw new RequestRejectedException(Reason.RESERVATION_CLOSED);
    }
    stock.put(reservation.product(), stockOf(reservation.product()).add(0, reservation.quantity()));
    reservations.put(id, reservation.withStatus(ReservationStatus.CANCELLED));
  }
}
