// SPDX-License-Identifier: Apache-2.0 OR MIT
package com.example.metering;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import io.github.j5ik2o.quint.connector.junit.QuintReplay;
import io.github.j5ik2o.quint.connector.junit.ReplayFailedError;
import io.github.j5ik2o.quint.connector.junit.ReplayPass;
import java.io.File;
import java.nio.file.Path;
import java.util.List;
import java.util.Set;
import java.util.TreeSet;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.json.JsonMapper;

/** Replays the traces against the C meter and the Java server together. */
class MeteringReplayTest {
  private static final Path TRACES = Path.of("traces");
  private static final String SIMULATOR = System.getProperty("meter.simulator");

  @Test
  void theMeterAndTheServerFollowTheSpecification() {
    ReplayPass pass = QuintReplay.withDriver(MeteringDriver.class, SIMULATOR).replayFiles(TRACES);

    // The call above fails the test if a state differs. This makes sure that no trace is missing.
    assertEquals(
        List.of(new ReplayPass.Trace(0, 30), new ReplayPass.Trace(1, 30), new ReplayPass.Trace(2, 30)),
        pass.traces());
  }

  @Test
  void addingARepeatedReportTwiceIsCaught() {
    QuintReplay broken =
        QuintReplay.withDriver(MeteringDriver.class, SIMULATOR, MeteringDriver.BROKEN);

    ReplayFailedError error =
        assertThrows(ReplayFailedError.class, () -> broken.replayFiles(TRACES));

    assertEquals(
        "trace 0 step 20 action DeliverDuplicate: field server diverged: "
            + "expected {connected: true, lastReportAt: 8, lastSequence: 2, totalUnits: 5}, "
            + "actual {connected: true, lastReportAt: 8, lastSequence: 1, totalUnits: 8}",
        error.getMessage());
  }

  @Test
  void theTracesCoverEveryAction() {
    Set<String> covered = new TreeSet<>();
    for (File trace : TRACES.toFile().listFiles((directory, name) -> name.endsWith(".itf.json"))) {
      for (JsonNode state : new JsonMapper().readTree(trace).required("states")) {
        covered.add(state.required("mbt::actionTaken").stringValue());
      }
    }
    covered.remove("init");

    assertEquals(new TreeSet<>(MeteringDriver.CONFIG.knownActions()), covered);
  }
}
