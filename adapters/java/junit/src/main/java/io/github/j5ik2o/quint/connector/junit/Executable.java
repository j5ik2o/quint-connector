// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import java.io.File;
import java.nio.file.Files;
import java.nio.file.InvalidPathException;
import java.nio.file.Path;
import java.util.Optional;
import java.util.function.UnaryOperator;
import org.opentest4j.AssertionFailedError;

/** Finds the {@code quint-connector} program. */
final class Executable {
  static final String VARIABLE = "QUINT_CONNECTOR_CLI";
  static final String NAME = CommandLine.IS_WINDOWS ? "quint-connector.exe" : "quint-connector";

  private static final String HELP =
      "Install it with `cargo install --git https://github.com/j5ik2o/quint-connector"
          + " quint-connector-cli`, or set the environment variable " + VARIABLE
          + " to the path of the program, or call QuintReplay.executable(path).";

  private Executable() {}

  /** A setting that names no program is an error. The search does not go on to the next one. */
  static Path find(Optional<Path> setting, UnaryOperator<String> environment) {
    if (setting.isPresent()) {
      return require(setting.get(), "QuintReplay.executable");
    }
    String variable = environment.apply(VARIABLE);
    if (variable != null && !variable.isBlank()) {
      return require(Path.of(variable), "The environment variable " + VARIABLE);
    }
    String path = environment.apply("PATH");
    for (String entry : path == null ? new String[0] : path.split(File.pathSeparator)) {
      // Windows allows quotes around an entry.
      String directory = CommandLine.IS_WINDOWS ? entry.replace("\"", "") : entry;
      try {
        Path program = Path.of(directory, NAME).toAbsolutePath();
        if (isProgram(program)) {
          return program;
        }
      } catch (InvalidPathException e) {
        // PATH can hold entries that are not paths. They hold no program.
      }
    }
    throw new AssertionFailedError("quint-connector is not on PATH. " + HELP);
  }

  private static Path require(Path program, String source) {
    if (isProgram(program)) {
      return program.toAbsolutePath();
    }
    throw new AssertionFailedError(
        source + " names " + program.toAbsolutePath() + ", which is not a program. " + HELP);
  }

  private static boolean isProgram(Path path) {
    return Files.isRegularFile(path) && Files.isExecutable(path);
  }
}
