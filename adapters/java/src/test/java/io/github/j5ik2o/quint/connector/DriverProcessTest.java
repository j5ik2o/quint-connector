// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.github.j5ik2o.quint.connector.internal.Json;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

/** The request loop, driven without a process. */
class DriverProcessTest {
  private static final String HELLO = "{\"op\": \"hello\", \"protocol_version\": 1}";
  private static final String INIT = init(0);
  private static final String STEP = step(1, "Add", "{}");
  private static final String SHUTDOWN = "{\"op\": \"shutdown\"}";

  private static String init(int trace) {
    return "{\"op\": \"init\", \"trace_index\": " + trace + ", \"picks\": {}}";
  }

  private static String step(int index, String action, String picks) {
    return step(0, index, action, picks);
  }

  private static String step(int trace, int index, String action, String picks) {
    return "{\"op\": \"step\", \"trace_index\": " + trace + ", \"step_index\": " + index
        + ", \"action\": \"" + action + "\", \"picks\": " + picks + "}";
  }

  private record Result(List<String> replies, int exitCode) {
    String last() {
      return replies.get(replies.size() - 1);
    }
  }

  private static Result serve(DriverFactory factory, String... requests) {
    return serve(factory, (String.join("\n", requests) + "\n").getBytes(StandardCharsets.UTF_8));
  }

  private static Result serve(DriverFactory factory, byte[] input) {
    ByteArrayOutputStream out = new ByteArrayOutputStream();
    try {
      int exitCode = serve(factory, input, out);
      return new Result(out.toString(StandardCharsets.UTF_8).lines().toList(), exitCode);
    } catch (IOException e) {
      throw new AssertionError(e);
    }
  }

  private static int serve(DriverFactory factory, byte[] input, OutputStream out)
      throws IOException {
    DriverConfig config = new DriverConfig(List.of("total"), List.of("Add"));
    PrintStream log = new PrintStream(new ByteArrayOutputStream(), true, StandardCharsets.UTF_8);
    return DriverProcess.serve(
        new Session(config, factory), new ByteArrayInputStream(input), out, log);
  }

  private static void assertError(String reply) {
    Json.Obj message = (Json.Obj) Json.parse(reply);
    message.requireKeys(Set.of("ok", "error"));
    assertEquals(new Json.Bool(false), message.get("ok"));
  }

  /** Counts its steps, and records when it is closed. */
  private static class Steps implements Driver {
    private int total;
    private boolean closed;

    @Override
    public void step(String action, Picks picks) throws Exception {
      total++;
    }

    @Override
    public Map<String, Value> project() {
      return Map.of("total", Value.of(total));
    }

    @Override
    public void close() throws Exception {
      closed = true;
    }
  }

  private static String total(int value) {
    return "{\"ok\": true, \"state\": {\"total\": {\"#bigint\": \"" + value + "\"}}}";
  }

  @Test
  void initReplacesTheDriverAndShutdownReleasesIt() {
    List<Steps> drivers = new ArrayList<>();
    DriverFactory factory =
        picks -> {
          assertTrue(drivers.stream().allMatch(driver -> driver.closed));
          drivers.add(new Steps());
          return drivers.get(drivers.size() - 1);
        };

    Result result =
        serve(factory, HELLO, INIT, STEP, init(1), step(1, 1, "Add", "{}"), SHUTDOWN);

    assertEquals(
        List.of(total(0), total(1), total(0), total(1), "{\"ok\": true}"),
        result.replies().subList(1, 6));
    assertEquals(0, result.exitCode());
    assertEquals(2, drivers.size());
    assertTrue(drivers.get(1).closed);
  }

  @Test
  void aDriverThatIsUsedForTwoTracesIsAnError() {
    Steps shared = new Steps();
    assertError(serve(picks -> shared, HELLO, INIT, init(1)).last());

    Iterator<Steps> drivers = List.of(shared, new Steps(), shared).iterator();
    Result result = serve(picks -> drivers.next(), HELLO, INIT, init(1), init(2));
    assertEquals(total(0), result.replies().get(2));
    assertError(result.last());
  }

