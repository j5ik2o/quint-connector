// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import java.util.concurrent.TimeUnit;

/** A driver in a real child process, seen from the side of the core. */
final class ChildDriver implements AutoCloseable {
  private static final int TIMEOUT_SECONDS = 20;

  // A thread for each driver, because a full pipe stops it.
  private static final Executor READER = task -> new Thread(task, "driver stderr").start();

  private final Process process;
  private final CompletableFuture<String> stderr;
  private volatile boolean timedOut;

  ChildDriver(List<String> jvmOptions, Class<?> main, String... arguments) throws IOException {
    List<String> command = new ArrayList<>();
    command.add(Path.of(System.getProperty("java.home"), "bin", "java").toString());
    command.addAll(jvmOptions);
    // The JVM logs warnings to standard output by default.
    command.addAll(List.of("-Xlog:all=off:stdout", "-Xlog:all=warning:stderr"));
    command.addAll(List.of("-cp", System.getProperty("java.class.path"), main.getName()));
    command.addAll(List.of(arguments));
    process = new ProcessBuilder(command).start();
    stderr = CompletableFuture.supplyAsync(() -> readAll(process.getErrorStream()), READER);
    CompletableFuture.delayedExecutor(TIMEOUT_SECONDS, TimeUnit.SECONDS)
        .execute(
            () -> {
              timedOut = process.isAlive();
              process.destroyForcibly();
            });
  }

  /** Sends one request, and waits for its reply before it returns. */
  String exchange(String request) throws IOException {
    process.getOutputStream().write((request + "\n").getBytes(StandardCharsets.UTF_8));
    process.getOutputStream().flush();
    ByteArrayOutputStream line = new ByteArrayOutputStream();
    InputStream replies = process.getInputStream();
    for (int b = replies.read(); b != '\n'; b = replies.read()) {
      if (b < 0) {
        throw new IOException("the driver ended without a reply: " + stderr());
      }
      line.write(b);
    }
    return line.toString(StandardCharsets.UTF_8);
  }

  void endRequests() throws IOException {
    process.getOutputStream().close();
  }

  /** Waits for the end of the process, and returns what was left on its standard output. */
  String remainingOutput() throws IOException, InterruptedException {
    String rest = new String(process.getInputStream().readAllBytes(), StandardCharsets.UTF_8);
    process.waitFor();
    if (timedOut) {
      throw new IOException("the driver did not end in " + TIMEOUT_SECONDS + " seconds");
    }
    return rest;
  }

  int exitCode() {
    return process.exitValue();
  }

  /** Returns everything that the driver wrote to standard error, after the driver has ended. */
  String stderr() {
    return stderr.join();
  }

  private static String readAll(InputStream in) {
    try (in) {
      return new String(in.readAllBytes(), StandardCharsets.UTF_8);
    } catch (IOException e) {
      throw new UncheckedIOException(e);
    }
  }

  @Override
  public void close() {
    process.destroyForcibly().onExit().join();
  }
}
