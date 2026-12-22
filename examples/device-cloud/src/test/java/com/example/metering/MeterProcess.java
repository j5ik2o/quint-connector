// SPDX-License-Identifier: Apache-2.0 OR MIT
package com.example.metering;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.json.JsonMapper;

/**
 * The C program {@code device/simulator.c}, controlled one event at a time.
 *
 * <p>Each event has a complete answer: the messages that the meter sends, and then its state. So
 * every call waits for exactly this answer. It needs no timeout and no second thread. If the program
 * hangs, quint-connector stops the driver and the program.
 */
final class MeterProcess implements AutoCloseable {
  private static final JsonMapper JSON = new JsonMapper();

  private final Process process;
  private final Writer input;
  private final BufferedReader output;
  private JsonNode state;

  MeterProcess(String program) throws IOException {
    process = new ProcessBuilder(program).redirectError(ProcessBuilder.Redirect.INHERIT).start();
    input = process.outputWriter(StandardCharsets.UTF_8);
    output = process.inputReader(StandardCharsets.UTF_8);
    readAnswer();
  }

  /** Sends one line to the meter. Returns the messages that the meter sends because of it. */
  List<String> send(String line) throws IOException {
    input.write(line + "\n");
    input.flush();
    return readAnswer();
  }

  /** The state of the meter after the last event. */
  JsonNode state() {
    return state;
  }

  private List<String> readAnswer() throws IOException {
    List<String> messages = new ArrayList<>();
    while (true) {
      String line = output.readLine();
      if (line == null) {
        throw new IOException("the meter ended without an answer");
      }
      JsonNode json = JSON.readTree(line);
      if (json.path("type").asString("").equals("state")) {
        state = json;
        return messages;
      }
      messages.add(line);
    }
  }

  /** Ends the program. It exits when its input ends. */
  @Override
  public void close() throws IOException, InterruptedException {
    try {
      input.close();
      int exitCode = process.waitFor();
      if (exitCode != 0) {
        throw new IOException("the meter ended with exit code " + exitCode);
      }
    } finally {
      process.destroyForcibly();
    }
  }
}
