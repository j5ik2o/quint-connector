// Scenarios for `quint test`. Each run is one concrete example of a requirement.

module metering_test {
  import metering.* from "./metering"

  pure def report(sequence: int, units: int): Message = Report({ sequence: sequence, units: units })
  pure def ack(sequence: int): Message = Ack({ sequence: sequence })

  // Report 1, of 3 units, arrived at the server. Its acknowledgement is in transit.
  run firstReportArrived = init.then(send(3)).then(deliverReport(0))

  run reportIsAddedAndAcknowledgedTest =
    firstReportArrived
      .expect(server.totalUnits == 3 and network == List(ack(1)))
      .then(acknowledge(0))
      .expect(meter == { connected: true, sequence: 1, pendingUnits: 0, timer: Stopped })

  // R1
  run oneReportAtATimeTest = firstReportArrived.then(send(1)).fail()

  // R2, R3
  run lostAckMakesADuplicateTest =
    firstReportArrived
      .then(drop(0))
      .then(PassTime)
      .then(TimeOut)
      .then(Retransmit)
      .expect(network == List(report(1, 3)))
      .then(deliverDuplicate(0))
      .expect(server.totalUnits == 3 and network == List(ack(1)))

  // R4
  run timeOutAfterTwoSecondsTest =
    init
      .then(send(3))
      .then(PassTime)
      .expect(meter.timer == AckDue(2))
      .then(TimeOut)
      .expect(now == 2 and meter.timer == RetryDue(3))
      .then(Retransmit)
      .expect(now == 3 and meter.timer == AckDue(5) and network == List(report(1, 3), report(1, 3)))

  run timeOutCannotBeSkippedTest = init.then(send(3)).then(PassTime).then(PassTime).fail()

  // R5
  run staleAckIsIgnoredTest =
    firstReportArrived
      .then(repeat(0))
      .then(acknowledge(0))
      .then(send(2))
      .then(deliverStaleAck(0))
      .expect(meter.pendingUnits == 2 and network == List(report(2, 2)))

  // R6
  run reconnectionSendsAgainTest =
    init
      .then(send(3))
      .then(Disconnect)
      .expect(network == List() and meter.timer == Stopped and not(server.connected))
      .then(PassTime)
      .then(Reconnect)
      .expect(network == List(report(1, 3)) and meter.timer == AckDue(3) and server.connected)

  // R7
  run serverRemembersTheTimeOfTheLastReportTest =
    init.then(send(3)).then(PassTime).then(deliverReport(0)).expect(server.lastReportAt == 1)
}
