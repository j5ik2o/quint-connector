// Inventory reservation: the behaviour that every language sample implements.
//
// Requirements
//   R1. The warehouse starts with no stock and no reservations.
//   R2. Receiving adds units of one product to the stock on hand. The new
//       units are available for reservation.
//   R3. Reserving sets units aside under an identifier that the caller
//       chooses. The units stay on hand but are no longer available.
//       - An identifier that was used before is rejected, whatever happened
//         to that reservation. This check comes first.
//       - A quantity greater than the available stock is rejected.
//   R4. Cancelling an open reservation makes its units available again.
//   R5. Shipping an open reservation removes its units from the stock on hand.
//   R6. Cancelling or shipping is rejected when the identifier is unknown, or
//       when the reservation is already cancelled or shipped.
//   R7. A rejected request changes no stock and no reservation. The caller
//       learns the reason.

module inventory {
  type Status = Open | Cancelled | Shipped

  type Reservation = { product: str, quantity: int, status: Status }

  // What the caller learns from the last request.
  type Outcome =
    | NoRequest
    | Accepted
    | DuplicateReservation
    | InsufficientStock
    | UnknownReservation
    | ReservationClosed

  // Small sets make interesting collisions likely within a short trace.
  pure val PRODUCTS = Set("keyboard", "mouse")
  pure val RESERVATION_IDS = Set("r1", "r2", "r3")
  pure val QUANTITIES = 1.to(3)

  // Units in the warehouse, reserved or not.
  var onHand: str -> int
  // Units that a new reservation can take.
  var available: str -> int
  // Every reservation ever accepted, by identifier.
  var reservations: str -> Reservation
  var lastOutcome: Outcome

  action init = all {
    onHand' = PRODUCTS.mapBy(_ => 0),
    available' = PRODUCTS.mapBy(_ => 0),
    reservations' = Map(),
    lastOutcome' = NoRequest,
  }

  // --- What each request does ---

  action receive(product: str, quantity: int): bool = all {
    onHand' = onHand.setBy(product, n => n + quantity),
    available' = available.setBy(product, n => n + quantity),
    reservations' = reservations,
    lastOutcome' = Accepted,
  }

  action reserve(id: str, product: str, quantity: int): bool =
    if (reservations.keys().contains(id)) reject(DuplicateReservation)
    else if (quantity > available.get(product)) reject(InsufficientStock)
    else all {
      onHand' = onHand,
      available' = available.setBy(product, n => n - quantity),
      reservations' = reservations.put(id, { product: product, quantity: quantity, status: Open }),
      lastOutcome' = Accepted,
    }

  action cancel(id: str): bool =
    if (not(reservations.keys().contains(id))) reject(UnknownReservation)
    else if (reservations.get(id).status != Open) reject(ReservationClosed)
    else {
      val reservation = reservations.get(id)
      all {
        onHand' = onHand,
        available' = available.setBy(reservation.product, n => n + reservation.quantity),
        reservations' = reservations.put(id, { ...reservation, status: Cancelled }),
        lastOutcome' = Accepted,
      }
    }

  action ship(id: str): bool =
    if (not(reservations.keys().contains(id))) reject(UnknownReservation)
    else if (reservations.get(id).status != Open) reject(ReservationClosed)
    else {
      val reservation = reservations.get(id)
      all {
        onHand' = onHand.setBy(reservation.product, n => n - reservation.quantity),
        available' = available,
        reservations' = reservations.put(id, { ...reservation, status: Shipped }),
        lastOutcome' = Accepted,
      }
    }

  action reject(reason: Outcome): bool = all {
    onHand' = onHand,
    available' = available,
    reservations' = reservations,
    lastOutcome' = reason,
  }

  // --- The requests a trace can contain, with arguments chosen by Quint ---

  action Receive = {
    nondet product = PRODUCTS.oneOf()
    nondet quantity = QUANTITIES.oneOf()
    receive(product, quantity)
  }

  action Reserve = {
    nondet id = RESERVATION_IDS.oneOf()
    nondet product = PRODUCTS.oneOf()
    nondet quantity = QUANTITIES.oneOf()
    reserve(id, product, quantity)
  }

  action Cancel = {
    nondet id = RESERVATION_IDS.oneOf()
    cancel(id)
  }

  action Ship = {
    nondet id = RESERVATION_IDS.oneOf()
    ship(id)
  }

  action step = any {
    Receive,
    Reserve,
    Cancel,
    Ship,
  }

  // --- Invariants: true in every reachable state ---

  // Units of one product held by open reservations.
  def reserved(product: str): int =
    reservations.keys().fold(0, (sum, id) => {
      val r = reservations.get(id)
      if (r.product == product and r.status == Open) sum + r.quantity else sum
    })

  // No customer is promised a unit that is not in the warehouse.
  val reservedWithinOnHand = PRODUCTS.forall(p => reserved(p) <= onHand.get(p))

  // Every unit on hand is either available or reserved, never both.
  val stockBalances = PRODUCTS.forall(p => onHand.get(p) == available.get(p) + reserved(p))
}
