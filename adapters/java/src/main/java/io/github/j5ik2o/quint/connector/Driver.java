// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector;

import java.util.Map;

/**
 * Connects one fresh implementation to the actions and the state of the specification. {@link
 * DriverFactory#init} creates a new driver for every trace.
 */
public interface Driver {
  /**
   * Executes one action. An exception fails the run, and its message is the reported reason.
   *
   * @param action a name from {@link DriverConfig#knownActions}. Throw for a name that the driver
   *     does not handle, because an ignored action can look like a correct one.
   * @param picks the nondet picks of this step
   */
  void step(String action, Picks picks) throws Exception;

  /**
   * Returns the observable state of the implementation, by field name. It must hold every field in
   * {@link DriverConfig#compareFields}.
   */
  Map<String, Value> project() throws Exception;

  /** Releases the resources of this trace. Runs before the next trace and at the end of the run. */
  default void close() throws Exception {}
}
