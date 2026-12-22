// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import java.util.Optional;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.CsvSource;
import org.junit.jupiter.params.provider.ValueSource;
import org.opentest4j.AssertionFailedError;

class ReportTest {
  private static final String PASS =
      "{\"outcome\": \"pass\", \"seed\": \"0x51ab\", \"traces\": [{\"trace_index\": 0, \"steps_checked\": 1}]}";

  private static ReplayPass read(int exitCode, String report) {
    CoreProcess.ErrorLog errors = new CoreProcess.ErrorLog();
    errors.add("quint-connector: the last message");
    return Report.read(new CoreProcess.Output(exitCode, report, errors));
  }

  @Test
  void readsAPass() {
    assertEquals(
        new ReplayPass(List.of(new ReplayPass.Trace(0, 1)), Optional.of("0x51ab")), read(0, PASS));
  }

  @Test
  void aRunWithoutAReportShowsWhatTheCoreSaid() {
    for (int exitCode : new int[] {0, 1, 2}) {
      AssertionFailedError error = assertThrows(AssertionFailedError.class, () -> read(exitCode, "\n"));
      assertTrue(error.getMessage().contains("quint-connector: the last message"));
    }
  }

  @ParameterizedTest
  @ValueSource(
      strings = {
        "trace 0: pass (1 steps checked)",
        "{}",
        "[]",
        "{\"outcome\": \"other\"}",
        "{\"outcome\": \"pass\"}",
        "{\"outcome\": \"pass\", \"traces\": []}",
        "{\"outcome\": \"pass\", \"traces\": [{\"trace_index\": 0}]}",
        "{\"outcome\": \"fail\", \"failure\": {\"kind\": \"DriverError\", \"reason\": \"x\"}}",
        PASS + PASS,
      })
  void aReportThatDoesNotFitExitCodeZeroIsAnError(String report) {
    assertUnreadable(0, report);
  }

  @ParameterizedTest
  @ValueSource(
      strings = {
        PASS,
        "{\"outcome\": \"fail\"}",
        "{\"outcome\": \"fail\", \"failure\": {\"kind\": \"Other\"}}",
        "{\"outcome\": \"fail\", \"failure\": {\"kind\": \"DriverError\"}}",
        "{\"outcome\": \"fail\", \"failure\": {\"kind\": \"DriverError\", \"reason\": 1}}",
      })
  void aReportThatDoesNotFitExitCodeOneIsAnError(String report) {
    assertUnreadable(1, report);
  }

  private static void assertUnreadable(int exitCode, String report) {
    AssertionFailedError error = assertThrows(AssertionFailedError.class, () -> read(exitCode, report));
    // A test that expects a certain failure must not accept this one.
    assertFalse(error instanceof ReplayFailedError);
    assertTrue(error.getMessage().contains(report), error.getMessage());
  }

  @ParameterizedTest
  @CsvSource(
      delimiter = '|',
      quoteCharacter = '`',
      textBlock =
          """
          "kind": "Divergence", "trace_index": 0, "step_index": 3, "action": "Add", "field": "a", "expected": {"#map": [["k", {"#bigint": "1"}]]}, "actual": {"tag": "Rect", "value": {"w": true, "h": {"#tup": ["x\\n", {"#set": []}]}}} | trace 0 step 3 action Add: field a diverged: expected Map("k" -> 1), actual Rect({w: true, h: ("x\\n", Set())}) (seed 0x1)
          "kind": "MissingField", "trace_index": 0, "step_index": 3, "action": "Add", "field": "a", "missing_from": "Implementation" | trace 0 step 3 action Add: field a is missing from the implementation state (seed 0x1)
          "kind": "UnknownAction", "trace_index": 0, "step_index": 3, "action": "Add" | trace 0 step 3 action Add: the action is not in the known actions of the driver (seed 0x1)
          "kind": "UnreadableStep", "trace_index": 0, "step_index": 3, "reason": "no action" | trace 0 step 3: the state is unreadable: no action (seed 0x1)
          "kind": "EmptyTrace", "trace_index": 0 | trace 0: the trace has no states (seed 0x1)
          "kind": "InvalidConfig", "reason": "no fields" | invalid config: no fields (seed 0x1)
          "kind": "DriverError", "trace_index": 0, "step_index": 3, "action": "Add", "reason": "too big" | trace 0 step 3 action Add: driver error: too big (seed 0x1)
          "kind": "DriverError", "reason": "it does not start" | driver error: it does not start (seed 0x1)
          """)
  void describesEveryKindOfFailure(String failure, String message) {
    String report = "{\"outcome\": \"fail\", \"seed\": \"0x1\", \"failure\": {" + failure + "}}";
    ReplayFailedError error = assertThrows(ReplayFailedError.class, () -> read(1, report));
    assertEquals(message, error.getMessage());
  }

  @Test
  void aDivergenceHasTheValuesForTheComparisonOfAnIde() {
    String report =
        "{\"outcome\": \"fail\", \"failure\": {\"kind\": \"Divergence\", \"trace_index\": 0, \"step_index\": 0,"
            + " \"action\": \"init\", \"field\": \"a\", \"expected\": true, \"actual\": \"b\"}}";
    ReplayFailedError error = assertThrows(ReplayFailedError.class, () -> read(1, report));
    assertEquals("true", error.getExpected().getStringRepresentation());
    assertEquals("\"b\"", error.getActual().getStringRepresentation());
  }
}
