/**
 * An inventory that reserves stock for customers.
 *
 * This is ordinary domain code. It does not know that a Quint specification exists. `test/inventory-driver.ts`
 * connects the two.
 */

/** What happened to a reservation. Only an open one can still change. */
export type ReservationStatus = "open" | "cancelled" | "shipped";

/** Units of one product, set aside for a customer. */
export interface Reservation {
  readonly product: string;
  readonly quantity: number;
  readonly status: ReservationStatus;
}

export type RejectionReason =
  | "duplicate reservation"
  | "insufficient stock"
  | "unknown reservation"
  | "reservation closed";

/** The inventory refused a request. A refused request changes nothing. */
export class RequestRejected extends Error {
  readonly reason: RejectionReason;

  constructor(reason: RejectionReason) {
    super(reason);
    this.reason = reason;
  }
}

interface Stock {
  readonly onHand: number;
  readonly available: number;
}

export class Inventory {
  readonly #stock = new Map<string, Stock>();
  readonly #reservations = new Map<string, Reservation>();

  /** Adds units that arrived at the warehouse. */
  receive(product: string, quantity: number): void {
    requirePositive(quantity);
    this.#changeStock(product, quantity, quantity);
  }

  /** Sets units aside under an identifier that the caller chooses. */
  reserve(id: string, product: string, quantity: number): void {
    requirePositive(quantity);
    if (this.#reservations.has(id)) {
      throw new RequestRejected("duplicate reservation");
    }
    if (quantity > this.available(product)) {
      throw new RequestRejected("insufficient stock");
    }
    this.#changeStock(product, 0, -quantity);
    this.#reservations.set(id, { product, quantity, status: "open" });
  }

  /** Gives the units of an open reservation back. */
  cancel(id: string): void {
    const reservation = this.#reservation(id);
    if (!this.canCancel(reservation)) {
      throw new RequestRejected("reservation closed");
    }
    this.#changeStock(reservation.product, 0, reservation.quantity);
    this.#reservations.set(id, { ...reservation, status: "cancelled" });
  }

  /** Sends the units of an open reservation to the customer. */
  ship(id: string): void {
    const reservation = this.#reservation(id);
    if (reservation.status !== "open") {
      throw new RequestRejected("reservation closed");
    }
    this.#changeStock(reservation.product, -reservation.quantity, 0);
    this.#reservations.set(id, { ...reservation, status: "shipped" });
  }

  /** Units in the warehouse, reserved or not. */
  onHand(product: string): number {
    return this.#stock.get(product)?.onHand ?? 0;
  }

  /** Units that a new reservation can take. */
  available(product: string): number {
    return this.#stock.get(product)?.available ?? 0;
  }

  /** Every reservation ever accepted, by identifier. */
  get reservations(): ReadonlyMap<string, Reservation> {
    return this.#reservations;
  }

  protected canCancel(reservation: Reservation): boolean {
    return reservation.status === "open";
  }

  #reservation(id: string): Reservation {
    const reservation = this.#reservations.get(id);
    if (reservation === undefined) {
      throw new RequestRejected("unknown reservation");
    }
    return reservation;
  }

  #changeStock(product: string, onHand: number, available: number): void {
    this.#stock.set(product, {
      onHand: this.onHand(product) + onHand,
      available: this.available(product) + available,
    });
  }
}

function requirePositive(quantity: number): void {
  if (!Number.isSafeInteger(quantity) || quantity <= 0) {
    throw new RangeError(`the quantity must be a positive integer, got ${quantity}`);
  }
}
