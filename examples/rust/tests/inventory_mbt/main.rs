//! Replays the shared inventory traces against the Rust inventory.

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

mod driver;

use std::{cell::RefCell, collections::BTreeSet, rc::Rc};

use driver::{Cancel, InventoryDriver};
use inventory_example::{broken, Inventory};
use quint_connector::{Driver, DriverError, Picks, QuintReplay, State};

/// `cargo test` runs the tests in the directory of the package.
const TRACES: &str = "../inventory/traces";
const TRACE_COUNT: usize = 3;
const STEPS_PER_TRACE: usize = 20;

fn replay(cancel: Cancel) -> QuintReplay<InventoryDriver> {
  QuintReplay::new(InventoryDriver::config(), move |_picks| Ok(InventoryDriver::new(cancel)))
}

#[test]
fn the_inventory_follows_the_specification() {
  let pass = replay(Inventory::cancel).replay_files([TRACES]).unwrap();
  let steps: Vec<usize> = pass.traces().iter().map(|trace| trace.steps_checked).collect();
  assert_eq!(steps, [STEPS_PER_TRACE; TRACE_COUNT]);
}

#[test]
fn cancelling_twice_is_caught_when_it_returns_the_units_twice() {
  let error = replay(broken::cancel).replay_files([TRACES]).expect_err("the bug must be found");
  assert_eq!(
    error.to_string(),
    "trace 0 step 15 action Cancel: field available diverged: \
     expected Map(\"keyboard\" -> 3, \"mouse\" -> 8), actual Map(\"keyboard\" -> 3, \"mouse\" -> 9)"
  );
}

/// Records each request with its outcome. When the replay passes, the outcome
/// is the one in the trace.
struct Recorder {
  driver: InventoryDriver,
  seen: Rc<RefCell<BTreeSet<String>>>,
}

impl Recorder {
  fn record(&self, action: &str) {
    self.seen.borrow_mut().insert(format!("{action} -> {}", self.driver.last_outcome()));
  }
}

impl Driver for Recorder {
  fn step(&mut self, action: &str, picks: &Picks) -> Result<(), DriverError> {
    self.driver.step(action, picks)?;
    self.record(action);
    Ok(())
  }

  fn project(&self) -> Result<State, DriverError> {
    self.driver.project()
  }
}

// A replay proves nothing about a request that no trace contains.
#[test]
fn the_traces_contain_every_request_with_every_outcome() {
  let seen = Rc::new(RefCell::new(BTreeSet::new()));
  let recorded = Rc::clone(&seen);
  let replay = QuintReplay::new(InventoryDriver::config(), move |_picks| {
    let recorder = Recorder { driver: InventoryDriver::new(Inventory::cancel), seen: Rc::clone(&recorded) };
    recorder.record("init");
    Ok(recorder)
  });
  replay.replay_files([TRACES]).unwrap();

  let expected = [
    "init -> NoRequest",
    "Receive -> Accepted",
    "Reserve -> Accepted",
    "Reserve -> DuplicateReservation",
    "Reserve -> InsufficientStock",
    "Cancel -> Accepted",
    "Cancel -> UnknownReservation",
    "Cancel -> ReservationClosed",
    "Ship -> Accepted",
    "Ship -> UnknownReservation",
    "Ship -> ReservationClosed",
  ];
  assert_eq!(*seen.borrow(), expected.map(String::from).into());
}
