// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import io.github.j5ik2o.quint.connector.internal.ValueText;
import org.opentest4j.AssertionFailedError;

/**
 * The core replayed the traces, and the replay failed. Problems that stop the core before it has a
 * result, such as a missing program, are never reported with this type.
 */
public final class ReplayFailedError extends AssertionFailedError {
  private static final long serialVersionUID = 1L;

  private final transient ReplayFailure failure;

  private ReplayFailedError(ReplayFailure failure, String expected, String actual) {
    super(failure.toString(), expected, actual);
    this.failure = failure;
  }

  private ReplayFailedError(ReplayFailure failure) {
    super(failure.toString());
    this.failure = failure;
  }

  static ReplayFailedError of(ReplayFailure failure) {
    if (failure.expected().isEmpty() || failure.actual().isEmpty()) {
      return new ReplayFailedError(failure);
    }
    // An IDE shows a comparison of these two texts.
    return new ReplayFailedError(
        failure, ValueText.of(failure.expected().get()), ValueText.of(failure.actual().get()));
  }

  /** The report, for example for a test that expects a certain failure. */
  public ReplayFailure failure() {
    return failure;
  }
}
