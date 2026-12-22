// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector;

import java.io.IOException;
import java.util.List;
import java.util.Map;

/** Its implementation does what would break the protocol without the protection of the library. */
final class NoisyDriver implements Driver {
  private NoisyDriver() {}

  public static void main(String[] args) {
    DriverProcess.run(
        new DriverConfig(List.of("text"), List.of("Print")),
        picks -> {
          System.out.println("noise from init");
          Thread thread = new Thread(NoisyDriver::sleep);
          thread.start();
          return new NoisyDriver();
        });
  }

  private static void sleep() {
    try {
      Thread.sleep(Long.MAX_VALUE);
    } catch (InterruptedException e) {
      Thread.currentThread().interrupt();
    }
  }

  @Override
  public void step(String action, Picks picks) throws IOException {
    System.out.print("noise from step");
    if (System.in.read() != -1) {
      throw new IllegalStateException("the implementation can read the requests");
    }
  }

  @Override
  public Map<String, Value> project() {
    return Map.of("text", Value.of("日本語 \uD83D\uDE00"));
  }

  @Override
  public void close() {
    System.out.println("noise from close");
  }
}
