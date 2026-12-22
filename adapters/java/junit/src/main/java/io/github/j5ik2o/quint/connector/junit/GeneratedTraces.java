// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import java.io.File;
import java.io.IOException;
import java.nio.file.DirectoryNotEmptyException;
import java.nio.file.Files;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.stream.Stream;

/** The traces that Quint was generating for a program that Windows killed. */
final class GeneratedTraces {
  private static final int ATTEMPTS = 20;

  private GeneratedTraces() {}

  /**
   * Removes them. The program names their directory after its process ID. Call this right after the
   * kill, because Windows can give the ID to another process later.
   */
  static void removeOf(long program) {
    String prefix = "quint-connector-" + program + "-";
    try {
      for (File temporary : List.of(temporaryDirectory(), systemTemporaryDirectory())) {
        for (File directory : files(temporary)) {
          if (directory.getName().startsWith(prefix)) {
            remove(directory);
          }
        }
      }
    } catch (IOException e) {
      System.err.println("quint-connector: cannot remove the generated traces: " + e);
    }
  }

  /** The one of a process of the user SYSTEM, for example of a service that runs the tests. */
  private static File systemTemporaryDirectory() {
    String configured = System.getenv("SystemTemp");
    return configured == null || configured.isEmpty()
        ? new File(System.getenv("SystemRoot"), "SystemTemp")
        : new File(configured);
  }

  /**
   * The one of the program, in the order of the Windows function GetTempPath2. The property {@code
   * java.io.tmpdir} can name another one.
   */
  private static File temporaryDirectory() {
    return Stream.of("TMP", "TEMP", "USERPROFILE", "SystemRoot")
        .map(System::getenv)
        .filter(value -> value != null && !value.isEmpty())
        .findFirst()
        .map(File::new)
        .orElseThrow();
  }

  /** Tries again for 2 seconds, because Windows can need a moment to close the files. */
  private static void remove(File directory) throws IOException {
    for (int attempt = 1; ; attempt++) {
      try {
        removeNow(directory);
        return;
      } catch (IOException e) {
        if (attempt == ATTEMPTS) {
          throw e;
        }
        // Unlike Thread.sleep, an interrupt does not end this.
        new CompletableFuture<Void>().completeOnTimeout(null, 100, TimeUnit.MILLISECONDS).join();
      }
    }
  }

  private static void removeNow(File directory) throws IOException {
    try {
      // This removes a link, which someone else can have made, and not the files behind it.
      Files.deleteIfExists(directory.toPath());
    } catch (DirectoryNotEmptyException e) {
      for (File trace : files(directory)) {
        Files.deleteIfExists(trace.toPath());
      }
      Files.deleteIfExists(directory.toPath());
    }
  }

  /** Empty if the directory cannot be read. */
  private static File[] files(File directory) {
    File[] files = directory.listFiles();
    return files == null ? new File[0] : files;
  }
}
