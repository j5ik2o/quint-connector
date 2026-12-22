// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'package:inventory/inventory.dart';
import 'package:quint_connector/quint_connector.dart';

import 'broken_inventory.dart';

/// The program that quint-connector starts. `init` creates a new driver, with a
/// new inventory, for every trace.
Future<void> main(List<String> arguments) => runDriver(
  compareFields: ['onHand', 'available', 'reservations', 'lastOutcome'],
  knownActions: ['Receive', 'Reserve', 'Cancel', 'Ship'],
  init: (picks) =>
      InventoryDriver(arguments.contains('--broken') ? BrokenInventory() : Inventory()),
);

/// Translates between the Quint specification and [Inventory].
///
/// The driver decides nothing about inventories. It calls the implementation,
/// remembers what the implementation answered, and shows the result in the shape
/// of the specification state.
class InventoryDriver extends Driver {
  InventoryDriver(this._inventory);

  /// The products of the specification (`PRODUCTS` in `inventory.qnt`).
  static const _products = ['keyboard', 'mouse'];

  final Inventory _inventory;

  /// The answer to the last request, as a variant of `Outcome` in the specification.
  String _lastOutcome = 'NoRequest';

  @override
  void step(String action, Picks picks) {
    try {
      switch (action) {
        case 'Receive':
          _inventory.receive(_product(picks), _quantity(picks));
        case 'Reserve':
          _inventory.reserve(_id(picks), _product(picks), _quantity(picks));
        case 'Cancel':
          _inventory.cancel(_id(picks));
        case 'Ship':
          _inventory.ship(_id(picks));
        default:
          throw ArgumentError.value(action, 'action');
      }
      _lastOutcome = 'Accepted';
    } on RequestRejectedException catch (rejection) {
      // A rejection is an answer to compare, not a driver error. Other exceptions
      // fail the replay.
      _lastOutcome = _outcome(rejection.reason);
    }
  }

  @override
  Map<String, QuintValue> project() => {
    'onHand': _perProduct(_inventory.onHand),
    'available': _perProduct(_inventory.available),
    'reservations': QuintMap({
      for (final MapEntry(key: id, value: reservation) in _inventory.reservations.entries)
        QuintString(id): QuintRecord({
          'product': QuintString(reservation.product),
          'quantity': QuintInteger.fromInt(reservation.quantity),
          'status': QuintVariant(_status(reservation.status)),
        }),
    }),
    'lastOutcome': QuintVariant(_lastOutcome),
  };

  // --- Reading the values that Quint picked ---

  static String _id(Picks picks) => picks['id'].asString();

  static String _product(Picks picks) => picks['product'].asString();

  /// Quint integers have no size limit, so a value that does not fit is an error.
  static int _quantity(Picks picks) => picks['quantity'].asInt();

  // --- Writing the implementation state as Quint values ---

  static QuintValue _perProduct(int Function(String product) units) => QuintMap({
    for (final product in _products) QuintString(product): QuintInteger.fromInt(units(product)),
  });

  static String _status(ReservationStatus status) => switch (status) {
    ReservationStatus.open => 'Open',
    ReservationStatus.cancelled => 'Cancelled',
    ReservationStatus.shipped => 'Shipped',
  };

  static String _outcome(RejectionReason reason) => switch (reason) {
    RejectionReason.duplicateReservation => 'DuplicateReservation',
    RejectionReason.insufficientStock => 'InsufficientStock',
    RejectionReason.unknownReservation => 'UnknownReservation',
    RejectionReason.reservationClosed => 'ReservationClosed',
  };
}
