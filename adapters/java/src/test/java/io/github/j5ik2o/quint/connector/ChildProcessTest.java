// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.github.j5ik2o.quint.connector.conformance.CounterDriver;
import io.github.j5ik2o.quint.connector.conformance.ValuesDriver;
import io.github.j5ik2o.quint.connector.internal.Json;
import io.github.j5ik2o.quint.connector.internal.ValueCodec;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;
import org.junit.jupiter.api.Test;

/** Sends requests to drivers that run in child processes, and checks each reply. */
class ChildProcessTest {
  private static final String HELLO = "{\"op\": \"hello\", \"protocol_version\": 1}";
  private static final String SHUTDOWN = "{\"op\": \"shutdown\"}";
  private static final String BIG = "-9223372036854775809";

  /** Returns the lines of the first JSON block after a heading of the protocol document. */
  private static List<String> example(String heading) throws IOException {
    List<String> lines = Files.readAllLines(Path.of(System.getProperty("sidecarProtocol")));
    int section = lines.indexOf(heading);
    assertTrue(section >= 0, heading);
    List<String> rest = lines.subList(section, lines.size());
    List<String> block = rest.subList(rest.indexOf("```json") + 1, rest.size());
    return block.subList(0, block.indexOf("```"));
  }

  private static Value state(String reply) {
    Json.Obj message = (Json.Obj) Json.parse(reply);
    assertEquals(new Json.Bool(true), message.get("ok"), reply);
    return ValueCodec.fromJson(message.get("state"));
  }

  /** Checks the reply, because an extra line before it would answer the next request. */
  private static Json.Obj greet(ChildDriver driver) throws IOException {
    String reply = driver.exchange(HELLO);
    Json.Obj message = assertInstanceOf(Json.Obj.class, Json.parse(reply), reply);
    assertEquals(new Json.Num("1"), message.get("protocol_version"), reply);
    return message;
  }

  private static void assertExchange(ChildDriver driver, List<String> lines) throws IOException {
    for (int i = 0; i < lines.size(); i += 2) {
      assertEquals(Json.parse(lines.get(i + 1)), Json.parse(driver.exchange(lines.get(i))), lines.get(i));
    }
  }

  private static void assertCleanExit(ChildDriver driver) throws Exception {
    assertEquals("", driver.remainingOutput());
    assertEquals(0, driver.exitCode());
  }

  private static String counterStep(int index, String action, int amount) {
    return counterStep(0, index, action, amount);
  }

  private static String counterStep(int trace, int index, String action, int amount) {
    return "{\"op\": \"step\", \"trace_index\": " + trace + ", \"step_index\": " + index
        + ", \"action\": \"" + action + "\", \"picks\": {\"amount\": {\"tag\": \"Some\", \"value\": {\"#bigint\": \""
        + amount + "\"}}}}";
  }

  private static Value count(int value) {
    return Value.record(Map.of("count", Value.of(value)));
  }

  @Test
  void theCorrectCounterGivesTheRepliesOfThePassExample() throws Exception {
    try (ChildDriver driver = new ChildDriver(List.of(), CounterDriver.class)) {
      assertExchange(driver, example("### 8.1 Pass"));
      assertCleanExit(driver);
    }
  }

  @Test
  void theConformanceDriversDeclareTheConfigOfTheirSuite() throws Exception {
    Path conformance = Path.of(System.getProperty("sidecarProtocol")).resolveSibling("conformance");
    Map<Class<?>, Path> suites =
        Map.of(CounterDriver.class, conformance, ValuesDriver.class, conformance.resolve("values"));
    for (Map.Entry<Class<?>, Path> suite : suites.entrySet()) {
      Json.Obj expected =
          (Json.Obj) Json.parse(Files.readString(suite.getValue().resolve("expected.json")));
      try (ChildDriver driver = new ChildDriver(List.of(), suite.getKey())) {
        Json.Obj hello = greet(driver);
        assertEquals(expected.get("compare_fields"), hello.get("compare_fields"));
        assertEquals(expected.get("known_actions"), hello.get("known_actions"));
      }
    }
  }

  @Test
  void theBrokenCounterGivesTheRepliesOfTheDivergenceExample() throws Exception {
    try (ChildDriver driver = new ChildDriver(List.of(), CounterDriver.class, "--broken")) {
      List<String> start = example("### 8.1 Pass");
      assertExchange(driver, start.subList(0, 6));
      assertEquals(count(-3), state(driver.exchange(counterStep(2, "Decrement", 1))));
      assertExchange(driver, example("### 8.2 Divergence"));
      assertCleanExit(driver);
    }
  }

