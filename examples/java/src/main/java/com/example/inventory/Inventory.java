// SPDX-License-Identifier: Apache-2.0 OR MIT
package com.example.inventory;

import com.example.inventory.RequestRejectedException.Reason;
import java.util.Collections;
import java.util.HashMap;
import java.util.Map;

/**
 * An inventory that reserves stock for customers.
 *
 * <p>This is ordinary domain code. It does not know that a Quint specification exists. {@code
 * InventoryDriver} in the test sources connects the two.
 */
public class Inventory {
  private static final Stock EMPTY = new Stock(0, 0);

  final Map<String, Stock> stock = new HashMap<>();
  final Map<String, Reservation> reservations = new HashMap<>();

  record Stock(long onHand, long available) {
    Stock add(long onHandUnits, long availableUnits) {
      return new Stock(onHand + onHandUnits, available + availableUnits);
    }
  }

  public void receive(String product, int quantity) {
    requirePositive(quantity);
    stock.put(product, stockOf(product).add(quantity, quantity));
  }

  /** Sets units aside under an identifier that the caller chooses. */
  public void reserve(String id, String product, int quantity) {
    requirePositive(quantity);
    if (reservations.containsKey(id)) {
      throw new RequestRejectedException(Reason.DUPLICATE_RESERVATION);
    }
    if (quantity > available(product)) {
      throw new RequestRejectedException(Reason.INSUFFICIENT_STOCK);
    }
    stock.put(product, stockOf(product).add(0, -quantity));
    reservations.put(id, new Reservation(product, quantity, ReservationStatus.OPEN));
  }

  /** Gives the units of an open reservation back. */
  public void cancel(String id) {
    Reservation reservation = openReservation(id);
    stock.put(reservation.product(), stockOf(reservation.product()).add(0, reservation.quantity()));
    reservations.put(id, reservation.withStatus(ReservationStatus.CANCELLED));
  }

  /** Sends the units of an open reservation to the customer. */
  public void ship(String id) {
    Reservation reservation = openReservation(id);
    stock.put(reservation.product(), stockOf(reservation.product()).add(-reservation.quantity(), 0));
    reservations.put(id, reservation.withStatus(ReservationStatus.SHIPPED));
  }

  /** Units in the warehouse, reserved or not. */
  public long onHand(String product) {
    return stockOf(product).onHand();
  }

  /** Units that a new reservation can take. */
  public long available(String product) {
    return stockOf(product).available();
  }

  /** Every reservation ever accepted, by identifier. */
  public Map<String, Reservation> reservations() {
    return Collections.unmodifiableMap(reservations);
  }

  private Reservation openReservation(String id) {
    Reservation reservation = reservations.get(id);
    if (reservation == null) {
      throw new RequestRejectedException(Reason.UNKNOWN_RESERVATION);
    }
    if (reservation.status() != ReservationStatus.OPEN) {
      throw new RequestRejectedException(Reason.RESERVATION_CLOSED);
    }
    return reservation;
  }

  Stock stockOf(String product) {
    return stock.getOrDefault(product, EMPTY);
  }

  private static void requirePositive(int quantity) {
    if (quantity <= 0) {
      throw new IllegalArgumentException("the quantity must be positive, got " + quantity);
    }
  }
}
