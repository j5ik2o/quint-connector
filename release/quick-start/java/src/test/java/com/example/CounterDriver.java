// SPDX-License-Identifier: Apache-2.0 OR MIT
package com.example;

import io.github.j5ik2o.quint.connector.Driver;
import io.github.j5ik2o.quint.connector.DriverConfig;
import io.github.j5ik2o.quint.connector.DriverProcess;
import io.github.j5ik2o.quint.connector.Picks;
import io.github.j5ik2o.quint.connector.Value;
import java.math.BigInteger;
import java.util.List;
import java.util.Map;

/** The driver from adapters/java/README.md, with a bug that an argument switches on. */
public final class CounterDriver implements Driver {
  private final Counter counter = new Counter();
  private final BigInteger bug;

  private CounterDriver(BigInteger bug) {
    this.bug = bug;
  }

  public static void main(String[] args) {
    BigInteger bug = args.length > 0 ? BigInteger.ONE : BigInteger.ZERO;
    DriverProcess.run(
        new DriverConfig(List.of("count"), List.of("Increment", "Decrement")),
        picks -> new CounterDriver(bug));
  }

  @Override
  public void step(String action, Picks picks) {
    BigInteger amount = picks.get("amount").asInteger();
    switch (action) {
      case "Increment" -> counter.increment(amount.add(bug));
      case "Decrement" -> counter.decrement(amount);
      default -> throw new IllegalArgumentException("unknown action " + action);
    }
  }

  @Override
  public Map<String, Value> project() {
    return Map.of("count", Value.of(counter.count()));
  }
}
