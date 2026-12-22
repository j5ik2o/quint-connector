// SPDX-License-Identifier: Apache-2.0 OR MIT
package com.example.inventory;

import io.github.j5ik2o.quint.connector.Driver;
import io.github.j5ik2o.quint.connector.DriverConfig;
import io.github.j5ik2o.quint.connector.DriverProcess;
import io.github.j5ik2o.quint.connector.Picks;
import io.github.j5ik2o.quint.connector.Value;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.ToLongFunction;

/**
 * Translates between the Quint specification and {@link Inventory}.
 *
 * <p>The driver decides nothing about inventories. It calls the implementation, remembers what the
 * implementation answered, and shows the result in the shape of the specification state.
 */
final class InventoryDriver implements Driver {
  /** Runs the broken inventory instead of the real one. */
  static final String BROKEN = "--broken";

  /** The products of the specification ({@code PRODUCTS} in {@code inventory.qnt}). */
  private static final List<String> PRODUCTS = List.of("keyboard", "mouse");

  private static final DriverConfig CONFIG =
      new DriverConfig(
          List.of("onHand", "available", "reservations", "lastOutcome"),
          List.of("Receive", "Reserve", "Cancel", "Ship"));

  private final Inventory inventory;
  /** The answer to the last request, as a variant of {@code Outcome} in the specification. */
  private String lastOutcome = "NoRequest";

  private InventoryDriver(Inventory inventory) {
    this.inventory = inventory;
  }

  // quint-connector starts this program. The second argument of `run` is `init`: it creates a new
  // driver, with a new inventory, for every trace.
  public static void main(String[] arguments) {
    boolean broken = List.of(arguments).contains(BROKEN);
    DriverProcess.run(
        CONFIG, picks -> new InventoryDriver(broken ? new BrokenInventory() : new Inventory()));
  }

  @Override
  public void step(String action, Picks picks) {
    try {
      switch (action) {
        case "Receive" -> inventory.receive(product(picks), quantity(picks));
        case "Reserve" -> inventory.reserve(id(picks), product(picks), quantity(picks));
        case "Cancel" -> inventory.cancel(id(picks));
        case "Ship" -> inventory.ship(id(picks));
        default -> throw new IllegalArgumentException("unknown action " + action);
      }
      lastOutcome = "Accepted";
    } catch (RequestRejectedException rejection) {
      // A rejection is an answer to compare, not a driver error. Other exceptions fail the replay.
      lastOutcome = outcome(rejection.reason());
    }
  }

  @Override
  public Map<String, Value> project() {
    return Map.of(
        "onHand", perProduct(inventory::onHand),
        "available", perProduct(inventory::available),
        "reservations", reservations(),
        "lastOutcome", Value.variant(lastOutcome));
  }

  // --- Reading the values that Quint picked ---

  private static String id(Picks picks) {
    return picks.get("id").asString();
  }

  private static String product(Picks picks) {
    return picks.get("product").asString();
  }

  /** Quint integers have no size limit, so a value that does not fit is an error. */
  private static int quantity(Picks picks) {
    return picks.get("quantity").asIntExact();
  }

  // --- Writing the implementation state as Quint values ---

  private static Value perProduct(ToLongFunction<String> units) {
    Map<Value, Value> entries = new HashMap<>();
    for (String product : PRODUCTS) {
      entries.put(Value.of(product), Value.of(units.applyAsLong(product)));
    }
    return Value.map(entries);
  }

  private Value reservations() {
    Map<Value, Value> entries = new HashMap<>();
    inventory
        .reservations()
        .forEach(
            (id, reservation) ->
                entries.put(
                    Value.of(id),
                    Value.record(
                        Map.of(
                            "product", Value.of(reservation.product()),
                            "quantity", Value.of(reservation.quantity()),
                            "status", Value.variant(status(reservation.status()))))));
    return Value.map(entries);
  }

  private static String status(ReservationStatus status) {
    return switch (status) {
      case OPEN -> "Open";
      case CANCELLED -> "Cancelled";
      case SHIPPED -> "Shipped";
    };
  }

  private static String outcome(RequestRejectedException.Reason reason) {
    return switch (reason) {
      case DUPLICATE_RESERVATION -> "DuplicateReservation";
      case INSUFFICIENT_STOCK -> "InsufficientStock";
      case UNKNOWN_RESERVATION -> "UnknownReservation";
      case RESERVATION_CLOSED -> "ReservationClosed";
    };
  }
}
