// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import io.github.j5ik2o.quint.connector.conformance.CounterDriver;
import io.github.j5ik2o.quint.connector.conformance.ValuesDriver;
import io.github.j5ik2o.quint.connector.internal.Json;
import io.github.j5ik2o.quint.connector.internal.ValueCodec;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Optional;
import java.util.stream.IntStream;
import java.util.stream.Stream;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.MethodSource;

/** Both suites of {@code spec/conformance/README.md}, through the real core. */
class ConformanceTest {
  private static final Path ROOT = Path.of(System.getProperty("conformance"));

  record Suite(Class<?> driver, Path directory) {
    List<Record> records() {
      try {
        Json.Obj expected = (Json.Obj) Json.parse(Files.readString(directory.resolve("expected.json")));
        List<Json> traces = ((Json.Arr) expected.get("traces")).elements();
        return IntStream.range(0, traces.size())
            .mapToObj(index -> new Record(this, index, (Json.Obj) traces.get(index)))
            .toList();
      } catch (IOException e) {
        throw new UncheckedIOException(e);
      }
    }

    int size() {
      return directory.equals(ROOT) ? 10 : 3;
    }
  }

  /** One trace of {@code expected.json}. */
  record Record(Suite suite, int index, Json.Obj json) {
    Path file() {
      return suite.directory().resolve(((Json.Str) json.get("file")).value());
    }

    int stepsChecked() {
      return integer((Json.Obj) json.get("correct"), "steps_checked");
    }

    Json.Obj broken() {
      return (Json.Obj) json.get("broken");
    }

    @Override
    public String toString() {
      return file().getFileName().toString();
    }
  }

  static List<Suite> suites() {
    return List.of(
        new Suite(CounterDriver.class, ROOT), new Suite(ValuesDriver.class, ROOT.resolve("values")));
  }

  static Stream<Record> records() {
    return suites().stream().flatMap(suite -> suite.records().stream());
  }

  @ParameterizedTest
  @MethodSource("suites")
  void theCorrectDriverPassesEveryTraceInOneRun(Suite suite) {
    List<Record> records = suite.records();
    assertEquals(suite.size(), records.size());
    ReplayPass pass =
        QuintReplay.withDriver(suite.driver())
            .replayFiles(records.stream().map(Record::file).toArray(Path[]::new));
    assertEquals(
        records.stream().map(r -> new ReplayPass.Trace(r.index(), r.stepsChecked())).toList(),
        pass.traces());
  }

  // Every record needs a run of its own, because a run ends at the first failure.
  @ParameterizedTest
  @MethodSource("records")
  void theBrokenDriverFailsAsRecorded(Record record) {
    QuintReplay replay = QuintReplay.withDriver(record.suite().driver(), "--broken");
    ReplayFailure failure =
        assertThrows(ReplayFailedError.class, () -> replay.replayFiles(record.file())).failure();

    Json.Obj broken = record.broken();
    assertEquals(record.index(), integer(broken, "trace_index"));
    assertEquals(
        new ReplayFailure(
            string(broken, "kind"),
            Optional.of(0),
            Optional.of(integer(broken, "step_index")),
            Optional.of(string(broken, "action")),
            Optional.of(string(broken, "field")),
            Optional.of(ValueCodec.fromJson(broken.get("expected"))),
            Optional.of(ValueCodec.fromJson(broken.get("actual"))),
            Optional.empty(),
            Optional.empty(),
            Optional.empty()),
        failure);
  }

  @Tag("quint")
  @Test
  void newTracesOfTheCounterPassAndTheBrokenCounterFailsWithTheSeed() {
    Simulation simulation = Simulation.of(ROOT.resolve("counter.qnt"), "counter").withTraces(4);
    ReplayPass pass = QuintReplay.withDriver(CounterDriver.class).seed("0x51ab").run(simulation);
    assertEquals(4, pass.traces().size());
    assertEquals(Optional.of("0x51ab"), pass.seed());

    QuintReplay broken = QuintReplay.withDriver(CounterDriver.class, "--broken").seed("0x51ab");
    ReplayFailedError error = assertThrows(ReplayFailedError.class, () -> broken.run(simulation));
    assertEquals(Optional.of("0x51ab"), error.failure().seed());
  }

  private static int integer(Json.Obj json, String key) {
    return Integer.parseInt(((Json.Num) json.get(key)).text());
  }

  private static String string(Json.Obj json, String key) {
    return ((Json.Str) json.get(key)).value();
  }
}
