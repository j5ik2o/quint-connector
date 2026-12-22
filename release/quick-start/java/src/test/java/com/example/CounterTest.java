// SPDX-License-Identifier: Apache-2.0 OR MIT
package com.example;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import io.github.j5ik2o.quint.connector.junit.QuintReplay;
import io.github.j5ik2o.quint.connector.junit.ReplayFailedError;
import java.nio.file.Path;
import org.junit.jupiter.api.Test;

class CounterTest {
  private static final Path TRACES = Path.of("src/test/resources/traces");

  @Test
  void theCounterFollowsTheSpecification() {
    assertEquals(10, QuintReplay.withDriver(CounterDriver.class).replayFiles(TRACES).traces().size());
  }

  @Test
  void theReplayFindsABug() {
    QuintReplay replay = QuintReplay.withDriver(CounterDriver.class, "bug");
    ReplayFailedError error = assertThrows(ReplayFailedError.class, () -> replay.replayFiles(TRACES));
    assertEquals(
        "trace 0 step 3 action Increment: field count diverged: expected 0, actual 1", error.getMessage());
  }
}
