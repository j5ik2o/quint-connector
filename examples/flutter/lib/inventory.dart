// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'package:meta/meta.dart';

enum ReservationStatus { open, cancelled, shipped }

/// Units of one product that are set aside for a customer.
typedef Reservation = ({String product, int quantity, ReservationStatus status});

enum RejectionReason {
  duplicateReservation,
  insufficientStock,
  unknownReservation,
  reservationClosed,
}

/// The inventory did not accept a request, and nothing changed.
class RequestRejectedException implements Exception {
  RequestRejectedException(this.reason);

  final RejectionReason reason;

  @override
  String toString() => 'request rejected: ${reason.name}';
}

/// An inventory that reserves stock for customers.
///
/// This is ordinary domain code. It does not know that a Quint specification
/// exists. It does not import Flutter either, so a plain Dart program can run it.
class Inventory {
  final _onHand = <String, int>{};
  final _available = <String, int>{};
  final _reservations = <String, Reservation>{};

  /// Units in the warehouse, reserved or not.
  int onHand(String product) => _onHand[product] ?? 0;

  /// Units that a new reservation can take.
  int available(String product) => _available[product] ?? 0;

  /// Every reservation ever accepted, by identifier.
  Map<String, Reservation> get reservations => Map.unmodifiable(_reservations);

  void receive(String product, int quantity) {
    _requirePositive(quantity);
    _onHand[product] = onHand(product) + quantity;
    _available[product] = available(product) + quantity;
  }

  /// Sets units aside under an identifier that the caller chooses.
  void reserve(String id, String product, int quantity) {
    _requirePositive(quantity);
    if (_reservations.containsKey(id)) {
      throw RequestRejectedException(RejectionReason.duplicateReservation);
    }
    if (quantity > available(product)) {
      throw RequestRejectedException(RejectionReason.insufficientStock);
    }
    _available[product] = available(product) - quantity;
    _reservations[id] = (product: product, quantity: quantity, status: ReservationStatus.open);
  }

  /// Gives the units of an open reservation back.
  void cancel(String id) {
    final reservation = _openReservation(id);
    giveBack(reservation);
    _close(id, reservation, ReservationStatus.cancelled);
  }

  /// Sends the units of an open reservation to the customer.
  void ship(String id) {
    final reservation = _openReservation(id);
    _onHand[reservation.product] = onHand(reservation.product) - reservation.quantity;
    _close(id, reservation, ReservationStatus.shipped);
  }

  @protected
  void giveBack(Reservation reservation) {
    _available[reservation.product] = available(reservation.product) + reservation.quantity;
  }

  Reservation _openReservation(String id) {
    final reservation = _reservations[id];
    if (reservation == null) {
      throw RequestRejectedException(RejectionReason.unknownReservation);
    }
    if (reservation.status != ReservationStatus.open) {
      throw RequestRejectedException(RejectionReason.reservationClosed);
    }
    return reservation;
  }

  void _close(String id, Reservation reservation, ReservationStatus status) {
    _reservations[id] = (
      product: reservation.product,
      quantity: reservation.quantity,
      status: status,
    );
  }

  static void _requirePositive(int quantity) {
    if (quantity <= 0) {
      throw ArgumentError.value(quantity, 'quantity', 'must be positive');
    }
  }
}
