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

use std::{collections::BTreeSet, path::PathBuf};

use driver::InventoryDriver;
use inventory_example::broken;
use quint_connector_core::{replay_trace, shell::trace_file::read_trace_file, ItfTrace, QuintValue};

const TRACE_COUNT: usize = 3;
const STEPS_PER_TRACE: usize = 20;

fn trace(index: usize) -> ItfTrace {
  let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../inventory/traces/inventory_{index}.itf.json"));
  read_trace_file(&path).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn the_inventory_follows_the_specification() {
  let mut driver = InventoryDriver::new();
  for index in 0..TRACE_COUNT {
    let outcome =
      replay_trace(&trace(index), &mut driver, &InventoryDriver::config(), index).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(outcome.steps_checked, STEPS_PER_TRACE);
  }
}

#[test]
fn cancelling_twice_is_caught_when_it_returns_the_units_twice() {
  let mut driver = InventoryDriver::with_cancel(broken::cancel);
  let error = replay_trace(&trace(0), &mut driver, &InventoryDriver::config(), 0).expect_err("the bug must be found");
  assert_eq!(
    error.to_string(),
    "trace 0 step 15 action Cancel: field available diverged: \
     expected Map(\"keyboard\" -> 3, \"mouse\" -> 8), actual Map(\"keyboard\" -> 3, \"mouse\" -> 9)"
  );
}

// A replay proves nothing about a request that no trace contains.
#[test]
fn the_traces_contain_every_request_with_every_outcome() {
  let mut seen = BTreeSet::new();
  for index in 0..TRACE_COUNT {
    for state in trace(index).states {
      let Some(QuintValue::Variant { tag, .. }) = state.state.get("lastOutcome") else {
        panic!("trace {index} state {} has no outcome", state.index);
      };
      seen.insert(format!("{} -> {tag}", state.action));
    }
  }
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
  assert_eq!(seen, expected.map(String::from).into());
}
