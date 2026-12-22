// SPDX-License-Identifier: Apache-2.0 OR MIT
package com.example.inventory;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import io.github.j5ik2o.quint.connector.junit.QuintReplay;
import io.github.j5ik2o.quint.connector.junit.ReplayFailedError;
import io.github.j5ik2o.quint.connector.junit.ReplayPass;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;

/** Replays the shared inventory traces against the Java inventory. */
class InventoryReplayTest {
  private static final Path TRACES = Path.of("../inventory/traces");

  @Test
  void theInventoryFollowsTheSpecification() {
    ReplayPass pass = QuintReplay.withDriver(InventoryDriver.class).replayFiles(TRACES);

    // The call above fails the test if a state differs. This makes sure that no trace is missing.
    assertEquals(
        List.of(new ReplayPass.Trace(0, 20), new ReplayPass.Trace(1, 20), new ReplayPass.Trace(2, 20)),
        pass.traces());
  }

  @Test
  void cancellingTwiceIsCaughtWhenItReturnsTheUnitsTwice() {
    QuintReplay broken = QuintReplay.withDriver(InventoryDriver.class, InventoryDriver.BROKEN);

    ReplayFailedError error =
        assertThrows(ReplayFailedError.class, () -> broken.replayFiles(TRACES));

    assertEquals(
        "trace 0 step 15 action Cancel: field available diverged: "
            + "expected Map(\"keyboard\" -> 3, \"mouse\" -> 8), "
            + "actual Map(\"keyboard\" -> 3, \"mouse\" -> 9)",
        error.getMessage());
  }
}
