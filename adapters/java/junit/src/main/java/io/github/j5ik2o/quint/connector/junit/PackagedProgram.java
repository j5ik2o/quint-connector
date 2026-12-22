// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Locale;
import java.util.Optional;
import org.opentest4j.AssertionFailedError;

/** The program in the jar {@code quint-connector-cli}. */
final class PackagedProgram {
  /** For example {@code osx-arm64}. The NuGet package uses the same names. */
  static final String PLATFORM =
      platform(System.getProperty("os.name"), System.getProperty("os.arch"));

  private static Optional<Path> program;

  private PackagedProgram() {}

  /** Copies the program out of the jar once for each JVM. Empty if no jar has it for this platform. */
  static synchronized Optional<Path> find() {
    if (program == null) {
      program = extract(PackagedProgram.class.getClassLoader());
    }
    return program;
  }

  static Optional<Path> extract(ClassLoader loader) {
    String resource = "META-INF/quint-connector/" + PLATFORM + "/" + Executable.NAME;
    try (InputStream in = loader.getResourceAsStream(resource)) {
      if (in == null) {
        return Optional.empty();
      }
      // A new directory that only this user can write to. Another user cannot replace the program,
      // and JVMs that run at the same time do not share a file.
      Path directory = Files.createTempDirectory("quint-connector-");
      directory.toFile().deleteOnExit();
      Path file = directory.resolve(Executable.NAME);
      file.toFile().deleteOnExit();
      Files.copy(in, file);
      if (!file.toFile().setExecutable(true)) {
        throw new IOException("cannot make " + file + " executable");
      }
      return Optional.of(file);
    } catch (IOException e) {
      throw new AssertionFailedError(
          "cannot copy quint-connector from its jar to " + System.getProperty("java.io.tmpdir")
              + ": " + e.getMessage() + ". Set the system property java.io.tmpdir to another"
              + " directory, or set " + Executable.VARIABLE + " to the path of a program.",
          e);
    }
  }

  static String platform(String osName, String osArch) {
    String name = osName.toLowerCase(Locale.ROOT);
    String os = name.startsWith("windows") ? "win" : name.startsWith("mac") ? "osx" : name;
    String arch =
        switch (osArch) {
          case "amd64", "x86_64" -> "x64";
          case "aarch64" -> "arm64";
          default -> osArch;
        };
    return os + "-" + arch;
  }
}
