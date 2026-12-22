// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.stream.Collectors;

/**
 * The arguments of a {@code java} command in a temporary file, for arguments that do not arrive
 * unchanged on the command line.
 */
final class ArgumentFile implements AutoCloseable {
  /**
   * The whole command line has at most 32,767 characters on Windows. One argument has at most
   * 131,072 bytes on Linux, and the command of the driver is one argument of the program.
   */
  private static final int LONG = 20_000;

  private final Path path;

  private ArgumentFile(Path path) {
    this.path = path;
  }

  static ArgumentFile write(List<String> arguments) throws IOException {
    Path path = Files.createTempFile("quint-connector-", ".args");
    // For a JVM that ends during the replay.
    path.toFile().deleteOnExit();
    ArgumentFile file = new ArgumentFile(path);
    try {
      String text = arguments.stream().map(ArgumentFile::quote).collect(Collectors.joining("\n"));
      // The launcher reads the file in the encoding of the command line.
      Files.write(path, text.getBytes(System.getProperty("sun.jnu.encoding")));
      return file;
    } catch (IOException e) {
      file.close();
      throw e;
    }
  }

  /**
   * Whether the arguments are too long, or the launcher would change one. On Windows it replaces an
   * argument that contains a wildcard with the names of the files that match.
   */
  static boolean isNecessary(List<String> arguments, boolean windows) {
    return arguments.stream().mapToInt(String::length).sum() > LONG
        || windows && arguments.stream().anyMatch(a -> a.contains("*") || a.contains("?"));
  }

  /** The syntax of the argument files of the {@code java} command. */
  private static String quote(String argument) {
    return '"'
        + argument
            .replace("\\", "\\\\")
            .replace("\"", "\\\"")
            .replace("\n", "\\n")
            .replace("\r", "\\r")
        + '"';
  }

  /** The option that makes {@code java} read the file. */
  String option() {
    return "@" + path;
  }

  @Override
  public void close() throws IOException {
    Files.deleteIfExists(path);
  }
}
