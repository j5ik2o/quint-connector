// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import java.nio.file.Path;
import java.util.List;

/** Stands in for a JVM that ends while Quint generates traces. */
final class EndingTestProcess {
  private EndingTestProcess() {}

  /** The argument is a directory for {@link HangingQuint}. */
  public static void main(String[] arguments) throws Exception {
    Path directory = Path.of(arguments[0]);
    List<String> command = HangingQuint.run(directory);
    Thread run =
        new Thread(
            () -> {
              try {
                CoreProcess.run(command);
              } catch (Exception e) {
                e.printStackTrace();
              }
            });
    run.start();
    HangingQuint.await(directory);
    System.exit(0);
  }
}
