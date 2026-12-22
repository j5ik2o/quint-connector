// SPDX-License-Identifier: Apache-2.0 OR MIT
package io.github.j5ik2o.quint.connector.conformance;

import io.github.j5ik2o.quint.connector.Driver;
import io.github.j5ik2o.quint.connector.DriverConfig;
import io.github.j5ik2o.quint.connector.DriverProcess;
import io.github.j5ik2o.quint.connector.Picks;
import io.github.j5ik2o.quint.connector.Value;
import java.math.BigInteger;
import java.util.List;
import java.util.Map;

/** The driver of the {@code counter} suite in {@code spec/conformance/README.md}. */
public final class CounterDriver implements Driver {
  /** The implementation under test. */
  private static class Counter {
    private BigInteger count = BigInteger.ZERO;

    void increment(BigInteger amount) {
      count = count.add(amount);
    }

    void decrement(BigInteger amount) {
      count = count.subtract(amount);
    }
  }

  private static final class BrokenCounter extends Counter {
    @Override
    void increment(BigInteger amount) {
      super.increment(amount.add(BigInteger.ONE));
    }
  }

  private static final DriverConfig CONFIG =
      new DriverConfig(List.of("count"), List.of("Increment", "Decrement"));

  private final Counter counter;

  private CounterDriver(Counter counter) {
    this.counter = counter;
  }

  /** Runs the correct implementation, or the broken one with {@code --broken}. */
  public static void main(String[] args) {
    boolean broken = List.of(args).contains("--broken");
    DriverProcess.run(CONFIG, picks -> new CounterDriver(broken ? new BrokenCounter() : new Counter()));
  }

  @Override
  public void step(String action, Picks picks) {
    BigInteger amount = picks.get("amount").asInteger();
    switch (action) {
      case "Increment" -> counter.increment(amount);
      case "Decrement" -> counter.decrement(amount);
      default -> throw new IllegalArgumentException("unknown action " + action);
    }
  }

  @Override
  public Map<String, Value> project() {
    return Map.of("count", Value.of(counter.count));
  }
}
