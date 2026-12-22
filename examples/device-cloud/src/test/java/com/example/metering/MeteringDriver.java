// SPDX-License-Identifier: Apache-2.0 OR MIT
package com.example.metering;

import io.github.j5ik2o.quint.connector.Driver;
import io.github.j5ik2o.quint.connector.DriverConfig;
import io.github.j5ik2o.quint.connector.DriverProcess;
import io.github.j5ik2o.quint.connector.Picks;
import io.github.j5ik2o.quint.connector.Value;
import java.io.IOException;
import java.time.Instant;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.json.JsonMapper;

/**
 * Controls the meter and the server, and plays the network and the clock between them.
 *
 * <p>The driver decides nothing. It does not know which report is a duplicate or when a timeout is
 * due. It moves the messages and the time as the action says, and shows what the components did.
 */
final class MeteringDriver implements Driver {
  /** Runs the broken server instead of the real one. */
  static final String BROKEN = "--broken";

  static final DriverConfig CONFIG =
      new DriverConfig(
          List.of("meter", "server", "network"),
          List.of(
              "Send",
              "DeliverReport",
              "DeliverDuplicate",
              "Acknowledge",
              "DeliverStaleAck",
              "Drop",
              "Repeat",
              "Disconnect",
              "Reconnect",
              "PassTime",
              "TimeOut",
              "Retransmit"));

  private static final JsonMapper JSON = new JsonMapper();

  private enum Recipient {
    METER,
    SERVER
  }

  /** A message on its way, exactly as the sender wrote it. */
  private record InTransit(Recipient recipient, String message) {}

  private final MessageSchema schema;
  private final MeterProcess meter;
  private final MeterServer server;
  private final List<InTransit> network = new ArrayList<>();

  /** The time for both components. Only an action moves it. */
  private Instant now = Instant.EPOCH;

  private MeteringDriver(String simulator, boolean broken) throws IOException {
    schema = MessageSchema.load();
    server = broken ? new BrokenMeterServer(() -> now) : new MeterServer(() -> now);
    meter = new MeterProcess(simulator);
  }

  // The first argument is the path of the meter program. `init` creates a new driver, with a new
  // server and a new meter process, for every trace.
  public static void main(String[] arguments) {
    boolean broken = List.of(arguments).contains(BROKEN);
    DriverProcess.run(CONFIG, picks -> new MeteringDriver(arguments[0], broken));
  }

  @Override
  public void step(String action, Picks picks) throws IOException {
    switch (action) {
      case "Send" ->
          transmitFromMeter("{\"type\":\"measure\",\"units\":" + picks.get("units").asInteger() + "}");
      // The specification names the result. For the network, each of these is one delivery.
      case "DeliverReport", "DeliverDuplicate", "Acknowledge", "DeliverStaleAck" ->
          deliver(network.remove(index(picks)));
      case "Drop" -> network.remove(index(picks));
      case "Repeat" -> network.add(network.get(index(picks)));
      case "Disconnect" -> {
        network.clear();
        server.meterDisconnected();
        transmitFromMeter("{\"type\":\"link\",\"up\":false}");
      }
      case "Reconnect" -> {
        server.meterConnected();
        transmitFromMeter("{\"type\":\"link\",\"up\":true}");
      }
      // One second passes. The meter decides whether something is due.
      case "PassTime", "TimeOut", "Retransmit" -> {
        now = now.plusSeconds(1);
        transmitFromMeter("{\"type\":\"time\",\"now\":" + now.getEpochSecond() + "}");
      }
      default -> throw new IllegalArgumentException("unknown action " + action);
    }
  }

  private static int index(Picks picks) {
    return picks.get("index").asIntExact();
  }

  private void deliver(InTransit delivery) throws IOException {
    switch (delivery.recipient()) {
      case METER -> transmitFromMeter(delivery.message());
      case SERVER -> transmit(Recipient.METER, server.receive(delivery.message()));
    }
  }

  /** Gives the meter an event, and puts the messages that it sends on the network. */
  private void transmitFromMeter(String event) throws IOException {
    for (String message : meter.send(event)) {
      transmit(Recipient.SERVER, message);
    }
  }

  /** Every message of both components passes here, so every message is checked. */
  private void transmit(Recipient recipient, String message) {
    network.add(new InTransit(recipient, schema.check(message)));
  }

  @Override
  public Map<String, Value> project() {
    return Map.of(
        "meter", meterState(meter.state()),
        "server", serverState(),
        "network", Value.list(network.stream().map(it -> message(it.message())).toList()));
  }

  @Override
  public void close() throws Exception {
    meter.close();
  }

  // --- Writing the state of the components as Quint values ---

  private static Value meterState(JsonNode state) {
    return Value.record(
        Map.of(
            "connected", Value.of(state.required("connected").booleanValue()),
            "sequence", integer(state, "sequence"),
            "pendingUnits", integer(state, "pendingUnits"),
            "timer", timer(state)));
  }

  private static Value timer(JsonNode state) {
    String timer = state.required("timer").stringValue();
    return switch (timer) {
      case "stopped" -> Value.variant("Stopped");
      case "ackDue" -> Value.variant("AckDue", integer(state, "timerAt"));
      case "retryDue" -> Value.variant("RetryDue", integer(state, "timerAt"));
      default -> throw new IllegalArgumentException("unknown timer " + timer);
    };
  }

  private Value serverState() {
    return Value.record(
        Map.of(
            "connected", Value.of(server.isConnected()),
            "lastSequence", Value.of(server.lastSequence()),
            "totalUnits", Value.of(server.totalUnits()),
            "lastReportAt",
                Value.of(server.lastReportAt().orElse(Instant.EPOCH).getEpochSecond())));
  }

  /** Reads a message in transit as a {@code Message} of the specification. */
  private static Value message(String text) {
    JsonNode json = JSON.readTree(text);
    String type = json.required("type").stringValue();
    return switch (type) {
      case "report" ->
          Value.variant(
              "Report",
              Value.record(
                  Map.of("sequence", integer(json, "sequence"), "units", integer(json, "units"))));
      case "ack" ->
          Value.variant("Ack", Value.record(Map.of("sequence", integer(json, "sequence"))));
      default -> throw new IllegalArgumentException("unknown message " + text);
    };
  }

  private static Value integer(JsonNode json, String field) {
    return Value.of(json.required(field).bigIntegerValue());
  }
}
