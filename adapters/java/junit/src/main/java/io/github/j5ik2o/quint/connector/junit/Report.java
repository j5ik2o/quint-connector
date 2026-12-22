// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.junit;

import io.github.j5ik2o.quint.connector.InvalidValueException;
import io.github.j5ik2o.quint.connector.Value;
import io.github.j5ik2o.quint.connector.internal.Json;
import io.github.j5ik2o.quint.connector.internal.ValueCodec;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.regex.Pattern;
import org.opentest4j.AssertionFailedError;

/** Reads the {@code --json} report of the core ({@code spec/sidecar-protocol.md} section 5.2). */
final class Report {
  private static final Pattern POSITION = Pattern.compile("[0-9]{1,9}");

  private Report() {}

  static ReplayPass read(CoreProcess.Output output) {
    if (output.standardOutput().isBlank()) {
      throw new AssertionFailedError(
          "quint-connector stopped before the replay, with exit code " + output.exitCode() + ".\n"
              + output.lastErrors());
    }
    ReplayPass pass;
    try {
      Json.Obj report = object(Json.parse(output.standardOutput()));
      Optional<String> seed = optional(report, "seed").map(Report::string);
      String outcome = string(report.get("outcome"));
      if (outcome.equals("fail") && output.exitCode() != 0) {
        ReplayFailure failure = failure(object(report.get("failure")), seed);
        throw ReplayFailedError.of(failure);
      }
      if (!outcome.equals("pass") || output.exitCode() != 0) {
        throw new InvalidValueException(
            "the outcome " + outcome + " does not fit the exit code " + output.exitCode());
      }
      pass = new ReplayPass(traces(report.get("traces")), seed);
    } catch (InvalidValueException e) {
      throw new AssertionFailedError(
          "The report of quint-connector is unreadable: " + e.getMessage()
              + ". Install the version of quint-connector that belongs to this library.\n"
              + "Exit code " + output.exitCode() + ", report: " + output.standardOutput().strip(),
          e);
    }
    return pass;
  }

  private static List<ReplayPass.Trace> traces(Json json) {
    List<ReplayPass.Trace> traces = new ArrayList<>();
    if (json instanceof Json.Arr array) {
      for (Json element : array.elements()) {
        Json.Obj trace = object(element);
        traces.add(
            new ReplayPass.Trace(
                position(trace.get("trace_index")), position(trace.get("steps_checked"))));
      }
    }
    if (traces.isEmpty()) {
      throw new InvalidValueException("a pass without a trace");
    }
    return traces;
  }

  private static ReplayFailure failure(Json.Obj json, Optional<String> seed) {
    String kind = string(json.get("kind"));
    List<String> required =
        switch (kind) {
          case "Divergence" ->
              List.of("trace_index", "step_index", "action", "field", "expected", "actual");
          case "MissingField" ->
              List.of("trace_index", "step_index", "action", "field", "missing_from");
          case "UnknownAction" -> List.of("trace_index", "step_index", "action");
          case "UnreadableStep" -> List.of("trace_index", "step_index", "reason");
          case "EmptyTrace" -> List.of("trace_index");
          case "InvalidConfig", "DriverError" -> List.of("reason");
          default -> throw new InvalidValueException("unknown kind of failure " + kind);
        };
    required.forEach(json::get);
    return new ReplayFailure(
        kind,
        optional(json, "trace_index").map(Report::position),
        optional(json, "step_index").map(Report::position),
        optional(json, "action").map(Report::string),
        optional(json, "field").map(Report::string),
        value(json, "expected"),
        value(json, "actual"),
        optional(json, "missing_from").map(Report::string),
        optional(json, "reason").map(Report::string),
        seed);
  }

  private static Optional<Value> value(Json.Obj json, String key) {
    return optional(json, key).map(ValueCodec::fromJson);
  }

  private static Optional<Json> optional(Json.Obj json, String key) {
    return Optional.ofNullable(json.members().get(key));
  }

  private static Json.Obj object(Json json) {
    if (json instanceof Json.Obj object) {
      return object;
    }
    throw new InvalidValueException("not an object: " + json.write());
  }

  private static String string(Json json) {
    if (json instanceof Json.Str string) {
      return string.value();
    }
    throw new InvalidValueException("not a string: " + json.write());
  }

  private static int position(Json json) {
    if (json instanceof Json.Num number && POSITION.matcher(number.text()).matches()) {
      return Integer.parseInt(number.text());
    }
    throw new InvalidValueException("not a position: " + json.write());
  }
}
