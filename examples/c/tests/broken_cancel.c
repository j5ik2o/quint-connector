#include "broken_cancel.h"

/*
 * A deliberately wrong inventory_cancel(), to show that the replay finds a real
 * bug. It refuses only shipped reservations, so a client that retries a
 * cancellation gets the units returned twice.
 */
inventory_result broken_cancel(inventory *self, const char *id) {
  reservation *found = inventory_find(self, id);
  if (found == NULL) {
    return INVENTORY_UNKNOWN_RESERVATION;
  }
  if (found->status == RESERVATION_SHIPPED) {
    return INVENTORY_RESERVATION_CLOSED;
  }
  found->status = RESERVATION_CANCELLED;
  self->available[found->product] += found->quantity;
  return INVENTORY_ACCEPTED;
}
