// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.github.j5ik2o.quint.connector.conformance.CounterDriver;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.opentest4j.AssertionFailedError;

class QuintReplayTest {
  private static final Path TRACE = Path.of(System.getProperty("conformance"), "counter_0.itf.json");
  private static final String JAVA = Path.of(System.getProperty("java.home"), "bin", "java").toString();

  @TempDir Path directory;

  @Test
  void everyPathCanContainSpacesAndQuotes() throws IOException {
    Path odd = Files.createDirectories(directory.resolve("it's a directory"));
    Path connector = Path.of(System.getenv(Executable.VARIABLE));
    Path program = odd.resolve(connector.getFileName());
    Files.copy(connector, program, StandardCopyOption.COPY_ATTRIBUTES);
    Path trace = Files.copy(TRACE, odd.resolve("a trace.itf.json"));
    List<String> classPath = new ArrayList<>();
    for (String entry : System.getProperty("java.class.path").split(File.pathSeparator)) {
      Path copy = odd.resolve("entry " + classPath.size() + (entry.endsWith(".jar") ? ".jar" : ""));
      copyTree(Path.of(entry), copy);
      classPath.add(copy.toString());
    }
    ReplayPass pass =
        QuintReplay.withDriverCommand(
                List.of(JAVA, "-cp", String.join(File.pathSeparator, classPath), CounterDriver.class.getName()))
            .executable(program)
            .replayFiles(trace);
    assertEquals(List.of(new ReplayPass.Trace(0, 10)), pass.traces());
  }

  private static void copyTree(Path from, Path to) throws IOException {
    if (!Files.exists(from)) {
      return;
    }
    try (Stream<Path> files = Files.walk(from)) {
      for (Path file : files.toList()) {
        Files.copy(file, to.resolve(from.relativize(file).toString()));
      }
    }
  }

  @Test
  void theDriverCommandFollowsTheRulesOfTheProtocol() {
    assertEquals(
        "'C:\\Program Files\\java.exe' '' 'it'\"'\"'s' 'say \"hi\"'",
        CommandLine.join(List.of("C:\\Program Files\\java.exe", "", "it's", "say \"hi\"")));
  }

  @Test
  void doubleQuotesAreEscapedOnlyOnWindows() {
    String argument = "'a\\\"b' \"c\" d\\";
    assertEquals(argument, CommandLine.forProcessBuilder(argument, false));
    assertEquals(
        "'a\\\\\\\"b' \\\"c\\\" d\\", CommandLine.forProcessBuilder(argument, true));
  }

  @Test
  void theOptionsReachTheCore() {
    ReplayPass pass =
        QuintReplay.withDriver(CounterDriver.class)
            .seed("0x51ab")
            .initTimeout(Duration.ofSeconds(20))
            .stepTimeout(Duration.ofSeconds(5))
            .restartPerTrace()
            .replayFiles(TRACE, TRACE);
    assertEquals(Optional.of("0x51ab"), pass.seed());
    assertEquals(2, pass.traces().size());

    QuintReplay invalid = QuintReplay.withDriver(CounterDriver.class).stepTimeout(Duration.ZERO);
    assertStopsWith("--step-timeout-ms", () -> invalid.replayFiles(TRACE));
  }

  @Test
  void aFailureOfTheDriverIsAFailedReplay() {
    ReplayFailedError error =
        assertThrows(
            ReplayFailedError.class,
            () -> QuintReplay.withDriver(FaultyDriver.class, "throw", "no more \"stock\"").replayFiles(TRACE));
    assertEquals("trace 0 step 1 action Decrement: driver error: no more \"stock\"", error.getMessage());
  }

  @Test
  void aLotOfOutputDoesNotBlockTheReplay() {
    ReplayFailedError error =
        assertThrows(
            ReplayFailedError.class,
            () -> QuintReplay.withDriver(FaultyDriver.class, "flood", "done").replayFiles(TRACE));
    assertEquals(Optional.of("done"), error.failure().reason());
  }

  @Test
  void withoutATraceThereIsNoPass() {
    QuintReplay replay = QuintReplay.withDriver(CounterDriver.class);
    assertStopsWith("--trace is required", replay::replayFiles);
    assertStopsWith(directory.toString(), () -> replay.replayFiles(directory));
    assertStopsWith("missing.itf.json", () -> replay.replayFiles(directory.resolve("missing.itf.json")));
  }

  @Test
  void aMissingProgramSaysHowToGetIt() throws IOException {
    Path missing = directory.resolve("missing");
    assertStopsWith("cargo install", () -> Executable.find(Optional.empty(), Map.of("PATH", "")::get));
    assertStopsWith(
        "QUINT_CONNECTOR_CLI names " + missing,
        () -> Executable.find(Optional.empty(), Map.of("QUINT_CONNECTOR_CLI", missing.toString())::get));
    assertStopsWith(
        "QuintReplay.executable names " + missing,
        () -> QuintReplay.withDriver(CounterDriver.class).executable(missing).replayFiles(TRACE));
  }

  @Test
  void theSettingComesBeforeTheVariableAndTheVariableBeforePath() throws IOException {
    Path setting = program("setting");
    Path variable = program("variable");
    Path onPath = program("path");
    Map<String, String> environment =
        Map.of(
            "QUINT_CONNECTOR_CLI", variable.toString(),
            "PATH", directory + File.pathSeparator + onPath.getParent());
    assertEquals(setting, Executable.find(Optional.of(setting), environment::get));
    assertEquals(variable, Executable.find(Optional.empty(), environment::get));
    assertEquals(
        onPath, Executable.find(Optional.empty(), Map.of("PATH", environment.get("PATH"))::get));
  }

  private Path program(String name) throws IOException {
    Path program = Files.createDirectories(directory.resolve(name)).resolve("quint-connector");
    Files.createFile(program);
    assertTrue(program.toFile().setExecutable(true));
    return program;
  }

  @Test
  void anInterruptEndsTheDriverAndItsChildren() throws Exception {
    Path pids = directory.resolve("pids");
    AtomicReference<Throwable> thrown = new AtomicReference<>();
    Thread test =
        new Thread(
            () -> {
              try {
                QuintReplay.withDriver(FaultyDriver.class, "hang", pids.toString())
                    .stepTimeout(Duration.ofMinutes(5))
                    .replayFiles(TRACE);
              } catch (AssertionFailedError e) {
                thrown.set(e);
              }
            });
    test.start();
    for (int i = 0; !Files.exists(pids) && i < 200; i++) {
      Thread.sleep(100);
    }
    List<ProcessHandle> processes =
        Files.readAllLines(pids).stream()
            .map(pid -> ProcessHandle.of(Long.parseLong(pid)).orElseThrow())
            .toList();
    assertEquals(2, processes.size());

    test.interrupt();
    test.join(20_000);

    assertTrue(thrown.get().getMessage().contains("cancelled"));
    assertFalse(thrown.get() instanceof ReplayFailedError);
    for (ProcessHandle process : processes) {
      process.onExit().get(10, TimeUnit.SECONDS);
    }
  }

  private static void assertStopsWith(String message, org.junit.jupiter.api.function.Executable action) {
    AssertionFailedError error = assertThrows(AssertionFailedError.class, action);
    assertFalse(error instanceof ReplayFailedError);
    assertTrue(error.getMessage().contains(message), error.getMessage());
  }
}
