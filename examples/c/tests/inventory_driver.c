/*
 * Translates between the Quint specification and the inventory.
 *
 * The driver decides nothing about inventories. It calls the implementation,
 * remembers the answer, and shows the result in the shape of the specification.
 */
#include "broken_cancel.h"
#include "inventory.h"
#include "quint_connector.h"

#include <string.h>

typedef inventory_result cancel_function(inventory *self, const char *id);

typedef struct instance {
  inventory inventory;
  cancel_function *cancel;
  /* The variant of `Outcome` in the specification. */
  const char *last_outcome;
} instance;

/* `PRODUCTS` in the specification, in the order of `product`. */
static const char *const PRODUCT_NAMES[PRODUCT_COUNT] = {"keyboard", "mouse"};

/* `Status` in the specification, in the order of `reservation_status`. */
static const char *const STATUS_NAMES[] = {"Open", "Cancelled", "Shipped"};

/* `Outcome` in the specification, in the order of `inventory_result`. */
static const char *const OUTCOME_NAMES[] = {
    "Accepted", "DuplicateReservation", "InsufficientStock", "UnknownReservation", "ReservationClosed"};

static product pick_product(qc_context *context) {
  const char *name = qc_as_string(context, qc_pick(context, "product"));
  for (int i = 0; i < PRODUCT_COUNT; i++) {
    if (strcmp(PRODUCT_NAMES[i], name) == 0) {
      return (product)i;
    }
  }
  qc_fail(context, "unknown product %s", name);
  return PRODUCT_KEYBOARD;
}

/* Starts every trace with an empty inventory, so that nothing remains from the previous one. */
static void *init(qc_context *context, void *user_data) {
  static instance self;
  (void)context;
  inventory_init(&self.inventory);
  self.cancel = strcmp(user_data, "--broken-cancel") == 0 ? broken_cancel : inventory_cancel;
  self.last_outcome = "NoRequest";
  return &self;
}

static void step(qc_context *context, void *data, const char *action) {
  instance *self = data;
  inventory_result result = INVENTORY_LIMIT_EXCEEDED;
  if (strcmp(action, "Receive") == 0) {
    product product = pick_product(context);
    uint32_t quantity;
    if (qc_as_uint32(context, qc_pick(context, "quantity"), &quantity)) {
      result = inventory_receive(&self->inventory, product, quantity);
    }
  } else if (strcmp(action, "Reserve") == 0) {
    const char *id = qc_as_string(context, qc_pick(context, "id"));
    product product = pick_product(context);
    uint32_t quantity;
    if (qc_as_uint32(context, qc_pick(context, "quantity"), &quantity)) {
      result = inventory_reserve(&self->inventory, id, product, quantity);
    }
  } else if (strcmp(action, "Cancel") == 0) {
    result = self->cancel(&self->inventory, qc_as_string(context, qc_pick(context, "id")));
  } else if (strcmp(action, "Ship") == 0) {
    result = inventory_ship(&self->inventory, qc_as_string(context, qc_pick(context, "id")));
  } else {
    qc_fail(context, "unknown action %s", action);
  }

  if (result == INVENTORY_LIMIT_EXCEEDED) {
    qc_fail(context, "the specification has no answer for a limit of the implementation");
    return;
  }
  /* A rejection is an answer to compare, not a failure of the driver. */
  self->last_outcome = OUTCOME_NAMES[result];
}

static const qc_value *units_per_product(qc_context *context, const uint32_t units[PRODUCT_COUNT]) {
  qc_value *map = qc_map(context);
  for (int i = 0; i < PRODUCT_COUNT; i++) {
    qc_put(context, map, qc_string(context, PRODUCT_NAMES[i]), qc_integer(context, units[i]));
  }
  return map;
}

static const qc_value *all_reservations(qc_context *context, const inventory *inventory) {
  qc_value *map = qc_map(context);
  for (size_t i = 0; i < inventory->reservation_count; i++) {
    const reservation *reservation = &inventory->reservations[i];
    qc_value *record = qc_record(context);
    qc_put_field(context, record, "product", qc_string(context, PRODUCT_NAMES[reservation->product]));
    qc_put_field(context, record, "quantity", qc_integer(context, reservation->quantity));
    qc_put_field(context, record, "status", qc_variant(context, STATUS_NAMES[reservation->status], NULL));
    qc_put(context, map, qc_string(context, reservation->id), record);
  }
  return map;
}

static void project(qc_context *context, void *data, qc_value *state) {
  const instance *self = data;
  qc_put_field(context, state, "onHand", units_per_product(context, self->inventory.on_hand));
  qc_put_field(context, state, "available", units_per_product(context, self->inventory.available));
  qc_put_field(context, state, "reservations", all_reservations(context, &self->inventory));
  qc_put_field(context, state, "lastOutcome", qc_variant(context, self->last_outcome, NULL));
}

int main(int argc, char **argv) {
  static const char *const compare_fields[] = {"onHand", "available", "reservations", "lastOutcome"};
  static const char *const known_actions[] = {"Receive", "Reserve", "Cancel", "Ship"};
  static char no_option[] = "";
  const qc_driver driver = {
      .compare_fields = compare_fields,
      .compare_field_count = 4,
      .known_actions = known_actions,
      .known_action_count = 4,
      .init = init,
      .step = step,
      .project = project,
      /* `--broken-cancel` exists only for the negative control of this sample. */
      .user_data = argc > 1 ? argv[1] : no_option,
  };
  return qc_run(&driver);
}
