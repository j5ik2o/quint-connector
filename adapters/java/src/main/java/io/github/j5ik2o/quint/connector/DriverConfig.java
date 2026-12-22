// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector;

import java.util.List;

/**
 * What the driver declares to the core. The core rejects an empty list.
 *
 * @param compareFields the state fields that the core compares after every step
 * @param knownActions the actions that {@link Driver#step} accepts, without {@code init}
 */
public record DriverConfig(List<String> compareFields, List<String> knownActions) {
  public DriverConfig {
    compareFields = List.copyOf(compareFields);
    knownActions = List.copyOf(knownActions);
  }
}
