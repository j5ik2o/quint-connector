#include "inventory.h"

#include <string.h>

void inventory_init(inventory *self) {
  memset(self, 0, sizeof *self);
}

reservation *inventory_find(inventory *self, const char *id) {
  for (size_t i = 0; i < self->reservation_count; i++) {
    if (strcmp(self->reservations[i].id, id) == 0) {
      return &self->reservations[i];
    }
  }
  return NULL;
}

inventory_result inventory_receive(inventory *self, product product, uint32_t quantity) {
  /* There are never more units available than on hand. */
  if (quantity > UINT32_MAX - self->on_hand[product]) {
    return INVENTORY_LIMIT_EXCEEDED;
  }
  self->on_hand[product] += quantity;
  self->available[product] += quantity;
  return INVENTORY_ACCEPTED;
}

inventory_result inventory_reserve(inventory *self, const char *id, product product, uint32_t quantity) {
  if (inventory_find(self, id) != NULL) {
    return INVENTORY_DUPLICATE_RESERVATION;
  }
  if (quantity > self->available[product]) {
    return INVENTORY_INSUFFICIENT_STOCK;
  }
  size_t id_length = strlen(id);
  if (self->reservation_count == INVENTORY_MAX_RESERVATIONS || id_length > INVENTORY_MAX_ID) {
    return INVENTORY_LIMIT_EXCEEDED;
  }
  reservation *added = &self->reservations[self->reservation_count++];
  memcpy(added->id, id, id_length + 1);
  added->product = product;
  added->quantity = quantity;
  added->status = RESERVATION_OPEN;
  self->available[product] -= quantity;
  return INVENTORY_ACCEPTED;
}

inventory_result inventory_cancel(inventory *self, const char *id) {
  reservation *found = inventory_find(self, id);
  if (found == NULL) {
    return INVENTORY_UNKNOWN_RESERVATION;
  }
  if (found->status != RESERVATION_OPEN) {
    return INVENTORY_RESERVATION_CLOSED;
  }
  found->status = RESERVATION_CANCELLED;
  self->available[found->product] += found->quantity;
  return INVENTORY_ACCEPTED;
}

inventory_result inventory_ship(inventory *self, const char *id) {
  reservation *found = inventory_find(self, id);
  if (found == NULL) {
    return INVENTORY_UNKNOWN_RESERVATION;
  }
  if (found->status != RESERVATION_OPEN) {
    return INVENTORY_RESERVATION_CLOSED;
  }
  found->status = RESERVATION_SHIPPED;
  self->on_hand[found->product] -= found->quantity;
  return INVENTORY_ACCEPTED;
}
