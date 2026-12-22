// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector;

import io.github.j5ik2o.quint.connector.internal.Json;
import io.github.j5ik2o.quint.connector.internal.ValueCodec;
import java.lang.ref.WeakReference;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** The exchange of one process. It accepts the requests only in the order of the protocol. */
final class Session {
  private final DriverConfig config;
  private final DriverFactory factory;
  // Weak, so that the implementations of finished traces can be collected.
  private final List<WeakReference<Driver>> usedDrivers = new ArrayList<>();

  private boolean awaitsHello = true;
  private boolean greeted;
  private Trace trace;
  // Null until the first init, which can have any index.
  private Long nextTrace;

  /** The trace that is being replayed. {@code nextStep} is the only step that may come next. */
  private record Trace(Driver driver, long index, long nextStep) {}

  Session(DriverConfig config, DriverFactory factory) {
    this.config = config;
    this.factory = factory;
  }

  Json.Obj handle(Request request) throws Exception {
    if (request instanceof Request.Hello hello) {
      return hello(hello);
    }
    if (request instanceof Request.Init init) {
      return init(init);
    }
    if (request instanceof Request.Step step) {
      return step(step);
    }
    // The core can send shutdown at any point, because it also does so after a failure.
    close();
    return ok(Map.of());
  }

  private Json.Obj hello(Request.Hello request) {
    if (!awaitsHello) {
      throw new IllegalStateException("hello is not the first request");
    }
    awaitsHello = false;
    greeted = request.isSameVersion();
    Map<String, Json> members = new LinkedHashMap<>();
    members.put("protocol_version", new Json.Num(Integer.toString(Request.PROTOCOL_VERSION)));
    members.put("compare_fields", strings(config.compareFields()));
    members.put("known_actions", strings(config.knownActions()));
    return ok(members);
  }

  private Json.Obj init(Request.Init request) throws Exception {
    if (!greeted) {
      throw new IllegalStateException("init before a hello with protocol version " + Request.PROTOCOL_VERSION);
    }
    if (nextTrace != null && request.traceIndex() != nextTrace) {
      throw new IllegalStateException(
          "expected trace " + nextTrace + ", got trace " + request.traceIndex());
    }
    nextTrace = request.traceIndex() + 1;
    close();
    Driver driver = factory.init(request.picks());
    if (driver == null || usedDrivers.stream().anyMatch(used -> used.refersTo(driver))) {
      throw new IllegalStateException("init must create a new driver for every trace");
    }
    usedDrivers.add(new WeakReference<>(driver));
    trace = new Trace(driver, request.traceIndex(), 1);
    return state(driver);
  }

  private Json.Obj step(Request.Step request) throws Exception {
    if (trace == null) {
      throw new IllegalStateException("step without a successful init");
    }
    if (request.traceIndex() != trace.index() || request.stepIndex() != trace.nextStep()) {
      throw new IllegalStateException(
          "expected trace " + trace.index() + " step " + trace.nextStep()
              + ", got trace " + request.traceIndex() + " step " + request.stepIndex());
    }
    if (!config.knownActions().contains(request.action())) {
      throw new IllegalArgumentException("unknown action " + request.action());
    }
    trace.driver().step(request.action(), request.picks());
    trace = new Trace(trace.driver(), trace.index(), trace.nextStep() + 1);
    return state(trace.driver());
  }

  /**
   * Releases the driver of the current trace. No step is possible until the next init, and no hello
   * at all. This also runs after every request that failed.
   */
  void close() throws Exception {
    awaitsHello = false;
    if (trace != null) {
      Driver driver = trace.driver();
      trace = null;
      driver.close();
    }
  }

  private static Json.Obj state(Driver driver) throws Exception {
    return ok(Map.of("state", ValueCodec.toJson(driver.project())));
  }

  private static Json.Obj ok(Map<String, Json> members) {
    Map<String, Json> reply = new LinkedHashMap<>();
    reply.put("ok", new Json.Bool(true));
    reply.putAll(members);
    return new Json.Obj(reply);
  }

  private static Json strings(List<String> values) {
    return new Json.Arr(values.stream().<Json>map(Json.Str::new).toList());
  }
}
