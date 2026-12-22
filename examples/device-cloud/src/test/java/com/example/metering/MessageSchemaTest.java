// SPDX-License-Identifier: Apache-2.0 OR MIT
package com.example.metering;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.time.Instant;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

/**
 * Checks both components against {@code messages.schema.json}. {@link MeteringDriver} makes the same
 * check for every message in the replay.
 */
class MessageSchemaTest {
  private final MeterServer server = new MeterServer(() -> Instant.EPOCH);

  @Test
  void bothComponentsSendValidMessages() throws Exception {
    MessageSchema schema = MessageSchema.load();
    try (MeterProcess meter = new MeterProcess(System.getProperty("meter.simulator"))) {
      List<String> sent = meter.send("{\"type\":\"measure\",\"units\":1000}");

      assertEquals(1, sent.size());
      String ack = server.receive(schema.check(sent.get(0)));
      meter.send(schema.check(ack));

      assertEquals(1000, server.totalUnits());
      assertEquals(0, meter.state().required("pendingUnits").intValue());
    }
  }

  @ParameterizedTest
  @ValueSource(
      strings = {
        "{}",
        "{\"type\":\"report\",\"sequence\":1}",
        "{\"type\":\"report\",\"sequence\":0,\"units\":1}",
        "{\"type\":\"report\",\"sequence\":9007199254740992,\"units\":1}",
        "{\"type\":\"report\",\"sequence\":1,\"units\":0}",
        "{\"type\":\"report\",\"sequence\":1,\"units\":1001}",
        "{\"type\":\"report\",\"sequence\":1,\"units\":\"1\"}",
        "{\"type\":\"report\",\"sequence\":1,\"units\":1.5}",
        "{\"type\":\"report\",\"sequence\":1,\"units\":1,\"extra\":true}",
        "{\"type\":\"state\",\"sequence\":1,\"units\":1}",
      })
  void theSchemaAndTheServerRefuseTheSameReports(String message) throws Exception {
    MessageSchema schema = MessageSchema.load();

    assertThrows(IllegalArgumentException.class, () -> schema.check(message));
    assertThrows(IllegalArgumentException.class, () -> server.receive(message));
  }
}
