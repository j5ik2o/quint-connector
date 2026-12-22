import { Inventory, type Reservation } from "../src/inventory.ts";

/**
 * An inventory with a deliberate bug, to show that the replay finds a real one. `cancel` refuses only shipped
 * reservations. A client that retries a cancellation gets the units returned twice.
 */
export class BrokenInventory extends Inventory {
  protected override canCancel(reservation: Reservation): boolean {
    return reservation.status !== "shipped";
  }
}