  @Test
  void theCorrectCounterIsFreshInEveryTrace() throws Exception {
    try (ChildDriver driver = new ChildDriver(List.of(), CounterDriver.class)) {
      greet(driver);
      for (int trace = 0; trace < 2; trace++) {
        String init = "{\"op\": \"init\", \"trace_index\": " + trace + ", \"picks\": {}}";
        assertEquals(count(0), state(driver.exchange(init)));
        assertEquals(count(3), state(driver.exchange(counterStep(trace, 1, "Increment", 3))));
      }
    }
  }

  @Test
  void aNeededPickThatIsNoneIsAnErrorReplyAndTheProcessStillShutsDown() throws Exception {
    try (ChildDriver driver = new ChildDriver(List.of(), CounterDriver.class)) {
      assertExchange(driver, example("### 8.1 Pass").subList(0, 4));
      String none = "{\"tag\": \"None\", \"value\": {\"#tup\": []}}";
      String reply =
          driver.exchange(
              "{\"op\": \"step\", \"trace_index\": 0, \"step_index\": 1, \"action\": \"Increment\","
                  + " \"picks\": {\"amount\": " + none + "}}");
      assertEquals("{\"ok\": false, \"error\": \"pick amount is None\"}", reply);
      assertEquals("{\"ok\": true}", driver.exchange(SHUTDOWN));
      assertCleanExit(driver);
    }
  }

  private static String valuesRequest(String op, String pick, String value) {
    List<String> names =
        List.of(
            "firstNumber",
            "newNumber",
            "newFlag",
            "newText",
            "newPair",
            "newMembers",
            "newLabels",
            "newProfile",
            "newShape",
            "newRows");
    assertTrue(names.contains(pick), pick);
    return names.stream()
        .map(
            name ->
                "\"" + name + "\": "
                    + (name.equals(pick)
                        ? "{\"tag\": \"Some\", \"value\": " + value + "}"
                        : "{\"tag\": \"None\", \"value\": {\"#tup\": []}}"))
        .collect(Collectors.joining(", ", "{" + op + ", \"trace_index\": 0, \"picks\": {", "}}"));
  }

  private static String valuesInit() {
    return valuesRequest("\"op\": \"init\"", "firstNumber", "{\"#bigint\": \"" + BIG + "\"}");
  }

  private record Change(String action, String pick, String value, String field, String result) {}

