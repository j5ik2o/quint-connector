/*
 * An inventory that reserves stock for customers.
 *
 * This is ordinary code. It does not know that a Quint specification exists.
 * tests/inventory_driver.c connects the two. It allocates no memory, so it also
 * fits a device with a fixed amount of it.
 */
#ifndef INVENTORY_H
#define INVENTORY_H

#include <stddef.h>
#include <stdint.h>

#define INVENTORY_MAX_RESERVATIONS 16
/* The longest identifier, without the zero byte at the end. */
#define INVENTORY_MAX_ID 15

typedef enum product { PRODUCT_KEYBOARD, PRODUCT_MOUSE, PRODUCT_COUNT } product;

typedef enum reservation_status { RESERVATION_OPEN, RESERVATION_CANCELLED, RESERVATION_SHIPPED } reservation_status;

typedef struct reservation {
  char id[INVENTORY_MAX_ID + 1];
  product product;
  uint32_t quantity;
  reservation_status status;
} reservation;

typedef struct inventory {
  /* Units in the warehouse, reserved or not. */
  uint32_t on_hand[PRODUCT_COUNT];
  /* Units that a new reservation can take. */
  uint32_t available[PRODUCT_COUNT];
  /* Every reservation ever accepted. */
  reservation reservations[INVENTORY_MAX_RESERVATIONS];
  size_t reservation_count;
} inventory;

/* The answer to a request. A request that is not accepted changes nothing. */
typedef enum inventory_result {
  INVENTORY_ACCEPTED,
  INVENTORY_DUPLICATE_RESERVATION,
  INVENTORY_INSUFFICIENT_STOCK,
  INVENTORY_UNKNOWN_RESERVATION,
  INVENTORY_RESERVATION_CLOSED,
  /* Limits of this implementation: a full table, a long identifier, or too many units. */
  INVENTORY_LIMIT_EXCEEDED
} inventory_result;

void inventory_init(inventory *self);
inventory_result inventory_receive(inventory *self, product product, uint32_t quantity);

/* Sets units aside under an identifier that the caller chooses. */
inventory_result inventory_reserve(inventory *self, const char *id, product product, uint32_t quantity);

/* Gives the units of an open reservation back. */
inventory_result inventory_cancel(inventory *self, const char *id);

/* Sends the units of an open reservation to the customer. */
inventory_result inventory_ship(inventory *self, const char *id);

/* Returns NULL if there is no such reservation. */
reservation *inventory_find(inventory *self, const char *id);

#endif
