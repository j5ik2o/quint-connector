//! Translates between the Quint specification and [`Inventory`].
//!
//! The driver decides nothing about inventories. It calls the implementation,
//! remembers what the implementation answered, and shows the result in the
//! shape of the specification state.

use std::{collections::BTreeMap, num::NonZeroU32};

use inventory_example::{Inventory, Rejection, Reservation};
use num_bigint::BigInt;
use quint_connector_core::{Config, Driver, QuintValue, State, Step};

/// The products of the specification (`PRODUCTS` in `inventory.qnt`).
const PRODUCTS: [&str; 2] = ["keyboard", "mouse"];

type Cancel = fn(&mut Inventory, &str) -> Result<(), Rejection>;

pub struct InventoryDriver {
  inventory: Inventory,
  /// The answer to the last request, or `None` before the first one.
  last_answer: Option<Result<(), Rejection>>,
  cancel: Cancel,
}

impl InventoryDriver {
  pub fn new() -> Self {
    Self::with_cancel(Inventory::cancel)
  }

  /// Use another `cancel`. The negative control passes the broken one.
  pub fn with_cancel(cancel: Cancel) -> Self {
    Self { inventory: Inventory::new(), last_answer: None, cancel }
  }

  pub fn config() -> Config {
    Config {
      compare_fields: ["onHand", "available", "reservations", "lastOutcome"].map(String::from).to_vec(),
      known_actions: ["Receive", "Reserve", "Cancel", "Ship"].map(String::from).into(),
    }
  }
}

impl Driver for InventoryDriver {
  type State = InventoryState;

  // One driver can replay many traces, so `init` discards the previous inventory.
  // The specification picks nothing in `init`.
  fn init(&mut self, _picks: &BTreeMap<String, QuintValue>) -> Result<(), String> {
    self.inventory = Inventory::new();
    self.last_answer = None;
    Ok(())
  }

  fn step(&mut self, step: &Step) -> Result<(), String> {
    // A rejection is an answer to compare, not a driver error.
    let answer = match step.action.as_str() {
      | "Receive" => {
        self.inventory.receive(text(step, "product")?, quantity(step)?);
        Ok(())
      },
      | "Reserve" => self.inventory.reserve(text(step, "id")?, text(step, "product")?, quantity(step)?),
      | "Cancel" => (self.cancel)(&mut self.inventory, text(step, "id")?),
      | "Ship" => self.inventory.ship(text(step, "id")?),
      | other => return Err(format!("unknown action {other:?}")),
    };
    self.last_answer = Some(answer);
    Ok(())
  }
}

/// The compared fields, by name, as Quint values.
#[derive(PartialEq)]
pub struct InventoryState(BTreeMap<String, QuintValue>);

impl State<InventoryDriver> for InventoryState {
  fn from_driver(driver: &InventoryDriver) -> Result<Self, String> {
    let inventory = &driver.inventory;
    let outcome = match driver.last_answer {
      | None => "NoRequest",
      | Some(Ok(())) => "Accepted",
      | Some(Err(Rejection::DuplicateReservation)) => "DuplicateReservation",
      | Some(Err(Rejection::InsufficientStock)) => "InsufficientStock",
      | Some(Err(Rejection::UnknownReservation)) => "UnknownReservation",
      | Some(Err(Rejection::ReservationClosed)) => "ReservationClosed",
    };
    Ok(Self(BTreeMap::from([
      ("onHand".to_string(), per_product(|product| inventory.on_hand(product))),
      ("available".to_string(), per_product(|product| inventory.available(product))),
      (
        "reservations".to_string(),
        QuintValue::Map(inventory.reservations().map(|(id, r)| (string(id), reservation(r))).collect()),
      ),
      ("lastOutcome".to_string(), variant(outcome)),
    ])))
  }

  fn from_spec(value: &QuintValue) -> Result<Self, String> {
    match value {
      | QuintValue::Record(fields) => Ok(Self(fields.clone())),
      | other => Err(format!("expected a state record, got {other}")),
    }
  }

  fn field(&self, name: &str) -> Option<QuintValue> {
    self.0.get(name).cloned()
  }
}

// --- Reading the values that Quint picked ---

fn pick<'a>(step: &'a Step, name: &str) -> Result<&'a QuintValue, String> {
  match step.picks.get(name) {
    | Some(QuintValue::Variant { tag, value }) if tag == "Some" => Ok(value),
    | other => Err(format!("{} needs the pick {name:?}, got {other:?}", step.action)),
  }
}

fn text<'a>(step: &'a Step, name: &str) -> Result<&'a str, String> {
  match pick(step, name)? {
    | QuintValue::Str(text) => Ok(text),
    | other => Err(format!("the pick {name:?} must be a string, got {other}")),
  }
}

/// Quint integers have no size limit, so a value that does not fit is an error.
fn quantity(step: &Step) -> Result<NonZeroU32, String> {
  let value = pick(step, "quantity")?.as_int()?;
  u32::try_from(value)
    .ok()
    .and_then(NonZeroU32::new)
    .ok_or_else(|| format!("the pick \"quantity\" must be a positive 32-bit integer, got {value}"))
}

// --- Writing the implementation state as Quint values ---

fn string(text: &str) -> QuintValue {
  QuintValue::Str(text.to_string())
}

/// A variant without a payload carries the empty tuple.
fn variant(tag: &str) -> QuintValue {
  QuintValue::Variant { tag: tag.to_string(), value: Box::new(QuintValue::Tup(vec![])) }
}

fn per_product(units: impl Fn(&str) -> u64) -> QuintValue {
  QuintValue::Map(PRODUCTS.iter().map(|p| (string(p), QuintValue::Int(BigInt::from(units(p))))).collect())
}

fn reservation(reservation: &Reservation) -> QuintValue {
  QuintValue::Record(BTreeMap::from([
    ("product".to_string(), string(&reservation.product)),
    ("quantity".to_string(), QuintValue::Int(BigInt::from(reservation.quantity.get()))),
    // The status names are the same on both sides.
    ("status".to_string(), variant(&format!("{:?}", reservation.status))),
  ]))
}
