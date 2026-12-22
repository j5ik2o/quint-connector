//! What a user of the library sees when a replay does not pass.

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

use quint_connector::{
  BigInt, Driver, DriverConfig, DriverError, Picks, QuintReplay, ReplayFailedError, Simulation, State,
};
use std::{cell::Cell, rc::Rc};

const COUNTER_0: &str = "../../spec/conformance/counter_0.itf.json";
const COUNTER_1: &str = "../../spec/conformance/counter_1.itf.json";

type Step = fn(&mut BigInt, &str, &Picks) -> Result<(), DriverError>;

struct CounterDriver {
  count: BigInt,
  step: Step,
  field: &'static str,
}

impl Driver for CounterDriver {
  fn step(&mut self, action: &str, picks: &Picks) -> Result<(), DriverError> {
    (self.step)(&mut self.count, action, picks)
  }

  fn project(&self) -> Result<State, DriverError> {
    Ok(State::from([(self.field, self.count.clone())]))
  }
}

fn count(count: &mut BigInt, action: &str, picks: &Picks) -> Result<(), DriverError> {
  let amount = picks.get("amount")?.as_int()?;
  *count += if action == "Increment" { amount.clone() } else { -amount };
  Ok(())
}

fn counter(step: Step) -> QuintReplay<CounterDriver> {
  let config = DriverConfig::new(["count"], ["Increment", "Decrement"]);
  QuintReplay::new(config, move |_| Ok(CounterDriver { count: BigInt::from(0), step, field: "count" }))
}

fn failure(step: Step) -> String {
  counter(step).replay_files([COUNTER_0]).unwrap_err().to_string()
}

#[test]
fn a_divergence_reads_like_the_report_of_the_program() {
  let one_too_many = |n: &mut BigInt, action: &str, picks: &Picks| {
    *n += i32::from(action == "Increment");
    count(n, action, picks)
  };
  let text = "trace 0 step 3 action Increment: field count diverged: expected 0, actual 1";
  assert_eq!(failure(one_too_many), text);

  let error: ReplayFailedError = counter(one_too_many).seed("0x51ab").replay_files([COUNTER_0]).unwrap_err();
  assert_eq!(error.to_string(), format!("{text} (seed 0x51ab)"));
  // `unwrap` and a test that returns the error show `Debug`.
  assert_eq!(format!("{error:?}"), error.to_string());
}

#[test]
fn an_error_and_a_panic_of_the_driver_are_reported_with_the_position() {
  let position = "trace 0 step 1 action Decrement: driver error";
  assert_eq!(failure(|_, _, _| Err("out of stock".into())), format!("{position}: out of stock"));
  assert_eq!(failure(|n, _, _| panic!("no {n}")), format!("{position}: panicked: no 0"));
  assert_eq!(failure(|_, _, _| panic!("a constant")), format!("{position}: panicked: a constant"));

  let config = DriverConfig::new(["count"], ["Increment"]);
  let replay = QuintReplay::<CounterDriver>::new(config, |_| Err("no database".into()));
  let error = replay.replay_files([COUNTER_0]).unwrap_err();
  assert_eq!(error.to_string(), "trace 0 step 0 action init: driver error: no database");
}

/// An error that cannot be shown.
#[derive(Debug)]
struct Unprintable;

impl std::fmt::Display for Unprintable {
  fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    panic!("no text")
  }
}

impl std::error::Error for Unprintable {}

#[test]
fn a_panic_of_an_error_of_the_driver_is_reported_with_the_position() {
  let text = "trace 0 step 1 action Decrement: driver error: panicked: no text";
  assert_eq!(failure(|_, _, _| Err(Unprintable.into())), text);
}

