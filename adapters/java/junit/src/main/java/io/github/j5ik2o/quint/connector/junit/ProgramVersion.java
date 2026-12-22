// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.nio.file.Path;
import java.util.List;
import java.util.Properties;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.opentest4j.AssertionFailedError;

/** Rejects a program of another version ({@code spec/sidecar-protocol.md} section 7.1). */
final class ProgramVersion {
  static final String LIBRARY = libraryVersion();

  private static final Pattern LINE = Pattern.compile("quint-connector (\\S+) \\(Quint \\S+\\)\\R?");
  private static final Set<Path> ACCEPTED = ConcurrentHashMap.newKeySet();

  private ProgramVersion() {}

  /** Asks each program only once. */
  static void require(Executable program) throws IOException, InterruptedException {
    if (!ACCEPTED.contains(program.path())) {
      require(program, CoreProcess.run(List.of(program.path().toString(), "--version")), LIBRARY);
      ACCEPTED.add(program.path());
    }
  }

  static void require(Executable program, CoreProcess.Output output, String library) {
    Matcher line = LINE.matcher(output.standardOutput());
    boolean known = output.exitCode() == 0 && line.matches();
    if (known && line.group(1).equals(library)) {
      return;
    }
    String found = known ? "has version " + line.group(1) : "does not report a version that this library knows";
    throw new AssertionFailedError(
        program.path() + " " + found + ", but quint-connector-junit has version " + library
            + ". Both must have the same version. The program comes from "
            + program.source().description + ". " + program.source().fix(library));
  }

  private static String libraryVersion() {
    try (InputStream in = ProgramVersion.class.getResourceAsStream("version.properties")) {
      Properties properties = new Properties();
      properties.load(in);
      return properties.getProperty("version");
    } catch (IOException e) {
      throw new UncheckedIOException(e);
    }
  }
}
