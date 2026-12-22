// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import io.github.j5ik2o.quint.connector.Driver;
import io.github.j5ik2o.quint.connector.DriverConfig;
import io.github.j5ik2o.quint.connector.DriverProcess;
import io.github.j5ik2o.quint.connector.Picks;
import io.github.j5ik2o.quint.connector.Value;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;

/** A driver for the counter traces that has a fault in its first step. */
final class FaultyDriver implements Driver {
  private final String fault;
  private final String argument;

  private FaultyDriver(String fault, String argument) {
    this.fault = fault;
    this.argument = argument;
  }

  public static void main(String[] arguments) throws InterruptedException {
    if (arguments[0].equals("sleep")) {
      Thread.sleep(Long.MAX_VALUE);
    }
    DriverProcess.run(
        new DriverConfig(List.of("count"), List.of("Increment", "Decrement")),
        picks -> new FaultyDriver(arguments[0], arguments[1]));
  }

  @Override
  public void step(String action, Picks picks) throws Exception {
    switch (fault) {
      case "throw" -> throw new IllegalStateException(argument);
      case "flood" -> {
        for (int i = 0; i < 20_000; i++) {
          System.out.println("a line of the implementation that is long enough to fill every pipe");
        }
        throw new IllegalStateException(argument);
      }
      case "hang" -> {
        Process child =
            new ProcessBuilder(
                    Path.of(System.getProperty("java.home"), "bin", "java").toString(),
                    "-cp",
                    System.getProperty("java.class.path"),
                    FaultyDriver.class.getName(),
                    "sleep")
                .inheritIO()
                .redirectOutput(ProcessBuilder.Redirect.DISCARD)
                .start();
        Path file = Path.of(argument);
        Path unfinished = file.resolveSibling("unfinished");
        Files.writeString(unfinished, ProcessHandle.current().pid() + "\n" + child.pid());
        Files.move(unfinished, file);
        Thread.sleep(Long.MAX_VALUE);
      }
      default -> throw new IllegalArgumentException(fault);
    }
  }

  @Override
  public Map<String, Value> project() {
    return Map.of("count", Value.of(0));
  }
}
