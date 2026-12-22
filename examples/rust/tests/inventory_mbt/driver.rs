//! Translates between the Quint specification and [`Inventory`].
//!
//! The driver decides nothing about inventories. It calls the implementation,
//! remembers what the implementation answered, and shows the result in the
//! shape of the specification state.

use std::num::NonZeroU32;

use inventory_example::{Inventory, Rejection, Reservation};
use quint_connector::{Driver, DriverConfig, DriverError, Picks, QuintValue, State};

/// The products of the specification (`PRODUCTS` in `inventory.qnt`).
const PRODUCTS: [&str; 2] = ["keyboard", "mouse"];

pub type Cancel = fn(&mut Inventory, &str) -> Result<(), Rejection>;

pub struct InventoryDriver {
  inventory: Inventory,
  /// The answer to the last request, or `None` before the first one.
  last_answer: Option<Result<(), Rejection>>,
  cancel: Cancel,
}

impl InventoryDriver {
  /// A driver with a new, empty inventory. The tests pass a broken `cancel`
  /// as the negative control.
  pub fn new(cancel: Cancel) -> Self {
    Self { inventory: Inventory::new(), last_answer: None, cancel }
  }

  pub fn config() -> DriverConfig {
    DriverConfig::new(["onHand", "available", "reservations", "lastOutcome"], ["Receive", "Reserve", "Cancel", "Ship"])
  }

  /// The answer to the last request, by its name in the specification.
  pub fn last_outcome(&self) -> &'static str {
    match self.last_answer {
      | None => "NoRequest",
      | Some(Ok(())) => "Accepted",
      | Some(Err(Rejection::DuplicateReservation)) => "DuplicateReservation",
      | Some(Err(Rejection::InsufficientStock)) => "InsufficientStock",
      | Some(Err(Rejection::UnknownReservation)) => "UnknownReservation",
      | Some(Err(Rejection::ReservationClosed)) => "ReservationClosed",
    }
  }
}

impl Driver for InventoryDriver {
  fn step(&mut self, action: &str, picks: &Picks) -> Result<(), DriverError> {
    let text = |name| picks.get(name)?.as_str();
    // A rejection is an answer to compare, not a driver error.
    let answer = match action {
      | "Receive" => {
        self.inventory.receive(text("product")?, quantity(picks)?);
        Ok(())
      },
      | "Reserve" => self.inventory.reserve(text("id")?, text("product")?, quantity(picks)?),
      | "Cancel" => (self.cancel)(&mut self.inventory, text("id")?),
      | "Ship" => self.inventory.ship(text("id")?),
      | other => return Err(format!("no handler for the action {other}").into()),
    };
    self.last_answer = Some(answer);
    Ok(())
  }

  fn project(&self) -> Result<State, DriverError> {
    let inventory = &self.inventory;
    let reservations = inventory.reservations().map(|(id, r)| (id.into(), reservation(r))).collect();
    Ok(State::from([
      ("onHand", per_product(|product| inventory.on_hand(product))),
      ("available", per_product(|product| inventory.available(product))),
      ("reservations", QuintValue::Map(reservations)),
      ("lastOutcome", QuintValue::unit_variant(self.last_outcome())),
    ]))
  }
}

/// Quint integers have no size limit, so a value that does not fit is an error.
fn quantity(picks: &Picks) -> Result<NonZeroU32, String> {
  let value = picks.get("quantity")?.as_int()?;
  u32::try_from(value)
    .ok()
    .and_then(NonZeroU32::new)
    .ok_or_else(|| format!("the pick \"quantity\" must be a positive 32-bit integer, got {value}"))
}

fn per_product(units: impl Fn(&str) -> u64) -> QuintValue {
  QuintValue::Map(PRODUCTS.iter().map(|product| ((*product).into(), units(product).into())).collect())
}

fn reservation(reservation: &Reservation) -> QuintValue {
  QuintValue::record([
    ("product", reservation.product.as_str().into()),
    ("quantity", reservation.quantity.get().into()),
    // The status names are the same on both sides.
    ("status", QuintValue::unit_variant(format!("{:?}", reservation.status))),
  ])
}
