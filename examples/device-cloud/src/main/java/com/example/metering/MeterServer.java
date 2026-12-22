// SPDX-License-Identifier: Apache-2.0 OR MIT
package com.example.metering;

import java.time.Instant;
import java.time.InstantSource;
import java.util.Optional;
import tools.jackson.core.JacksonException;
import tools.jackson.databind.DeserializationFeature;
import tools.jackson.databind.MapperFeature;
import tools.jackson.databind.json.JsonMapper;

/**
 * Adds up the usage that a water meter reports.
 *
 * <p>This is ordinary server code. It does not know that a Quint specification exists. {@code
 * MeteringDriver} in the test sources connects the two.
 *
 * <p>It keeps the state of one connection and is not safe for use by several threads.
 */
public class MeterServer {
  private static final int MAX_UNITS = 1000;
  /** The largest integer that every JSON library can read exactly. */
  private static final long MAX_SEQUENCE = 9_007_199_254_740_991L;

  private static final JsonMapper JSON =
      JsonMapper.builder()
          .enable(DeserializationFeature.FAIL_ON_UNKNOWN_PROPERTIES)
          .enable(DeserializationFeature.FAIL_ON_MISSING_CREATOR_PROPERTIES)
          .disable(DeserializationFeature.ACCEPT_FLOAT_AS_INT)
          .disable(MapperFeature.ALLOW_COERCION_OF_SCALARS)
          .build();

  private record Report(String type, long sequence, int units) {}

  private record Ack(String type, long sequence) {}

  private final InstantSource clock;
  private boolean connected = true;
  private long lastSequence;
  private long totalUnits;
  private Optional<Instant> lastReportAt = Optional.empty();

  public MeterServer(InstantSource clock) {
    this.clock = clock;
  }

  public void meterConnected() {
    connected = true;
  }

  public void meterDisconnected() {
    connected = false;
  }

  /**
   * Handles one message from the meter and returns the answer. The meter sends a report again until
   * an answer arrives, so a repeated report gets an answer too.
   *
   * @throws IllegalArgumentException if the message is not a report
   */
  public String receive(String message) {
    Report report = parse(message);
    lastReportAt = Optional.of(clock.instant());
    if (!isApplied(report.sequence())) {
      lastSequence = report.sequence();
      totalUnits += report.units();
    }
    return JSON.writeValueAsString(new Ack("ack", report.sequence()));
  }

  /** The meter numbers its reports, so a number that is not higher is a repetition. */
  boolean isApplied(long sequence) {
    return sequence <= lastSequence;
  }

  public boolean isConnected() {
    return connected;
  }

  /** The number of the last report in the total, or 0. */
  public long lastSequence() {
    return lastSequence;
  }

  public long totalUnits() {
    return totalUnits;
  }

  public Optional<Instant> lastReportAt() {
    return lastReportAt;
  }

  private static Report parse(String message) {
    Report report;
    try {
      report = JSON.readValue(message, Report.class);
    } catch (JacksonException e) {
      throw new IllegalArgumentException("not a report: " + message, e);
    }
    if (report == null
        || !"report".equals(report.type())
        || report.sequence() < 1
        || report.sequence() > MAX_SEQUENCE
        || report.units() < 1
        || report.units() > MAX_UNITS) {
      throw new IllegalArgumentException("not a valid report: " + message);
    }
    return report;
  }
}