#[test]
fn a_pick_with_a_wrong_name_is_an_error_even_if_it_is_optional() {
  let text = failure(|_, _, picks| picks.get_optional("amuont").map(|_| ()).map_err(Into::into));
  assert!(text.ends_with(r#"driver error: there is no pick "amuont", the picks are ["amount"]"#), "{text}");
}

#[test]
fn a_wrong_config_or_a_missing_field_never_passes() {
  let replay = |fields: &[&str], actions: &[&str], field| {
    let config = DriverConfig::new(fields.to_vec(), actions.to_vec());
    let replay = QuintReplay::new(config, move |_| Ok(CounterDriver { count: BigInt::from(0), step: count, field }));
    replay.replay_files([COUNTER_0]).unwrap_err().to_string()
  };
  let actions = ["Increment", "Decrement"];
  assert!(replay(&[], &actions, "count").starts_with("invalid config: comparison scope is empty"));
  assert_eq!(replay(&["count"], &[], "count"), "invalid config: known action table is empty");
  assert_eq!(replay(&["count", "count"], &actions, "count"), r#"invalid config: "compare_fields" holds "count" twice"#);
  assert_eq!(replay(&["count"], &["Increment"], "count"), r#"trace 0 step 1: unknown action "Decrement""#);
  let missing = "trace 0 step 0 action init: field";
  assert_eq!(
    replay(&["count"], &actions, "total"),
    format!("{missing} count is missing from the implementation state")
  );
  assert_eq!(replay(&["cuont"], &actions, "count"), format!("{missing} cuont is missing from both states"));
}

#[test]
fn traces_that_cannot_be_read_never_pass() {
  let replay = counter(count);
  let no_files: [&str; 0] = [];
  let error = replay.replay_files(no_files).unwrap_err();
  assert_eq!(error.to_string(), "invalid config: there is no trace to replay");

  for (path, text) in [
    ("missing.itf.json", "cannot read trace file missing.itf.json"),
    ("src", "the directory src has no .itf.json file"),
    ("Cargo.toml", "cannot parse trace file Cargo.toml"),
  ] {
    let error = replay.replay_files([COUNTER_0, path]).unwrap_err();
    assert!(error.to_string().starts_with(text), "{error}");
    assert_eq!(error.failure(), None);
  }
}

#[test]
fn a_wrong_seed_or_a_missing_quint_never_passes() {
  let simulation = Simulation::new("counter.qnt", "counter").quint("no-such-quint");
  let error = counter(count).seed("0x51ab").run(&simulation).unwrap_err();
  let text = error.to_string();
  assert!(text.starts_with("cannot run no-such-quint --version") && text.ends_with(" (seed 0x51ab)"), "{text}");
  assert_eq!((error.failure(), error.seed()), (None, Some("0x51ab")));

  let wrong = counter(count).seed("51ab");
  for error in [wrong.run(&simulation).unwrap_err(), wrong.replay_files([COUNTER_0]).unwrap_err()] {
    assert_eq!(error.to_string(), r#"invalid seed: seed "51ab" must start with 0x"#);
  }
}

/// Counts the drivers that are alive.
struct Tracked(CounterDriver, Rc<Cell<u32>>);

impl Drop for Tracked {
  fn drop(&mut self) {
    self.1.set(self.1.get() - 1);
  }
}

impl Driver for Tracked {
  fn step(&mut self, action: &str, picks: &Picks) -> Result<(), DriverError> {
    self.0.step(action, picks)
  }

  fn project(&self) -> Result<State, DriverError> {
    self.0.project()
  }
}

#[test]
fn every_trace_gets_a_new_driver_after_the_previous_one_is_dropped() {
  let alive = Rc::new(Cell::new(0));
  let created = Rc::new(Cell::new(0));
  let (alive_now, created_now) = (Rc::clone(&alive), Rc::clone(&created));
  let config = DriverConfig::new(["count"], ["Increment", "Decrement"]);
  let replay = QuintReplay::new(config, move |_| {
    assert_eq!(alive_now.replace(1), 0);
    created_now.set(created_now.get() + 1);
    let driver = CounterDriver { count: BigInt::from(0), step: count, field: "count" };
    Ok(Tracked(driver, Rc::clone(&alive_now)))
  });
  replay.replay_files([COUNTER_0, COUNTER_1]).unwrap();
  assert_eq!((created.get(), alive.get()), (2, 0));
}

struct PanicsAtTheEnd(CounterDriver);

impl Drop for PanicsAtTheEnd {
  fn drop(&mut self) {
    panic!("cannot close");
  }
}

impl Driver for PanicsAtTheEnd {
  fn step(&mut self, action: &str, picks: &Picks) -> Result<(), DriverError> {
    self.0.step(action, picks)
  }

  fn project(&self) -> Result<State, DriverError> {
    self.0.project()
  }
}

#[test]
fn a_panic_at_the_end_of_a_trace_fails_the_replay_but_hides_no_other_failure() {
  let failure = |step: Step, traces: &[&str]| {
    let config = DriverConfig::new(["count"], ["Increment", "Decrement"]);
    let replay = QuintReplay::new(config, move |_| {
      Ok(PanicsAtTheEnd(CounterDriver { count: BigInt::from(0), step, field: "count" }))
    });
    replay.replay_files(traces).unwrap_err().to_string()
  };
  assert_eq!(failure(count, &[COUNTER_0]), "driver error: panicked: cannot close");
  assert_eq!(
    failure(count, &[COUNTER_0, COUNTER_1]),
    "trace 1 step 0 action init: driver error: panicked: cannot close"
  );
  let text = "trace 0 step 1 action Decrement: driver error: out of stock";
  assert_eq!(failure(|_, _, _| Err("out of stock".into()), &[COUNTER_0]), text);
}
