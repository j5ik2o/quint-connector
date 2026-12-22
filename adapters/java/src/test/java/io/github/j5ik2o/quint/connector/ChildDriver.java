// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;

/** A driver in a real child process, seen from the side of the core. */
final class ChildDriver implements AutoCloseable {
  private static final int TIMEOUT_SECONDS = 20;

  private final Process process;
  private final Path stderr;
  private volatile boolean timedOut;

  ChildDriver(List<String> jvmOptions, Class<?> main, String... arguments) throws IOException {
    List<String> command = new ArrayList<>();
    command.add(Path.of(System.getProperty("java.home"), "bin", "java").toString());
    command.addAll(jvmOptions);
    command.addAll(List.of("-cp", System.getProperty("java.class.path"), main.getName()));
    command.addAll(List.of(arguments));
    stderr = Files.createTempFile("driver", ".stderr");
    process = new ProcessBuilder(command).redirectError(stderr.toFile()).start();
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

  String stderr() throws IOException {
    return Files.readString(stderr);
  }

  @Override
  public void close() throws IOException {
    process.destroyForcibly().onExit().join();
    Files.delete(stderr);
  }
}