  @Test
  void theFirstTraceIndexCanBeAnyPosition() {
    String step = step(7, 1, "Add", "{}");
    assertEquals(total(1), serve(picks -> new Steps(), HELLO, init(7), step).last());
  }

  @ParameterizedTest
  @ValueSource(ints = {0, 6, 7, 9})
  void anInitThatDoesNotFollowThePreviousOneIsAnError(int trace) {
    List<Steps> drivers = new ArrayList<>();
    DriverFactory factory =
        picks -> {
          drivers.add(new Steps());
          return drivers.get(drivers.size() - 1);
        };

    Result result =
        serve(factory, HELLO, init(7), init(trace), step(7, 1, "Add", "{}"), init(8), SHUTDOWN);

    assertEquals(
        "{\"ok\": false, \"error\": \"expected trace 8, got trace " + trace + "\"}",
        result.replies().get(2));
    assertError(result.replies().get(3));
    assertEquals(total(0), result.replies().get(4));
    assertEquals(2, drivers.size());
    assertTrue(drivers.get(0).closed);
  }

  @Test
  void anInitThatFailsStillUsesItsTraceIndex() {
    Iterator<Steps> drivers = Arrays.asList(null, new Steps()).iterator();
    Result result = serve(picks -> drivers.next(), HELLO, INIT, INIT, init(1));
    assertError(result.replies().get(1));
    assertError(result.replies().get(2));
    assertEquals(total(0), result.last());
  }

  @Test
  void aFailureOfTheDriverIsReportedAndEndsTheTrace() {
    Steps[] driver = new Steps[1];
    DriverFactory factory =
        picks ->
            driver[0] =
                new Steps() {
                  @Override
                  public void step(String action, Picks picks) {
                    throw new AssertionError("the counter must not be negative");
                  }
                };

    Result result = serve(factory, HELLO, INIT, STEP, step(2, "Add", "{}"), SHUTDOWN);

    assertEquals(
        "{\"ok\": false, \"error\": \"the counter must not be negative\"}",
        result.replies().get(2));
    assertError(result.replies().get(3));
    assertEquals("{\"ok\": true}", result.last());
    assertEquals(0, result.exitCode());
    assertTrue(driver[0].closed);
  }

  @Test
  void anExceptionWithoutAMessageIsReportedByItsType() {
    Result result =
        serve(
            picks -> {
              throw new UnsupportedOperationException();
            },
            HELLO,
            INIT);
    assertEquals(
        "{\"ok\": false, \"error\": \"java.lang.UnsupportedOperationException\"}", result.last());
  }

  @Test
  void aStateThatCannotBeEncodedIsAnError() {
    Map<String, Value> withNull = new HashMap<>();
    withNull.put("total", null);
    List<Map<String, Value>> states =
        List.of(
            withNull,
            Map.of("total", Value.of("\uD800")),
            Map.of("total", Value.list(List.of(Value.of("\uD800")))),
            Map.of("\uD800", Value.of(1)),
            Map.of("#total", Value.of(1)));
    for (Map<String, Value> state : states) {
      Steps driver =
          new Steps() {
            @Override
            public Map<String, Value> project() {
              return state;
            }
          };
      assertError(serve(picks -> driver, HELLO, INIT).last());
    }
  }

  @Test
  void aVariableCanHaveTheNameTag() {
    Steps driver =
        new Steps() {
          @Override
          public Map<String, Value> project() {
            return Map.of("tag", Value.of(true));
          }
        };
    assertEquals(
        "{\"ok\": true, \"state\": {\"tag\": true}}", serve(picks -> driver, HELLO, INIT).last());
  }

  @Test
  void shutdownCanFollowAHelloThatFailed() {
    Result result = serve(picks -> new Steps(), "{\"op\": \"hello\"}", SHUTDOWN);
    assertError(result.replies().get(0));
    assertEquals("{\"ok\": true}", result.last());
    assertEquals(0, result.exitCode());
  }

