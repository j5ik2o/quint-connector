// A water meter reports usage to a server over a connection that loses and
// repeats messages.
//
// Requirements, written before any code:
//   R1. The meter reports usage in whole units. It numbers its reports from 1,
//       and sends a new report only after the server acknowledged the last one.
//   R2. The server adds the units of each report to the total exactly once,
//       however often the report arrives.
//   R3. The server acknowledges every report that arrives, also a repeated one,
//       because the first acknowledgement can be lost.
//   R4. When no acknowledgement arrives within 2 seconds, the meter stops
//       waiting (timeout). One second later it sends the same report again
//       (retransmission). It repeats this until an acknowledgement arrives.
//   R5. The meter ignores an acknowledgement for any other report.
//   R6. A disconnection loses all messages in transit and stops the timer. After
//       a reconnection, the meter sends an unacknowledged report at once.
//   R7. The server knows whether the meter is connected, and when the last
//       report arrived.
//
// Plain Quint, without the Choreo framework: there are only two parties, and a
// trace must name the action of every step, so that a driver can perform it.

module metering {
  // --- Messages. messages.schema.json defines how they look in JSON. ---

  type Message =
    | Report({ sequence: int, units: int })
    | Ack({ sequence: int })

  // --- The two components ---

  type Timer =
    | Stopped
    // The meter stops waiting for the acknowledgement at this time.
    | AckDue(int)
    // The meter sends the report again at this time.
    | RetryDue(int)

  type Meter = {
    connected: bool,
    // The number of the last report, 0 before the first one.
    sequence: int,
    // The units of the last report until it is acknowledged, otherwise 0.
    pendingUnits: int,
    timer: Timer,
  }

  type Server = {
    connected: bool,
    // The number of the last report that was added to the total.
    lastSequence: int,
    totalUnits: int,
    // When the last report arrived, 0 before the first one.
    lastReportAt: int,
  }

  pure val ACK_TIMEOUT = 2
  pure val RETRY_DELAY = 1
  pure val UNITS = 1.to(3)
  // The network repeats messages only below this size, to keep traces readable.
  pure val REPEAT_LIMIT = 4

  var meter: Meter
  var server: Server
  // Messages in transit, oldest first. The network can deliver any of them.
  var network: List[Message]
  // The time in seconds. Only PassTime, TimeOut, and Retransmit move it.
  var now: int
  // The units of every report ever made. No component has this list. It exists
  // only for the invariants.
  var reported: List[int]

  action init = all {
    meter' = { connected: true, sequence: 0, pendingUnits: 0, timer: Stopped },
    server' = { connected: true, lastSequence: 0, totalUnits: 0, lastReportAt: 0 },
    network' = List(),
    now' = 0,
    reported' = List(),
  }

  // --- What the components do ---

  pure def pendingReport(m: Meter): Message =
    Report({ sequence: m.sequence, units: m.pendingUnits })

  // Is this the acknowledgement that the meter needs?
  pure def isAwaitedAck(m: Meter, message: Message): bool =
    match message {
      | Report(_) => false
      | Ack(ack) => m.pendingUnits > 0 and ack.sequence == m.sequence
    }

  // Is this a report that the server has not added to the total?
  pure def isNewReport(s: Server, message: Message): bool =
    match message {
      | Report(report) => report.sequence > s.lastSequence
      | Ack(_) => false
    }

  pure def isReport(message: Message): bool =
    match message {
      | Report(_) => true
      | Ack(_) => false
    }

  pure def addReport(s: Server, message: Message): Server =
    match message {
      | Report(report) => {
          ...s,
          lastSequence: report.sequence,
          totalUnits: s.totalUnits + report.units,
        }
      | Ack(_) => s
    }

  pure def ackOf(message: Message): Message =
    match message {
      | Report(report) => Ack({ sequence: report.sequence })
      | Ack(_) => message
    }

  pure def without(messages: List[Message], index: int): List[Message] =
    messages.slice(0, index).concat(messages.slice(index + 1, messages.length()))

  // --- The meter ---

  action send(units: int): bool = all {
    meter.connected,
    meter.pendingUnits == 0,
    val nextMeter = {
      ...meter,
      sequence: meter.sequence + 1,
      pendingUnits: units,
      timer: AckDue(now + ACK_TIMEOUT),
    }
    all {
      meter' = nextMeter,
      network' = network.append(pendingReport(nextMeter)),
    },
    reported' = reported.append(units),
    server' = server,
    now' = now,
  }

  action Send = {
    nondet units = UNITS.oneOf()
    send(units)
  }

  // --- The network. Each action picks a message by its position. ---

  // A report that the server has not seen. The server adds it to the total.
  action deliverReport(index: int): bool = all {
    isNewReport(server, network[index]),
    receiveReport(index, addReport(server, network[index])),
  }

