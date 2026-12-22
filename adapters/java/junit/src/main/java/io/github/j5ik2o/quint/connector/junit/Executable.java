// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import java.io.File;
import java.nio.file.Files;
import java.nio.file.InvalidPathException;
import java.nio.file.Path;
import java.util.Optional;
import java.util.function.Supplier;
import java.util.function.UnaryOperator;
import org.opentest4j.AssertionFailedError;

/** The {@code quint-connector} program, and the place where it was found. */
record Executable(Path path, Source source) {
  static final String VARIABLE = "QUINT_CONNECTOR_CLI";
  static final String NAME = CommandLine.IS_WINDOWS ? "quint-connector.exe" : "quint-connector";

  private static final String HELP =
      "Install it with `cargo install --git https://github.com/j5ik2o/quint-connector"
          + " quint-connector-cli`, or set the environment variable " + VARIABLE
          + " to the path of the program, or call QuintReplay.executable(path).";

  enum Source {
    SETTING("QuintReplay.executable", "Remove that call to use the packaged program, or name a program of version %s."),
    VARIABLE(
        "the environment variable " + Executable.VARIABLE,
        "Unset it to use the packaged program, or name a program of version %s."),
    PACKAGE("the package quint-connector-cli", "Set the version of quint-connector-cli to %s in your build."),
    PATH("PATH", "Install version %s of the program, or set the version of quint-connector-junit to that of the program.");

    final String description;
    private final String fix;

    Source(String description, String fix) {
      this.description = description;
      this.fix = fix;
    }

    String fix(String version) {
      return fix.formatted(version);
    }
  }

  /**
   * A setting that names no program is an error. The search does not go on to the next one.
   *
   * <p>The packaged program comes before {@code PATH}, because it always has the version of this
   * library. A program that is installed for another project must not break or change the test.
   */
  static Executable find(
      Optional<Path> setting, UnaryOperator<String> environment, Supplier<Optional<Path>> packaged) {
    if (setting.isPresent()) {
      return require(setting.get(), Source.SETTING);
    }
    String variable = environment.apply(VARIABLE);
    if (variable != null && !variable.isBlank()) {
      return require(Path.of(variable), Source.VARIABLE);
    }
    return packaged
        .get()
        .map(program -> new Executable(program, Source.PACKAGE))
        .or(() -> onPath(environment.apply("PATH")))
        .orElseThrow(
            () ->
                new AssertionFailedError(
                    "quint-connector is not on PATH, and no package on the class path has it for "
                        + PackagedProgram.PLATFORM + ". " + HELP));
  }

  private static Optional<Executable> onPath(String path) {
    for (String entry : path == null ? new String[0] : path.split(File.pathSeparator)) {
      // Windows allows quotes around an entry.
      String directory = CommandLine.IS_WINDOWS ? entry.replace("\"", "") : entry;
      try {
        Path program = Path.of(directory, NAME).toAbsolutePath();
        if (isProgram(program)) {
          return Optional.of(new Executable(program, Source.PATH));
        }
      } catch (InvalidPathException e) {
        // PATH can hold entries that are not paths. They hold no program.
      }
    }
    return Optional.empty();
  }

  private static Executable require(Path program, Source source) {
    if (isProgram(program)) {
      return new Executable(program.toAbsolutePath(), source);
    }
    throw new AssertionFailedError(
        source.description + " names " + program.toAbsolutePath() + ", which is not a program. " + HELP);
  }

  private static boolean isProgram(Path path) {
    return Files.isRegularFile(path) && Files.isExecutable(path);
  }
}
