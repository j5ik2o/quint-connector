// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector;

/** Creates the driver of a trace. */
@FunctionalInterface
public interface DriverFactory {
  /**
   * Creates a new driver over a new implementation, in the state that {@code init} of the
   * specification describes. It must not reuse anything from an earlier trace.
   *
   * @param picks the nondet picks of state 0
   */
  Driver init(Picks picks) throws Exception;
}
