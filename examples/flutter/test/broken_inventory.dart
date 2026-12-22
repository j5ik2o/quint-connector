// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'package:inventory/inventory.dart';

/// An inventory with a deliberate bug, to show that the replay finds a real one.
///
/// [cancel] refuses only shipped reservations. A client that retries a
/// cancellation gets the units returned twice.
class BrokenInventory extends Inventory {
  @override
  void cancel(String id) {
    final reservation = reservations[id];
    if (reservation != null && reservation.status == ReservationStatus.cancelled) {
      giveBack(reservation);
    } else {
      super.cancel(id);
    }
  }
}
