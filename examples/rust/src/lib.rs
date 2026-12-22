//! An inventory that reserves stock for customers.
//!
//! This is ordinary domain code. It does not know that a Quint specification
//! exists. The driver in `tests/inventory_mbt/driver.rs` connects the two.

#![deny(
  missing_docs,
  clippy::missing_safety_doc,
  clippy::missing_errors_doc,
  clippy::missing_panics_doc,
  clippy::doc_markdown,
  clippy::empty_docs,
  clippy::doc_lazy_continuation,
  clippy::suspicious_doc_comments,
  clippy::needless_doctest_main
)]
#![cfg_attr(not(test), deny(clippy::redundant_clone, clippy::unwrap_used))]
#![cfg_attr(not(test), deny(clippy::expect_used))]

use std::{
  collections::{btree_map::Entry, BTreeMap},
  fmt,
  num::NonZeroU32,
};

pub mod broken;

/// What happened to a reservation. Only an open one can still change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReservationStatus {
  /// The units are set aside.
  Open,
  /// The units are available again.
  Cancelled,
  /// The units have left the warehouse.
  Shipped,
}

/// Units of one product, set aside for a customer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reservation {
  /// The reserved product.
  pub product: String,
  /// How many units are reserved.
  pub quantity: NonZeroU32,
  /// Whether the reservation is still open.
  pub status: ReservationStatus,
}

/// Why the inventory refused a request. A refused request changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
  /// The reservation identifier was already used.
  DuplicateReservation,
  /// Not enough units are available.
  InsufficientStock,
  /// No reservation has this identifier.
  UnknownReservation,
  /// The reservation is already cancelled or shipped.
  ReservationClosed,
}

impl fmt::Display for Rejection {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      | Rejection::DuplicateReservation => "the reservation identifier was already used",
      | Rejection::InsufficientStock => "not enough stock is available",
      | Rejection::UnknownReservation => "no reservation has this identifier",
      | Rejection::ReservationClosed => "the reservation is already cancelled or shipped",
    })
  }
}

impl std::error::Error for Rejection {}

#[derive(Clone, Copy, Debug, Default)]
struct Stock {
  on_hand: u64,
  available: u64,
}

/// The stock of every product and every reservation made on it.
#[derive(Clone, Debug, Default)]
pub struct Inventory {
  stock: BTreeMap<String, Stock>,
  reservations: BTreeMap<String, Reservation>,
}

impl Inventory {
  /// An inventory without stock or reservations.
  pub fn new() -> Self {
    Self::default()
  }

  /// Add units that arrived at the warehouse.
  pub fn receive(&mut self, product: &str, quantity: NonZeroU32) {
    let stock = self.stock.entry(product.to_string()).or_default();
    stock.on_hand += u64::from(quantity.get());
    stock.available += u64::from(quantity.get());
  }

  /// Set units aside under an identifier that the caller chooses.
  ///
  /// # Errors
  ///
  /// Refuses an identifier that was already used, and a quantity that is not
  /// available.
  pub fn reserve(&mut self, id: &str, product: &str, quantity: NonZeroU32) -> Result<(), Rejection> {
    let Entry::Vacant(slot) = self.reservations.entry(id.to_string()) else {
      return Err(Rejection::DuplicateReservation);
    };
    let stock = self.stock.get_mut(product).ok_or(Rejection::InsufficientStock)?;
    stock.available = stock.available.checked_sub(u64::from(quantity.get())).ok_or(Rejection::InsufficientStock)?;
    slot.insert(Reservation { product: product.to_string(), quantity, status: ReservationStatus::Open });
    Ok(())
  }

  /// Give the units of an open reservation back.
  ///
  /// # Errors
  ///
  /// Refuses an unknown reservation, and one that is not open.
  pub fn cancel(&mut self, id: &str) -> Result<(), Rejection> {
    let (reservation, stock) = self.open_reservation(id)?;
    reservation.status = ReservationStatus::Cancelled;
    stock.available += u64::from(reservation.quantity.get());
    Ok(())
  }

  /// Send the units of an open reservation to the customer.
  ///
  /// # Errors
  ///
  /// Refuses an unknown reservation, and one that is not open.
  pub fn ship(&mut self, id: &str) -> Result<(), Rejection> {
    let (reservation, stock) = self.open_reservation(id)?;
    reservation.status = ReservationStatus::Shipped;
    stock.on_hand -= u64::from(reservation.quantity.get());
    Ok(())
  }

  /// Units in the warehouse, reserved or not.
  pub fn on_hand(&self, product: &str) -> u64 {
    self.stock.get(product).map_or(0, |stock| stock.on_hand)
  }

  /// Units that a new reservation can take.
  pub fn available(&self, product: &str) -> u64 {
    self.stock.get(product).map_or(0, |stock| stock.available)
  }

  /// Every reservation ever accepted, with its identifier.
  pub fn reservations(&self) -> impl Iterator<Item = (&str, &Reservation)> {
    self.reservations.iter().map(|(id, reservation)| (id.as_str(), reservation))
  }

  fn open_reservation(&mut self, id: &str) -> Result<(&mut Reservation, &mut Stock), Rejection> {
    let reservation = self.reservations.get_mut(id).ok_or(Rejection::UnknownReservation)?;
    if reservation.status != ReservationStatus::Open {
      return Err(Rejection::ReservationClosed);
    }
    let Some(stock) = self.stock.get_mut(&reservation.product) else {
      panic!("a reservation always refers to received stock");
    };
    Ok((reservation, stock))
  }
}
