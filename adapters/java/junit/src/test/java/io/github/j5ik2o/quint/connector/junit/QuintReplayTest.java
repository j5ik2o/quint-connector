// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import static org.junit.jupiter.api.Assertions.assertDoesNotThrow;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.github.j5ik2o.quint.connector.conformance.CounterDriver;
import java.io.File;
import java.io.IOException;
import java.io.OutputStream;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.charset.StandardCharsets;
import java.nio.file.DirectoryStream;
import java.nio.file.Files;
import java.nio.file.NoSuchFileException;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.StandardOpenOption;
import java.time.Duration;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.EnabledOnOs;
import org.junit.jupiter.api.condition.OS;
import org.junit.jupiter.api.io.TempDir;
import org.opentest4j.AssertionFailedError;

class QuintReplayTest {
  private static final Path TRACE = Path.of(System.getProperty("conformance"), "counter_0.itf.json");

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
                QuintReplay.javaCommand(
                    String.join(File.pathSeparator, classPath), CounterDriver.class))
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
  void anArgumentWithAWildcardReachesTheDriver() throws IOException {
    for (String argument : List.of("*", "gradle?", "*.kts \\\"@\\", "*\n")) {
      assertReachesTheDriver(argument, System.getProperty("java.class.path"));
    }
  }

  @Test
  void aLongClassPathReachesTheDriver() throws IOException {
    // Longer than the limits of Windows, Linux and macOS.
    String unused = (File.pathSeparator + directory.resolve("unused.jar")).repeat(15_000);
    assertReachesTheDriver("done", System.getProperty("java.class.path") + unused);
  }

  private void assertReachesTheDriver(String argument, String classPath) throws IOException {
    String mark = directory.getFileName().toString();
    QuintReplay replay =
        QuintReplay.withDriver(classPath, FaultyDriver.class, "throw", argument, "", mark);
    ReplayFailedError error =
        assertThrows(ReplayFailedError.class, () -> replay.replayFiles(TRACE));
    assertEquals(Optional.of(argument), error.failure().reason());

    Path temporary = Path.of(System.getProperty("java.io.tmpdir"));
    try (DirectoryStream<Path> files = Files.newDirectoryStream(temporary, "quint-connector-*.args")) {
      for (Path file : files) {
        assertFalse(contains(file, mark), file.toString());
      }
    }
  }

  private static boolean contains(Path file, String text) throws IOException {
    try {
      return Files.readString(file, StandardCharsets.ISO_8859_1).contains(text);
    } catch (NoSuchFileException e) {
      // A test that runs at the same time deleted its file.
      return false;
    }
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
    assertStopsWith("cargo install", () -> find(Optional.empty(), Map.of("PATH", ""), Optional.empty()));
    assertStopsWith(
        "QUINT_CONNECTOR_CLI names " + missing,
        () -> find(Optional.empty(), Map.of("QUINT_CONNECTOR_CLI", missing.toString()), Optional.of(missing)));
    assertStopsWith(
        "QuintReplay.executable names " + missing,
        () -> QuintReplay.withDriver(CounterDriver.class).executable(missing).replayFiles(TRACE));
  }

  @Test
  void theSettingComesFirstThenTheVariableThenThePackageThenPath() throws IOException {
    Path setting = program("setting");
    Path variable = program("variable");
    Path packaged = program("packaged");
    Path onPath = program("path");
    Map<String, String> path = Map.of("PATH", directory + File.pathSeparator + onPath.getParent());
    Map<String, String> both = new HashMap<>(path);
    both.put("QUINT_CONNECTOR_CLI", variable.toString());
    assertEquals(setting, find(Optional.of(setting), both, Optional.of(packaged)));
    assertEquals(variable, find(Optional.empty(), both, Optional.of(packaged)));
    assertEquals(packaged, find(Optional.empty(), path, Optional.of(packaged)));
    assertEquals(onPath, find(Optional.empty(), path, Optional.empty()));
  }

  private static Path find(Optional<Path> setting, Map<String, String> environment, Optional<Path> packaged) {
    return Executable.find(setting, environment::get, () -> packaged).path();
  }

  @Test
  void aPackagedProgramIsCopiedAndRuns() throws Exception {
    Path connector = Path.of(System.getenv(Executable.VARIABLE));
    Path resource =
        directory.resolve(
            "META-INF/quint-connector/" + PackagedProgram.PLATFORM + "/" + Executable.NAME);
    Files.createDirectories(resource.getParent());
    try (URLClassLoader loader = new URLClassLoader(new URL[] {directory.toUri().toURL()}, null)) {
      assertEquals(Optional.empty(), PackagedProgram.extract(loader));
      Files.copy(connector, resource);
      Path program = PackagedProgram.extract(loader).orElseThrow();
      ReplayPass pass =
          QuintReplay.withDriver(CounterDriver.class).executable(program).replayFiles(TRACE);
      assertEquals(1, pass.traces().size());
    }
  }

  /** A process that another thread starts inherits the file while it is written, for a short time. */
  @Test
  @EnabledOnOs(OS.LINUX)
  void aProgramThatIsStillOpenForWritingRunsWhenItIsClosed() throws Exception {
    Path connector = Path.of(System.getenv(Executable.VARIABLE));
    Path program = directory.resolve(Executable.NAME);
    Files.copy(connector, program, StandardCopyOption.COPY_ATTRIBUTES);
    OutputStream open = Files.newOutputStream(program, StandardOpenOption.APPEND);
    CompletableFuture<Void> closed =
        CompletableFuture.runAsync(
            () -> assertDoesNotThrow(open::close),
            CompletableFuture.delayedExecutor(500, TimeUnit.MILLISECONDS));
    assertEquals(0, CoreProcess.run(List.of(program.toString(), "--version")).exitCode());
    closed.join();
  }

  @Test
  void thePackageNamesThePlatforms() {
    assertEquals("linux-x64", PackagedProgram.platform("Linux", "amd64"));
    assertEquals("linux-arm64", PackagedProgram.platform("Linux", "aarch64"));
    assertEquals("osx-x64", PackagedProgram.platform("Mac OS X", "x86_64"));
    assertEquals("osx-arm64", PackagedProgram.platform("Mac OS X", "aarch64"));
    assertEquals("win-x64", PackagedProgram.platform("Windows 11", "amd64"));
  }

  @Test
  void aProgramOfAnotherVersionIsRejected() throws Exception {
    Executable program =
        new Executable(Path.of(System.getenv(Executable.VARIABLE)), Executable.Source.VARIABLE);
    ProgramVersion.require(program);

    CoreProcess.Output real = CoreProcess.run(List.of(program.path().toString(), "--version"));
    AssertionFailedError error =
        assertThrows(
            AssertionFailedError.class, () -> ProgramVersion.require(program, real, "0.0.1"));
    assertEquals(
        program.path() + " has version " + ProgramVersion.LIBRARY
            + ", but quint-connector-junit has version 0.0.1. Both must have the same version."
            + " The program comes from the environment variable QUINT_CONNECTOR_CLI."
            + " Unset it to use the packaged program, or name a program of version 0.0.1.",
        error.getMessage());
  }

  @Test
  void aProgramThatDoesNotReportItsVersionIsRejected() {
    Executable program = new Executable(directory, Executable.Source.PATH);
    String expected = "quint-connector " + ProgramVersion.LIBRARY + " (Quint 0.35.0)";
    ProgramVersion.require(program, output(0, expected + "\r\n"), ProgramVersion.LIBRARY);
    // The first one is what the program did before it had the option.
    for (CoreProcess.Output output :
        List.of(output(2, ""), output(0, ""), output(1, expected), output(0, expected + "\nmore"))) {
      assertStopsWith(
          "does not report a version",
          () -> ProgramVersion.require(program, output, ProgramVersion.LIBRARY));
    }
  }

  private static CoreProcess.Output output(int exitCode, String text) {
    return new CoreProcess.Output(exitCode, text, new CoreProcess.ErrorLog());
  }

  private Path program(String name) throws IOException {
    Path program = Files.createDirectories(directory.resolve(name)).resolve(Executable.NAME);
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

  @Test
  void anInterruptEndsQuintAndLeavesNoTrace() throws Exception {
    List<String> command = HangingQuint.run(directory);
    AtomicReference<Throwable> thrown = new AtomicReference<>();
    Thread test =
        new Thread(
            () -> {
              try {
                CoreProcess.run(command);
              } catch (Exception e) {
                thrown.set(e);
              }
            });
    test.start();
    HangingQuint.Started quint = HangingQuint.await(directory);
    assertTrue(Files.exists(quint.traces()));

    test.interrupt();
    test.join(20_000);

    assertEquals(InterruptedException.class, thrown.get().getClass());
    assertEnded(quint);
  }

  @Test
  void theEndOfTheJvmEndsQuintAndLeavesNoTrace() throws Exception {
    List<String> command =
        QuintReplay.javaCommand(System.getProperty("java.class.path"), EndingTestProcess.class);
    command.add(1, "-Dconformance=" + System.getProperty("conformance"));
    command.add(1, "-Djava.io.tmpdir=" + directory.resolve("other"));
    command.add(directory.toString());
    ProcessBuilder builder = new ProcessBuilder(command).inheritIO();
    // Windows then uses the last one.
    builder.environment().keySet().removeAll(List.of("TMP", "TEMP"));
    builder.environment().put("USERPROFILE", directory.toString());
    Process jvm = builder.start();
    assertTrue(jvm.waitFor(60, TimeUnit.SECONDS));
    assertEquals(0, jvm.exitValue());
    assertEnded(HangingQuint.await(directory));
  }

  @Test
  @EnabledOnOs(OS.WINDOWS)
  void theRemovalOfTracesDoesNotFollowALink() throws Exception {
    Path file = Files.writeString(directory.resolve("file"), "");
    // No program has the process ID 0.
    Path link = Path.of(System.getenv("TMP"), "quint-connector-0-" + System.nanoTime());
    List<String> command =
        List.of("cmd", "/c", "mklink", "/J", link.toString(), directory.toString());
    assertEquals(0, new ProcessBuilder(command).inheritIO().start().waitFor());

    GeneratedTraces.removeOf(0);

    assertFalse(Files.exists(link));
    assertTrue(Files.exists(file));
  }

  private static void assertEnded(HangingQuint.Started quint) throws Exception {
    Optional<ProcessHandle> process = ProcessHandle.of(quint.pid());
    if (process.isPresent()) {
      process.get().onExit().get(10, TimeUnit.SECONDS);
    }
    assertFalse(Files.exists(quint.traces()), quint.traces().toString());
  }

  @Test
  void aProcessThatHoldsTheOutputDoesNotHideTheReport() throws Exception {
    List<String> command =
        QuintReplay.javaCommand(System.getProperty("java.class.path"), FaultyDriver.class);
    command.add("leave");
    String output = CoreProcess.run(command).standardOutput().strip();
    String text = "the output of a program that leaves process ";
    assertTrue(output.startsWith(text), output);
    ProcessHandle.of(Long.parseLong(output.substring(text.length()))).orElseThrow().destroy();
  }

  private static void assertStopsWith(String message, org.junit.jupiter.api.function.Executable action) {
    AssertionFailedError error = assertThrows(AssertionFailedError.class, action);
    assertFalse(error instanceof ReplayFailedError);
    assertTrue(error.getMessage().contains(message), error.getMessage());
  }
}