  // The core reports a missing field as MissingField, so it must see the state.
  @Test
  void aStateWithoutAComparedFieldIsSentAsItIs() {
    Steps driver =
        new Steps() {
          @Override
          public Map<String, Value> project() {
            return Map.of();
          }
        };
    assertEquals("{\"ok\": true, \"state\": {}}", serve(picks -> driver, HELLO, INIT).last());
  }

  @ParameterizedTest
  @ValueSource(
      strings = {
        "{}",
        "{\"other\": {\"tag\": \"Some\", \"value\": {\"#bigint\": \"1\"}}}",
        "{\"amount\": {\"tag\": \"None\", \"value\": {\"#tup\": []}}}",
        "{\"amount\": {\"tag\": \"None\", \"value\": true}}",
        "{\"amount\": {\"#bigint\": \"1\"}}",
        "{\"amount\": {\"tag\": \"Some\", \"value\": 1}}",
        "{\"amount\": null}",
        "[]",
      })
  void aPickThatTheDriverNeedsMustHaveAValue(String picks) {
    DriverFactory factory =
        initPicks ->
            new Steps() {
              @Override
              public void step(String action, Picks picks) {
                picks.get("amount").asInteger();
              }
            };
    assertError(serve(factory, HELLO, INIT, step(1, "Add", picks)).last());
  }

  @Test
  void anOptionalPickIsEmptyOnlyIfItIsNone() {
    List<Object> seen = new ArrayList<>();
    DriverFactory factory =
        picks -> {
          seen.add(picks.find("a"));
          seen.add(picks.find("b"));
          picks.find("c");
          return new Steps();
        };
    String picks =
        "{\"a\": {\"tag\": \"None\", \"value\": {\"#tup\": []}}, \"b\": {\"tag\": \"Some\", \"value\": true}}";
    assertError(serve(factory, HELLO, INIT.replace("{}", picks)).last());
    assertEquals(
        List.of(Optional.empty(), Optional.of(Value.of(true))), seen);
  }

  @ParameterizedTest
  @ValueSource(
      strings = {
        "",
        "not JSON",
        "[]",
        "{}",
        "{\"op\": \"other\"}",
        "{\"op\": 1}",
        "{\"op\": \"hello\", \"protocol_version\": 1}",
        "{\"op\": \"step\", \"trace_index\": 0, \"step_index\": 1, \"action\": \"Add\"}",
        "{\"op\": \"step\", \"trace_index\": 0, \"step_index\": 1, \"action\": \"Add\", \"picks\": {}, \"x\": 1}",
        "{\"op\": \"step\", \"trace_index\": 0, \"step_index\": 1, \"action\": \"Add\", \"picks\": {}, \"picks\": {}}",
        "{\"op\": \"step\", \"trace_index\": \"0\", \"step_index\": 1, \"action\": \"Add\", \"picks\": {}}",
        "{\"op\": \"step\", \"trace_index\": 0, \"step_index\": 1.0, \"action\": \"Add\", \"picks\": {}}",
        "{\"op\": \"step\", \"trace_index\": 0, \"step_index\": 2, \"action\": \"Add\", \"picks\": {}}",
        "{\"op\": \"step\", \"trace_index\": 1, \"step_index\": 1, \"action\": \"Add\", \"picks\": {}}",
        "{\"op\": \"step\", \"trace_index\": 0, \"step_index\": 1, \"action\": \"Other\", \"picks\": {}}",
        "{\"op\": \"init\", \"trace_index\": 1}",
        "{\"op\": \"init\", \"trace_index\": -1, \"picks\": {}}",
        "{\"op\": \"shutdown\", \"x\": 1}",
      })
  void aRequestThatIsNotUnderstoodIsAnError(String request) {
    Result result = serve(picks -> new Steps(), HELLO, INIT, request, SHUTDOWN);
    assertError(result.replies().get(2));
    assertEquals(4, result.replies().size());
  }

  @Test
  void invalidUtf8IsAnError() {
    byte[] request = "{\"op\": \"x\"}\n".getBytes(StandardCharsets.UTF_8);
    request[8] = (byte) 0xFF;
    Result result = serve(picks -> new Steps(), request);
    assertError(result.last());
    assertTrue(result.last().contains("UTF-8"), result.last());
  }

