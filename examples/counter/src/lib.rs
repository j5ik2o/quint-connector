//! Counter Driver + State example (in-process mode).
//!
//! The counter is the first example for quint-connector. Its
//! behaviour is defined by `spec/counter.qnt`, not by this code:
//! this driver translates Quint actions into calls on a plain Rust
//! counter, and projects the counter's state for comparison.
//!
//! Action / implementation correspondence (see `spec/counter.qnt`):
//! - `init` -> `CounterDriver::init` (count = 0)
//! - `Increment` -> add the `amount` nondet pick (1, 2, or 3)
//! - `Decrement` -> subtract the `amount` nondet pick (1 or 2)
//!
//! The comparison scope is `["count"]`: only the counter value is
//! compared, never the driver's internal state.
//!
//! `CounterDriver::faulty` is the negative control: a deliberately
//! broken driver whose `Increment` adds one too many. Replaying any
//! trace that contains an `Increment` against it must fail, and the
//! failure must name the first divergent step.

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

use num_bigint::BigInt;
use quint_connector_core::domain::replay::{Config, Driver, State, Step};
use quint_connector_core::domain::value::QuintValue;
use std::collections::{BTreeMap, BTreeSet};

/// The implementation under test: a plain counter.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counter {
  /// The current value.
  pub count: BigInt,
}

impl Counter {
  /// A counter at 0.
  pub fn new() -> Self {
    Self::default()
  }
}

/// The observable state of the counter, as compared with the spec.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CounterState {
  /// The compared value.
  pub count: BigInt,
}

impl State<CounterDriver> for CounterState {
  fn from_driver(driver: &CounterDriver) -> Result<Self, String> {
    Ok(CounterState { count: driver.counter.count.clone() })
  }

  fn from_spec(value: &QuintValue) -> Result<Self, String> {
    let count = value
      .field("count")
      .ok_or_else(|| "specification state has no \"count\" field".to_string())?
      .as_int()
      .map_err(|e| format!("specification \"count\" is not an integer: {e}"))?;
    Ok(CounterState { count: count.clone() })
  }

  fn field(&self, name: &str) -> Option<QuintValue> {
    match name {
      | "count" => Some(QuintValue::Int(self.count.clone())),
      | _ => None,
    }
  }
}

/// The driver for the counter example.
#[derive(Clone, Debug, Default)]
pub struct CounterDriver {
  /// The implementation under test.
  pub counter: Counter,
  /// When true, `Increment` adds one too many (the negative
  /// control). Default is false: the correct driver.
  pub faulty: bool,
}

impl CounterDriver {
  /// The correct driver.
  pub fn new() -> Self {
    Self::default()
  }

  /// The deliberately broken driver (negative control).
  pub fn faulty() -> Self {
    Self { counter: Counter::new(), faulty: true }
  }

  /// The config for the counter: compare `count`, know the three
  /// actions of `spec/counter.qnt`.
  pub fn config() -> Config {
    Config {
      compare_fields: vec!["count".to_string()],
      known_actions: ["init", "Increment", "Decrement"].iter().map(|s| s.to_string()).collect::<BTreeSet<_>>(),
    }
  }

  fn amount_of(step: &Step) -> Result<BigInt, String> {
    let pick = step.picks.get("amount").ok_or_else(|| "step has no \"amount\" nondet pick".to_string())?;
    match pick.as_option() {
      | Ok(Some(value)) => value.as_int().cloned().map_err(|e| format!("\"amount\" pick is not an integer: {e}")),
      | Ok(None) => Err("step has amount = None, but the action needs an amount".to_string()),
      | Err(e) => Err(format!("\"amount\" pick is not an Option: {e}")),
    }
  }
}

impl Driver for CounterDriver {
  type State = CounterState;

  // `spec/counter.qnt` picks nothing in `init`: the counter starts at 0.
  fn init(&mut self, _picks: &BTreeMap<String, QuintValue>) -> Result<(), String> {
    self.counter.count = BigInt::from(0);
    Ok(())
  }

  fn step(&mut self, step: &Step) -> Result<(), String> {
    match step.action.as_str() {
      | "Increment" => {
        let amount = Self::amount_of(step)?;
        let add = if self.faulty { amount + 1 } else { amount };
        self.counter.count += add;
        Ok(())
      },
      | "Decrement" => {
        let amount = Self::amount_of(step)?;
        self.counter.count -= amount;
        Ok(())
      },
      | other => Err(format!("counter driver does not know action {other:?}")),
    }
  }
}
