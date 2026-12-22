// SPDX-License-Identifier: Apache-2.0 OR MIT
package com.example.inventory;

/** Units of one product that are set aside for a customer. */
public record Reservation(String product, int quantity, ReservationStatus status) {
  Reservation withStatus(ReservationStatus newStatus) {
    return new Reservation(product, quantity, newStatus);
  }
}
