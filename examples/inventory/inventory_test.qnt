// Scenarios for `quint test`. Each run is one concrete example of a requirement.

module inventory_test {
  import inventory.* from "./inventory"

  // The part of the state that a rejected request must not change (R7).
  def stateIs(outcome: Outcome, keyboardsOnHand: int, keyboardsAvailable: int): bool = and {
    lastOutcome == outcome,
    onHand == Map("keyboard" -> keyboardsOnHand, "mouse" -> 0),
    available == Map("keyboard" -> keyboardsAvailable, "mouse" -> 0),
  }

  def statusIs(id: str, status: Status): bool =
    reservations.keys().contains(id) and reservations.get(id).status == status

  // 5 keyboards received, 3 of them reserved as "r1".
  run threeOfFiveReserved =
    init.then(receive("keyboard", 5)).then(reserve("r1", "keyboard", 3))

  run startsEmptyTest =
    init.expect(stateIs(NoRequest, 0, 0) and reservations == Map())

  run reserveKeepsUnitsOnHandTest =
    threeOfFiveReserved.expect(stateIs(Accepted, 5, 2) and statusIs("r1", Open))

  run cancelReturnsUnitsTest =
    threeOfFiveReserved
      .then(cancel("r1"))
      .expect(stateIs(Accepted, 5, 5) and statusIs("r1", Cancelled))

  run shipRemovesUnitsTest =
    threeOfFiveReserved
      .then(ship("r1"))
      .expect(stateIs(Accepted, 2, 2) and statusIs("r1", Shipped))

  run rejectsMoreThanAvailableTest =
    threeOfFiveReserved
      .then(reserve("r2", "keyboard", 3))
      .expect(stateIs(InsufficientStock, 5, 2) and reservations.keys() == Set("r1"))

  run acceptsExactlyWhatIsAvailableTest =
    threeOfFiveReserved
      .then(reserve("r2", "keyboard", 2))
      .expect(stateIs(Accepted, 5, 0) and statusIs("r2", Open))

  // The identifier check comes before the stock check, and a closed
  // reservation still owns its identifier.
  run rejectsReusedIdentifierTest =
    threeOfFiveReserved
      .then(reserve("r1", "keyboard", 9))
      .expect(stateIs(DuplicateReservation, 5, 2) and statusIs("r1", Open))
      .then(cancel("r1"))
      .then(reserve("r1", "keyboard", 1))
      .expect(stateIs(DuplicateReservation, 5, 5) and statusIs("r1", Cancelled))

  run rejectsUnknownReservationTest =
    threeOfFiveReserved
      .then(cancel("r2"))
      .expect(stateIs(UnknownReservation, 5, 2))
      .then(ship("r2"))
      .expect(stateIs(UnknownReservation, 5, 2) and reservations.keys() == Set("r1"))

  run rejectsClosingCancelledReservationTest =
    threeOfFiveReserved
      .then(cancel("r1"))
      .then(cancel("r1"))
      .expect(stateIs(ReservationClosed, 5, 5) and statusIs("r1", Cancelled))
      .then(ship("r1"))
      .expect(stateIs(ReservationClosed, 5, 5) and statusIs("r1", Cancelled))

  run rejectsClosingShippedReservationTest =
    threeOfFiveReserved
      .then(ship("r1"))
      .then(cancel("r1"))
      .expect(stateIs(ReservationClosed, 2, 2) and statusIs("r1", Shipped))
      .then(ship("r1"))
      .expect(stateIs(ReservationClosed, 2, 2) and statusIs("r1", Shipped))
}
