//! Check Rust code against a Quint specification, from an ordinary
//! `cargo test`.
//!
//! Write a [`Driver`], which connects your code to the actions and the state
//! of the specification. Then replay traces with [`QuintReplay`]:
//!
//! ```no_run
//! use quint_connector::{BigInt, Driver, DriverConfig, DriverError, Picks, QuintReplay, State};
//!
//! #[derive(Default)]
//! struct Counter {
//!   count: BigInt,
//! }
//!
//! struct CounterDriver(Counter);
//!
//! impl Driver for CounterDriver {
//!   fn step(&mut self, action: &str, picks: &Picks) -> Result<(), DriverError> {
//!     let amount = picks.get("amount")?.as_int()?;
//!     match action {
//!       | "Increment" => self.0.count += amount,
//!       | "Decrement" => self.0.count -= amount,
//!       | other => return Err(format!("no handler for the action {other}").into()),
//!     }
//!     Ok(())
//!   }
//!
//!   fn project(&self) -> Result<State, DriverError> {
//!     Ok(State::from([("count", self.0.count.clone())]))
//!   }
//! }
//!
//! // With #[test] in your code.
//! fn the_counter_follows_the_specification() {
//!   let config = DriverConfig::new(["count"], ["Increment", "Decrement"]);
//!   let replay = QuintReplay::new(config, |_picks| Ok(CounterDriver(Counter::default())));
//!   replay.replay_files(["tests/traces"]).unwrap();
//! }
//! ```
//!
//! This crate reads no trace and compares no state itself. The replay core of
//! quint-connector does that, in the process of the test. This is not the
//! official `quint-connect` crate.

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
mod failure;
mod picks;
mod replay;

pub use driver::{Driver, DriverConfig, DriverError, State};
pub use failure::ReplayFailedError;
pub use picks::Picks;
pub use replay::{QuintReplay, ReplayPass, Simulation};

// The parts of the core that users see: values, and the report. The rest of
// the core is not a part of this API.
pub use num_bigint::BigInt;
pub use quint_connector_core::{
  Divergence, MissingFrom, Position, QuintValue, ReplayError as ReplayFailure, ReplayOutcome,
};
