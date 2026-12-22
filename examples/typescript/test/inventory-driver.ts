/**
 * The driver program. It translates between the Quint specification and the inventory.
 *
 * The driver decides nothing about inventories. It calls the implementation, remembers what the implementation
 * answered, and shows the result in the shape of the specification state.
 */

import {
  asNumber,
  asString,
  type Driver,
  type Picks,
  QuintMap,
  QuintVariant,
  runDriver,
} from "@j5ik2o/quint-connector";
import {
  Inventory,
  type RejectionReason,
  RequestRejected,
  type Reservation,
  type ReservationStatus,
} from "../src/inventory.ts";
import { BrokenInventory } from "./broken-inventory.ts";

/** The products of the specification (`PRODUCTS` in `inventory.qnt`). */
const PRODUCTS = ["keyboard", "mouse"];

const STATUS: Record<ReservationStatus, string> = {
  open: "Open",
  cancelled: "Cancelled",
  shipped: "Shipped",
};

const OUTCOME: Record<RejectionReason, string> = {
  "duplicate reservation": "DuplicateReservation",
  "insufficient stock": "InsufficientStock",
  "unknown reservation": "UnknownReservation",
  "reservation closed": "ReservationClosed",
};

class InventoryDriver implements Driver {
  readonly #inventory: Inventory;
  /** The answer to the last request, as a variant of `Outcome` in the specification. */
  #lastOutcome = "NoRequest";

  constructor(inventory: Inventory) {
    this.#inventory = inventory;
  }

  step(action: string, picks: Picks): void {
    try {
      this.#request(action, picks);
      this.#lastOutcome = "Accepted";
    } catch (error) {
      if (!(error instanceof RequestRejected)) {
        throw error;
      }
      // A rejection is an answer to compare, not a driver error. Every other error fails the replay.
      this.#lastOutcome = OUTCOME[error.reason];
    }
  }

  project() {
    const inventory = this.#inventory;
    return {
      onHand: perProduct((product) => inventory.onHand(product)),
      available: perProduct((product) => inventory.available(product)),
      reservations: new QuintMap(
        Array.from(inventory.reservations, ([id, reservation]) => [id, writeReservation(reservation)] as const),
      ),
      lastOutcome: new QuintVariant(this.#lastOutcome),
    };
  }

  #request(action: string, picks: Picks): void {
    const id = () => asString(picks.get("id"));
    const product = () => asString(picks.get("product"));
    // Quint integers have no size limit. `asNumber` fails if a number cannot hold the value exactly.
    const quantity = () => asNumber(picks.get("quantity"));
    switch (action) {
      case "Receive":
        this.#inventory.receive(product(), quantity());
        break;
      case "Reserve":
        this.#inventory.reserve(id(), product(), quantity());
        break;
      case "Cancel":
        this.#inventory.cancel(id());
        break;
      case "Ship":
        this.#inventory.ship(id());
        break;
      default:
        throw new Error(`no handler for the action ${action}`);
    }
  }
}

function perProduct(units: (product: string) => number): QuintMap {
  return new QuintMap(PRODUCTS.map((product) => [product, BigInt(units(product))] as const));
}

function writeReservation({ product, quantity, status }: Reservation) {
  return { product, quantity: BigInt(quantity), status: new QuintVariant(STATUS[status]) };
}

const broken = process.argv.includes("--broken");

// quint-connector starts this program. The second argument creates a new driver, with a new inventory, for every trace.
await runDriver(
  {
    compareFields: ["onHand", "available", "reservations", "lastOutcome"],
    knownActions: ["Receive", "Reserve", "Cancel", "Ship"],
  },
  () => new InventoryDriver(broken ? new BrokenInventory() : new Inventory()),
);