  @Test
  void requestsBeforeHelloOrInitAreErrors() {
    assertError(serve(picks -> new Steps(), INIT).last());
    assertError(serve(picks -> new Steps(), HELLO, STEP).last());
  }

  @ParameterizedTest
  @ValueSource(
      strings = {
        "not JSON",
        "{\"op\": \"hello\"}",
        "{\"op\": \"init\", \"trace_index\": 0, \"picks\": {}}",
      })
  void helloCannotFollowAFailure(String first) {
    Result result = serve(picks -> new Steps(), first, HELLO, INIT, SHUTDOWN);
    for (String reply : result.replies().subList(0, 3)) {
      assertError(reply);
    }
    assertEquals("{\"ok\": true}", result.last());
    assertEquals(0, result.exitCode());
  }

  @Test
  void helloAnswersAnotherVersionWithItsOwn() {
    String hello = "{\"op\": \"hello\", \"protocol_version\": 2, \"new_key\": null}";
    Result result = serve(picks -> new Steps(), hello, INIT, HELLO, INIT, SHUTDOWN);
    for (String reply : result.replies().subList(1, 4)) {
      assertError(reply);
    }
    assertEquals(
        "{\"ok\": true, \"protocol_version\": 1, \"compare_fields\": [\"total\"], \"known_actions\": [\"Add\"]}",
        result.replies().get(0));
    assertEquals(0, result.exitCode());
  }

  @Test
  void aCarriageReturnBeforeTheLineFeedIsAccepted() {
    assertEquals(0, serve(picks -> new Steps(), HELLO + "\r", SHUTDOWN + "\r").exitCode());
  }

  @Test
  void theEndOfTheRequestsWithoutShutdownIsAFailure() {
    Steps driver = new Steps();
    Result result = serve(picks -> driver, HELLO, INIT);
    assertEquals(2, result.replies().size());
    assertFalse(result.exitCode() == 0);
    assertTrue(driver.closed);

    Result cut = serve(picks -> new Steps(), SHUTDOWN.getBytes(StandardCharsets.UTF_8));
    assertEquals(List.of(), cut.replies());
    assertFalse(cut.exitCode() == 0);
  }

  @Test
  void aFailureToReleaseTheDriverIsAFailureOfTheRun() {
    DriverFactory factory =
        picks ->
            new Steps() {
              @Override
              public void close() {
                throw new IllegalStateException("still in use");
              }
            };
    Result result = serve(factory, HELLO, INIT, SHUTDOWN);
    assertEquals("{\"ok\": false, \"error\": \"still in use\"}", result.last());
    assertFalse(result.exitCode() == 0);
    assertEquals(result.last(), serve(factory, HELLO, INIT, init(1)).last());
  }

  @Test
  void theErrorReplyIsSentBeforeTheDriverIsReleased() throws IOException {
    ByteArrayOutputStream out = new ByteArrayOutputStream();
    List<String> sentBeforeRelease = new ArrayList<>();
    DriverFactory factory =
        picks ->
            new Steps() {
              @Override
              public void step(String action, Picks picks) {
                throw new IllegalStateException("first failure");
              }

              @Override
              public void close() {
                sentBeforeRelease.add(out.toString(StandardCharsets.UTF_8));
              }
            };
    serve(factory, String.join("\n", HELLO, INIT, STEP, "").getBytes(StandardCharsets.UTF_8), out);
    assertEquals(1, sentBeforeRelease.size());
    assertTrue(sentBeforeRelease.get(0).contains("first failure"));
  }

  @Test
  void aBrokenPipeReleasesTheDriver() {
    Steps driver = new Steps();
    OutputStream broken =
        new OutputStream() {
          @Override
          public void write(int b) throws IOException {
            if (driver.total > 0) {
              throw new IOException("broken pipe");
            }
          }
        };
    byte[] input = String.join("\n", HELLO, INIT, STEP, "").getBytes(StandardCharsets.UTF_8);
    assertThrows(IOException.class, () -> serve(picks -> driver, input, broken));
    assertTrue(driver.closed);
  }
}
