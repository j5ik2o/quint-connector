// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import java.nio.file.Path;

/**
 * How Quint generates traces from a specification.
 *
 * @param specification the {@code .qnt} file
 * @param mainModule the module with {@code init} and {@code step}
 * @param maxSamples how many runs Quint tries
 * @param maxSteps how many steps a run has at most
 * @param traces how many traces Quint keeps
 */
public record Simulation(
    Path specification, String mainModule, int maxSamples, int maxSteps, int traces) {

  /** Ten runs of at most ten steps, which are all replayed. */
  public static Simulation of(Path specification, String mainModule) {
    return new Simulation(specification, mainModule, 10, 10, 10);
  }

  public Simulation withMaxSamples(int count) {
    return new Simulation(specification, mainModule, count, maxSteps, traces);
  }

  public Simulation withMaxSteps(int count) {
    return new Simulation(specification, mainModule, maxSamples, count, traces);
  }

  public Simulation withTraces(int count) {
    return new Simulation(specification, mainModule, maxSamples, maxSteps, count);
  }
}