  @Test
  void theCorrectValuesDriverChangesOneFieldInEveryStep() throws Exception {
    List<Change> changes =
        List.of(
            new Change(
                "SetNumber", "newNumber",
                "{\"#bigint\": \"18446744073709551617\"}",
                "number",
                "{\"#bigint\": \"18446744073709551617\"}"),
            new Change(
                "SetFlag", "newFlag",
                "true",
                "flag",
                "true"),
            new Change(
                "SetText", "newText",
                "\"日本語\"",
                "text",
                "\"日本語\""),
            new Change(
                "SwapPair", "newPair",
                "{\"#tup\": [{\"#bigint\": \"-2\"}, \"two\"]}",
                "pair",
                "{\"#tup\": [\"two\", {\"#bigint\": \"-2\"}]}"),
            new Change(
                "AddMembers", "newMembers",
                "{\"#set\": [{\"#bigint\": \"2\"}, {\"#bigint\": \"3\"}]}",
                "members",
                "{\"#set\": [{\"#bigint\": \"3\"}, {\"#bigint\": \"2\"}]}"),
            new Change(
                "AddMembers", "newMembers",
                "{\"#set\": [{\"#bigint\": \"1\"}, {\"#bigint\": \"2\"}]}",
                "members",
                "{\"#set\": [{\"#bigint\": \"1\"}, {\"#bigint\": \"2\"}, {\"#bigint\": \"3\"}]}"),
            new Change(
                "MergeLabels", "newLabels",
                "{\"#map\": [[{\"#bigint\": \"1\"}, \"a\"], [{\"#bigint\": \"2\"}, \"b\"]]}",
                "labels",
                "{\"#map\": [[{\"#bigint\": \"1\"}, \"a\"], [{\"#bigint\": \"2\"}, \"b\"]]}"),
            new Change(
                "MergeLabels", "newLabels",
                "{\"#map\": [[{\"#bigint\": \"2\"}, \"c\"]]}",
                "labels",
                "{\"#map\": [[{\"#bigint\": \"1\"}, \"a\"], [{\"#bigint\": \"2\"}, \"c\"]]}"),
            new Change(
                "InvertProfile", "newProfile",
                "{\"name\": \"alice\", \"active\": false}",
                "profile",
                "{\"name\": \"alice\", \"active\": true}"),
            new Change(
                "RotateShape", "newShape",
                "{\"tag\": \"Circle\", \"value\": {\"#bigint\": \"3\"}}",
                "shape",
                "{\"tag\": \"Circle\", \"value\": {\"#bigint\": \"3\"}}"),
            new Change(
                "RotateShape", "newShape",
                "{\"tag\": \"Rect\", \"value\": {\"width\": {\"#bigint\": \"1\"}, \"height\": {\"#bigint\": \"2\"}}}",
                "shape",
                "{\"tag\": \"Rect\", \"value\": {\"width\": {\"#bigint\": \"2\"}, \"height\": {\"#bigint\": \"1\"}}}"),
            new Change(
                "RotateShape", "newShape",
                "{\"tag\": \"Empty\", \"value\": {\"#tup\": []}}",
                "shape",
                "{\"tag\": \"Empty\", \"value\": {\"#tup\": []}}"),
            new Change(
                "AppendRows", "newRows",
                "[[{\"#bigint\": \"2\"}, {\"#bigint\": \"1\"}], []]",
                "rows",
                "[[{\"#bigint\": \"2\"}, {\"#bigint\": \"1\"}], []]"),
            new Change(
                "AppendRows", "newRows",
                "[[]]",
                "rows",
                "[[{\"#bigint\": \"2\"}, {\"#bigint\": \"1\"}], [], []]"));
    Json.Obj expected =
        (Json.Obj)
            Json.parse(
                "{\"number\": {\"#bigint\": \"" + BIG + "\"}, \"flag\": false, \"text\": \"\","
                    + " \"pair\": {\"#tup\": [\"\", {\"#bigint\": \"0\"}]}, \"members\": {\"#set\": []},"
                    + " \"labels\": {\"#map\": []}, \"profile\": {\"name\": \"\", \"active\": false},"
                    + " \"shape\": {\"tag\": \"Empty\", \"value\": {\"#tup\": []}}, \"rows\": []}");
    try (ChildDriver driver = new ChildDriver(List.of(), ValuesDriver.class)) {
      greet(driver);
      assertEquals(ValueCodec.fromJson(expected), state(driver.exchange(valuesInit())));
      int index = 0;
      for (Change change : changes) {
        index++;
        String op =
            "\"op\": \"step\", \"step_index\": " + index + ", \"action\": \"" + change.action() + "\"";
        expected.members().put(change.field(), Json.parse(change.result()));
        String reply = driver.exchange(valuesRequest(op, change.pick(), change.value()));
        assertEquals(ValueCodec.fromJson(expected), state(reply), change.toString());
      }
      assertEquals("{\"ok\": true}", driver.exchange(SHUTDOWN));
      assertCleanExit(driver);
    }
  }

  @Test
  void theBrokenValuesDriverIgnoresThePickOfInit() throws Exception {
    try (ChildDriver driver = new ChildDriver(List.of(), ValuesDriver.class, "--broken")) {
      greet(driver);
      assertEquals(Value.of(0), state(driver.exchange(valuesInit())).field("number"));
    }
  }

  @Test
  void standardOutputCarriesOnlyReplies() throws Exception {
    // Java 17 takes its default charset from the platform.
    List<String> options = List.of("-Dfile.encoding=ISO-8859-1");
    try (ChildDriver driver = new ChildDriver(options, NoisyDriver.class)) {
      Value expected = Value.record(Map.of("text", Value.of("日本語 \uD83D\uDE00")));
      greet(driver);
      assertEquals(
          expected,
          state(driver.exchange("{\"op\": \"init\", \"trace_index\": 0, \"picks\": {}}")));
      assertEquals(expected, state(driver.exchange(counterStep(1, "Print", 1))));
      assertEquals("{\"ok\": true}", driver.exchange(SHUTDOWN));
      assertCleanExit(driver);
      for (String source : List.of("init", "step", "close")) {
        assertTrue(driver.stderr().contains("noise from " + source), driver.stderr());
      }
    }
  }

  @Test
  void theEndOfTheRequestsWithoutShutdownGivesANonZeroExitCode() throws Exception {
    try (ChildDriver driver = new ChildDriver(List.of(), CounterDriver.class)) {
      greet(driver);
      driver.endRequests();
      assertEquals("", driver.remainingOutput());
      assertFalse(driver.exitCode() == 0);
    }
  }
}
