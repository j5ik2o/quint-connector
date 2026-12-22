// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import java.io.IOException;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Optional;
import org.opentest4j.AssertionFailedError;

/**
 * Replays traces of a Quint specification against a driver, from a test.
 *
 * <pre>{@code
 * @Test
 * void theInventoryFollowsTheSpecification() {
 *   QuintReplay.withDriver(InventoryDriver.class).replayFiles(Path.of("src/test/resources/traces"));
 * }
 * }</pre>
 *
 * <p>The {@code quint-connector} program starts the driver, compares the states, and decides the
 * result. This class starts that program and reads its report. The test passes only if the program
 * reports a pass and exits with code 0. A replay that finds a difference throws {@link
 * ReplayFailedError}. Everything else that prevents a pass, such as a missing program or no trace,
 * throws {@link AssertionFailedError}.
 *
 * <p>An interrupt of the calling thread, for example by a JUnit timeout, ends the program and the
 * driver.
 */
public final class QuintReplay {
  private final List<String> driverCommand;
  private final boolean isJava;
  private final List<String> options = new ArrayList<>();
  private Optional<Path> executable = Optional.empty();

  private QuintReplay(List<String> driverCommand, boolean isJava) {
    this.driverCommand = List.copyOf(driverCommand);
    this.isJava = isJava;
  }

  /**
   * Uses a driver of this project. It runs in a new process, with the Java version and the class
   * path of the test.
   *
   * @param main the class with the {@code main} method that calls {@code DriverProcess.run}
   * @param arguments the arguments of {@code main}
   */
  public static QuintReplay withDriver(Class<?> main, String... arguments) {
    return withDriver(System.getProperty("java.class.path"), main, arguments);
  }

  static QuintReplay withDriver(String classPath, Class<?> main, String... arguments) {
    List<String> command = javaCommand(classPath, main);
    Collections.addAll(command, arguments);
    return new QuintReplay(command, true);
  }

  /** The JVM logs warnings to standard output by default, and there only replies are allowed. */
  static List<String> javaCommand(String classPath, Class<?> main) {
    List<String> command = new ArrayList<>();
    command.add(Path.of(System.getProperty("java.home"), "bin", "java").toString());
    command.addAll(List.of("-Xlog:all=off:stdout", "-Xlog:all=warning:stderr"));
    command.addAll(List.of("-cp", classPath, main.getName()));
    return command;
  }

  /**
   * Uses any program as the driver. No shell is started, and no quoting is necessary. A {@code
   * java} command needs {@code -Xlog:all=off:stdout -Xlog:all=warning:stderr}, because the JVM logs
   * warnings to standard output by default.
   *
   * @param command the program and its arguments, one element for each
   */
  public static QuintReplay withDriverCommand(List<String> command) {
    return new QuintReplay(command, false);
  }

  /**
   * Sets the {@code quint-connector} program. Without this setting, the environment variable
   * {@code QUINT_CONNECTOR_CLI} names it. Otherwise it comes from the package {@code
   * quint-connector-cli}, and from {@code PATH} if that package does not have it for this platform.
   * Its version must be the version of this library.
   */
  public QuintReplay executable(Path program) {
    executable = Optional.of(program);
    return this;
  }

  /**
   * Sets the seed, for example {@code 0x51ab}. {@link #run} generates the traces from it. {@link
   * #replayFiles} only shows it in the report.
   */
  public QuintReplay seed(String seed) {
    return option("--seed", seed);
  }

  /** Limits the start of the driver, and each {@code init}. The default is 30 seconds. */
  public QuintReplay initTimeout(Duration limit) {
    return option("--init-timeout-ms", Long.toString(limit.toMillis()));
  }

  /** Limits each step, and the shutdown of the driver. The default is 10 seconds. */
  public QuintReplay stepTimeout(Duration limit) {
    return option("--step-timeout-ms", Long.toString(limit.toMillis()));
  }

  /**
   * Starts a new driver process for every trace. Use this if the implementation cannot be reset
   * within a process.
   */
  public QuintReplay restartPerTrace() {
    options.add("--restart-per-trace");
    return this;
  }

  /**
   * Replays recorded traces. This does not need Quint.
   *
   * @param traces the trace files, or directories with files that end in {@code .itf.json}
   */
  public ReplayPass replayFiles(Path... traces) {
    List<String> arguments = new ArrayList<>(List.of("replay-file"));
    for (Path trace : traces) {
      arguments.addAll(List.of("--trace", trace.toString()));
    }
    return replay(arguments);
  }

  /**
   * Generates new traces with Quint, and replays them. This needs {@code quint} on PATH. On Windows,
   * npm installs Quint as a batch file, which this method does not find.
   */
  public ReplayPass run(Simulation simulation) {
    return replay(
        List.of(
            "run",
            "--spec", simulation.specification().toString(),
            "--main", simulation.mainModule(),
            "--max-samples", Integer.toString(simulation.maxSamples()),
            "--max-steps", Integer.toString(simulation.maxSteps()),
            "--n-traces", Integer.toString(simulation.traces())));
  }

  private QuintReplay option(String name, String value) {
    options.addAll(List.of(name, value));
    return this;
  }

  private ReplayPass replay(List<String> arguments) {
    Executable program = Executable.find(executable, System::getenv, PackagedProgram::find);
    List<String> command = new ArrayList<>();
    command.add(program.path().toString());
    command.addAll(arguments);
    command.addAll(options);
    try {
      ProgramVersion.require(program);
      List<String> javaArguments = driverCommand.subList(1, driverCommand.size());
      if (!isJava || !ArgumentFile.isNecessary(javaArguments, CommandLine.IS_WINDOWS)) {
        return replay(command, driverCommand);
      }
      try (ArgumentFile file = ArgumentFile.write(javaArguments)) {
        return replay(command, List.of(driverCommand.get(0), file.option()));
      }
    } catch (IOException e) {
      throw new AssertionFailedError("quint-connector did not run: " + e.getMessage(), e);
    } catch (InterruptedException e) {
      Thread.currentThread().interrupt();
      throw new AssertionFailedError("the replay was cancelled before it ended", e);
    }
  }

  private static ReplayPass replay(List<String> command, List<String> driver)
      throws IOException, InterruptedException {
    String words = CommandLine.forProcessBuilder(CommandLine.join(driver), CommandLine.IS_WINDOWS);
    command.addAll(List.of("--driver-cmd", words, "--json"));
    return Report.read(CoreProcess.run(command));
  }
}
