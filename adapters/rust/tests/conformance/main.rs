//! Both suites of `spec/conformance/README.md`, through the library. All
//! expectations come from the `expected.json` files.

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

mod counter_driver;
mod values_driver;

use counter_driver::CounterDriver;
use quint_connector::{
  Divergence, Driver, DriverConfig, DriverError, Picks, QuintReplay, ReplayFailure, ReplayOutcome, Simulation,
};
use quint_connector_core::domain::itf::decode_value;
use serde_json::Value as Json;
use std::path::{Path, PathBuf};
use values_driver::ValuesDriver;

type Init<D> = fn(&Picks) -> Result<D, DriverError>;

struct Suite {
  directory: PathBuf,
  expected: Json,
}

impl Suite {
  fn load(directory: &str) -> Self {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/conformance").join(directory);
    let expected = std::fs::read_to_string(directory.join("expected.json")).unwrap();
    Suite { directory, expected: serde_json::from_str(&expected).unwrap() }
  }

  fn replay<D: Driver + 'static>(&self, init: Init<D>) -> QuintReplay<D> {
    let names = |key: &str| array(&self.expected[key]).iter().map(text).collect::<Vec<_>>();
    QuintReplay::new(DriverConfig::new(names("compare_fields"), names("known_actions")), init)
  }

  fn check<D: Driver + 'static>(&self, size: usize, correct: Init<D>, broken: Init<D>) {
    let records = array(&self.expected["traces"]);
    assert_eq!(records.len(), size);
    let files: Vec<PathBuf> = records.iter().map(|record| self.directory.join(text(&record["file"]))).collect();

    let recorded: Vec<ReplayOutcome> = records
      .iter()
      .enumerate()
      .map(|(trace_index, record)| {
        assert_eq!(record["correct"]["outcome"], "pass");
        ReplayOutcome { trace_index, steps_checked: index(&record["correct"]["steps_checked"]) }
      })
      .collect();
    assert_eq!(self.replay(correct).replay_files(&files).unwrap().traces(), recorded);
    assert_eq!(self.replay(correct).replay_files([&self.directory]).unwrap().traces(), recorded);

    // Every record needs a run of its own, because a run ends at the first
    // failure. The trace then always has the index 0.
    for (trace_index, (record, file)) in records.iter().zip(&files).enumerate() {
      let fail = &record["broken"];
      assert_eq!((&fail["outcome"], &fail["kind"]), (&Json::from("fail"), &Json::from("Divergence")));
      assert_eq!(index(&fail["trace_index"]), trace_index);
      let recorded = ReplayFailure::Divergence(Box::new(Divergence {
        trace_index: 0,
        step_index: index(&fail["step_index"]),
        action: text(&fail["action"]),
        field: text(&fail["field"]),
        expected: decode_value(&fail["expected"]).unwrap(),
        actual: decode_value(&fail["actual"]).unwrap(),
      }));
      let error = self.replay(broken).replay_files([file]).unwrap_err();
      assert_eq!(error.failure(), Some(&recorded), "{}", file.display());
    }
  }
}

fn text(json: &Json) -> String {
  json.as_str().unwrap().to_string()
}

fn index(json: &Json) -> usize {
  json.as_u64().unwrap() as usize
}

fn array(json: &Json) -> &[Json] {
  json.as_array().unwrap()
}

#[test]
fn the_counter_suite_replays_as_recorded() {
  Suite::load("").check(10, |_| Ok(CounterDriver::default()), |_| Ok(CounterDriver::broken()));
}

#[test]
fn the_values_suite_replays_as_recorded() {
  Suite::load("values").check(3, ValuesDriver::new, |_| Ok(ValuesDriver::broken()));
}

#[test]
#[ignore = "needs the pinned Quint"]
fn new_traces_of_the_counter_pass_and_the_broken_counter_fails_with_the_seed() {
  let suite = Suite::load("");
  let mut simulation = Simulation::new(suite.directory.join("counter.qnt"), "counter").traces(4);
  if cfg!(windows) {
    simulation = simulation.quint("quint.cmd");
  }
  let pass = suite.replay(|_| Ok(CounterDriver::default())).seed("0x51ab").run(&simulation).unwrap();
  assert_eq!((pass.traces().len(), pass.seed()), (4, Some("0x51ab")));

  let error = suite.replay(|_| Ok(CounterDriver::broken())).seed("0x51ab").run(&simulation).unwrap_err();
  assert!(matches!(error.failure(), Some(ReplayFailure::Divergence(_))), "{error}");
  assert!(error.to_string().ends_with(" (seed 0x51ab)"), "{error}");

  // Without a seed, the report names the one that was chosen.
  let error = suite.replay(|_| Ok(CounterDriver::broken())).run(&simulation).unwrap_err();
  let seed = error.seed().unwrap();
  assert!(error.to_string().ends_with(&format!(" (seed {seed})")), "{error}");
}
