// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import java.util.List;
import java.util.Optional;

/**
 * The report of a replay that passed.
 *
 * @param traces one element for each trace, in replay order. It is never empty.
 * @param seed the seed of the traces, if it is known
 */
public record ReplayPass(List<Trace> traces, Optional<String> seed) {
  public ReplayPass {
    traces = List.copyOf(traces);
  }

  /**
   * One trace.
   *
   * @param index the position in the run, from 0
   * @param stepsChecked the number of compared states, without the initial state
   */
  public record Trace(int index, int stepsChecked) {}
}