  // A report that the server has already added, because the meter sent it again
  // or the network repeated it. The server only acknowledges it.
  action deliverDuplicate(index: int): bool = all {
    isReport(network[index]),
    not(isNewReport(server, network[index])),
    receiveReport(index, server),
  }

  action receiveReport(index: int, nextServer: Server): bool = all {
    server' = { ...nextServer, lastReportAt: now },
    network' = network.without(index).append(ackOf(network[index])),
    meter' = meter,
    now' = now,
    reported' = reported,
  }

  // The acknowledgement that the meter needs.
  action acknowledge(index: int): bool = all {
    isAwaitedAck(meter, network[index]),
    receiveAck(index, { ...meter, pendingUnits: 0, timer: Stopped }),
  }

  // An acknowledgement that the meter does not wait for. It changes nothing.
  action deliverStaleAck(index: int): bool = all {
    not(isReport(network[index])),
    not(isAwaitedAck(meter, network[index])),
    receiveAck(index, meter),
  }

  action receiveAck(index: int, nextMeter: Meter): bool = all {
    meter' = nextMeter,
    network' = network.without(index),
    server' = server,
    now' = now,
    reported' = reported,
  }

  action drop(index: int): bool = changeNetwork(network.without(index))

  action repeat(index: int): bool = all {
    network.length() < REPEAT_LIMIT,
    changeNetwork(network.append(network[index])),
  }

  action changeNetwork(messages: List[Message]): bool = all {
    network' = messages,
    meter' = meter,
    server' = server,
    now' = now,
    reported' = reported,
  }

  action DeliverReport = {
    nondet index = network.indices().oneOf()
    deliverReport(index)
  }

  action DeliverDuplicate = {
    nondet index = network.indices().oneOf()
    deliverDuplicate(index)
  }

  action Acknowledge = {
    nondet index = network.indices().oneOf()
    acknowledge(index)
  }

  action DeliverStaleAck = {
    nondet index = network.indices().oneOf()
    deliverStaleAck(index)
  }

  action Drop = {
    nondet index = network.indices().oneOf()
    drop(index)
  }

  action Repeat = {
    nondet index = network.indices().oneOf()
    repeat(index)
  }

  // --- The connection ---

  action Disconnect = all {
    meter.connected,
    meter' = { ...meter, connected: false, timer: Stopped },
    server' = { ...server, connected: false },
    network' = List(),
    now' = now,
    reported' = reported,
  }

  action Reconnect = all {
    not(meter.connected),
    server' = { ...server, connected: true },
    if (meter.pendingUnits > 0) all {
      meter' = { ...meter, connected: true, timer: AckDue(now + ACK_TIMEOUT) },
      network' = network.append(pendingReport(meter)),
    } else all {
      meter' = { ...meter, connected: true },
      network' = network,
    },
    now' = now,
    reported' = reported,
  }

  // --- Time. One second passes in each of these actions. ---

  // Nothing is due.
  action PassTime = all {
    meter.timer != AckDue(now + 1),
    meter.timer != RetryDue(now + 1),
    tick(meter, network),
  }

  // The meter has waited long enough for the acknowledgement.
  action TimeOut = all {
    meter.timer == AckDue(now + 1),
    tick({ ...meter, timer: RetryDue(now + 1 + RETRY_DELAY) }, network),
  }

  // The meter sends the same report again.
  action Retransmit = all {
    meter.timer == RetryDue(now + 1),
    tick(
      { ...meter, timer: AckDue(now + 1 + ACK_TIMEOUT) },
      network.append(pendingReport(meter))
    ),
  }

  action tick(nextMeter: Meter, messages: List[Message]): bool = all {
    now' = now + 1,
    meter' = nextMeter,
    network' = messages,
    server' = server,
    reported' = reported,
  }

  action step = any {
    Send,
    DeliverReport,
    DeliverDuplicate,
    Acknowledge,
    DeliverStaleAck,
    Reconnect,
    PassTime,
    TimeOut,
    Retransmit,
    // The faults of the network share one choice. Otherwise most of a trace is
    // faults, and few reports arrive.
    any {
      Drop,
      Repeat,
      Disconnect,
    },
  }

  // --- Invariants: true in every reachable state ---

  // R2: the total holds each report once, although reports arrive repeatedly.
  val appliedOnce =
    server.totalUnits == reported.slice(0, server.lastSequence).foldl(0, (sum, units) => sum + units)

  // The meter never forgets a report that the server has not added.
  val nothingLost =
    server.lastSequence == meter.sequence
      or (meter.pendingUnits > 0 and server.lastSequence == meter.sequence - 1)

  // R4, R6: a connected meter with an unacknowledged report always has a timer
  // that is still to come, so it never waits forever.
  val neverStuck = match meter.timer {
    | Stopped => meter.pendingUnits == 0 or not(meter.connected)
    | AckDue(at) => at > now and meter.pendingUnits > 0 and meter.connected
    | RetryDue(at) => at > now and meter.pendingUnits > 0 and meter.connected
  }
}
