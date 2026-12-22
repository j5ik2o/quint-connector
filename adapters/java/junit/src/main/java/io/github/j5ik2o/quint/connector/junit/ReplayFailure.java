// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import io.github.j5ik2o.quint.connector.Value;
import io.github.j5ik2o.quint.connector.internal.ValueText;
import java.util.Optional;

/**
 * The report of a replay that failed, as defined in {@code spec/sidecar-protocol.md} section 5.2. A
 * part that does not apply to the failure is empty.
 *
 * @param kind for example {@code Divergence}, {@code MissingField}, or {@code DriverError}
 * @param traceIndex the position of the trace in the run, from 0
 * @param stepIndex the state of the trace. State 0 is the initial state.
 * @param action the action of that state
 * @param field the compared field that differs or is missing
 * @param expected the value of the field in the specification
 * @param actual the value of the field in the implementation
 * @param missingFrom {@code Specification}, {@code Implementation}, or {@code Both}
 * @param reason the reason of the core or the driver
 * @param seed the seed of the traces, if it is known
 */
public record ReplayFailure(
    String kind,
    Optional<Integer> traceIndex,
    Optional<Integer> stepIndex,
    Optional<String> action,
    Optional<String> field,
    Optional<Value> expected,
    Optional<Value> actual,
    Optional<String> missingFrom,
    Optional<String> reason,
    Optional<String> seed) {

  /** Describes the failure in one line. */
  @Override
  public String toString() {
    StringBuilder text = new StringBuilder();
    traceIndex.ifPresent(index -> text.append("trace ").append(index).append(' '));
    stepIndex.ifPresent(index -> text.append("step ").append(index).append(' '));
    action.ifPresent(name -> text.append("action ").append(name).append(' '));
    if (!text.isEmpty()) {
      text.setCharAt(text.length() - 1, ':');
      text.append(' ');
    }
    field.ifPresent(name -> text.append("field ").append(name).append(' '));
    text.append(problem());
    seed.ifPresent(value -> text.append(" (seed ").append(value).append(')'));
    return text.toString();
  }

  private String problem() {
    return switch (kind) {
      case "Divergence" ->
          "diverged: expected " + ValueText.of(expected.orElseThrow())
              + ", actual " + ValueText.of(actual.orElseThrow());
      case "MissingField" ->
          switch (missingFrom.orElseThrow()) {
            case "Specification" -> "is missing from the specification state";
            case "Implementation" -> "is missing from the implementation state";
            default -> "is missing from both states";
          };
      case "UnknownAction" -> "the action is not in the known actions of the driver";
      case "EmptyTrace" -> "the trace has no states";
      case "UnreadableStep" -> "the state is unreadable: " + reason.orElseThrow();
      case "InvalidConfig" -> "invalid config: " + reason.orElseThrow();
      case "DriverError" -> "driver error: " + reason.orElseThrow();
      default -> kind + reason.map(text -> ": " + text).orElse("");
    };
  }
}
