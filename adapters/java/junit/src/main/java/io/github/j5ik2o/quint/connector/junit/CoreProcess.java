// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.Reader;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayDeque;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.function.Supplier;
import java.util.regex.Pattern;

/** One run of the {@code quint-connector} program. */
final class CoreProcess {
  private static final int ERROR_LINES = 50;
  private static final int GRACE_SECONDS = 5;

  /** The error {@code ETXTBSY}, as the different versions of Java write it. */
  private static final Pattern TEXT_FILE_BUSY = Pattern.compile("error[=:] ?26\\b");

  private CoreProcess() {}

  /**
   * What the program left behind.
   *
   * @param standardOutput the report
   * @param errors the last lines of standard error, also while the program runs
   */
  record Output(int exitCode, String standardOutput, ErrorLog errors) {
    String lastErrors() {
      return errors.text();
    }
  }

  /**
   * Runs the program to its end. If the calling thread is interrupted, or the JVM shuts down, the
   * program and all processes that it started are ended.
   */
  static Output run(List<String> command) throws IOException, InterruptedException {
    Process process = start(command);
    Thread shutdownHook = new Thread(() -> stop(process));
    try {
      Runtime.getRuntime().addShutdownHook(shutdownHook);
      process.getOutputStream().close();
      ErrorLog errors = new ErrorLog();
      // Both pipes are read at the same time, because a full pipe stops the program.
      StringBuffer report = new StringBuffer();
      CompletableFuture<Void> output =
          read(
              () -> {
                copy(process.getInputStream(), report);
                return null;
              });
      CompletableFuture<Void> log =
          read(
              () -> {
                errors.copy(process.getErrorStream());
                return null;
              });
      int exitCode = process.waitFor();
      try {
        CompletableFuture.allOf(output, log).get(GRACE_SECONDS, TimeUnit.SECONDS);
      } catch (TimeoutException e) {
        // The program has ended, so its output is complete. A process that the driver left running on
        // purpose can hold standard error, and on Windows also standard output.
      }
      return new Output(exitCode, report.toString(), errors);
    } catch (ExecutionException e) {
      throw new IOException("its output is unreadable: " + e.getCause().getMessage(), e);
    } finally {
      stop(process);
      removeShutdownHook(shutdownHook);
    }
  }

  /**
   * Linux does not run a file that is open for writing. While this JVM copies the program, a process
   * that another thread starts inherits the open file, and closes it a moment later.
   */
  private static Process start(List<String> command) throws IOException, InterruptedException {
    long end = System.nanoTime() + TimeUnit.SECONDS.toNanos(GRACE_SECONDS);
    while (true) {
      try {
        return new ProcessBuilder(command).start();
      } catch (IOException e) {
        if (!TEXT_FILE_BUSY.matcher(e.getMessage()).find() || System.nanoTime() > end) {
          throw e;
        }
        Thread.sleep(10);
      }
    }
  }

  /** Does nothing if the program has ended. */
  private static void stop(Process process) {
    if (!process.isAlive()) {
      return;
    }
    // On Unix the core ends Quint and the driver when it is asked to stop. The second step is for
    // the driver on Windows, where the core cannot be asked, and for a core that does not react.
    List<ProcessHandle> descendants = process.descendants().toList();
    process.destroy();
    process.onExit().completeOnTimeout(process, GRACE_SECONDS, TimeUnit.SECONDS).join();
    process.destroyForcibly();
    descendants.forEach(ProcessHandle::destroyForcibly);
    if (CommandLine.IS_WINDOWS) {
      GeneratedTraces.removeOf(process.pid());
    }
  }

  private static void removeShutdownHook(Thread hook) {
    try {
      Runtime.getRuntime().removeShutdownHook(hook);
    } catch (IllegalStateException e) {
      // The JVM is shutting down, and the hook does its work.
    }
  }

  private static <T> CompletableFuture<T> read(Supplier<T> reader) {
    return CompletableFuture.supplyAsync(
        reader,
        task -> {
          Thread thread = new Thread(task, "quint-connector output");
          thread.setDaemon(true);
          thread.start();
        });
  }

  private static void copy(InputStream in, StringBuffer text) {
    try (Reader reader = new InputStreamReader(in, StandardCharsets.UTF_8)) {
      char[] buffer = new char[8192];
      for (int count = reader.read(buffer); count >= 0; count = reader.read(buffer)) {
        text.append(buffer, 0, count);
      }
    } catch (IOException e) {
      throw new UncheckedIOException(e);
    }
  }

  /** Copies the messages of the core and the driver to the test output, and keeps the last ones. */
  static final class ErrorLog {
    private final ArrayDeque<String> lines = new ArrayDeque<>();

    synchronized void add(String line) {
      if (lines.size() == ERROR_LINES) {
        lines.removeFirst();
      }
      lines.addLast(line);
    }

    synchronized String text() {
      return String.join("\n", lines);
    }

    private void copy(InputStream in) {
      try (BufferedReader reader =
          new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8))) {
        for (String line = reader.readLine(); line != null; line = reader.readLine()) {
          System.err.println(line);
          add(line);
        }
      } catch (IOException e) {
        throw new UncheckedIOException(e);
      }
    }
  }
}
