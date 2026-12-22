//! Replays the conformance set and compares every result with the recorded
//! one. All expectations come from the `expected.json` files, which every
//! language adapter shares (see `spec/conformance/README.md`).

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

mod values_driver;

use counter_example::CounterDriver;
use num_bigint::BigInt;
use quint_connector_core::domain::itf::decode_value;
use quint_connector_core::{parse_trace, replay_trace, Config, Divergence, Driver, ItfTrace, QuintValue, ReplayError};
use serde_json::Value as Json;
use std::collections::BTreeSet;
use std::path::PathBuf;
use values_driver::ValuesDriver;

struct Suite {
  dir: PathBuf,
  expected: Json,
}

fn text(json: &Json) -> String {
  json.as_str().unwrap_or_else(|| panic!("expected a string, got {json}")).to_string()
}

fn index(json: &Json) -> usize {
  json.as_u64().unwrap_or_else(|| panic!("expected an index, got {json}")) as usize
}

fn array(json: &Json) -> &[Json] {
  json.as_array().unwrap_or_else(|| panic!("expected an array, got {json}"))
}

impl Suite {
  fn load(dir: &str) -> Self {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../spec/conformance").join(dir);
    let expected = std::fs::read_to_string(dir.join("expected.json")).unwrap();
    Suite { dir, expected: serde_json::from_str(&expected).unwrap() }
  }

  fn config(&self) -> Config {
    Config {
      compare_fields: array(&self.expected["compare_fields"]).iter().map(text).collect(),
      known_actions: array(&self.expected["known_actions"]).iter().map(text).collect(),
    }
  }

  /// The recorded traces with their records, in `trace_index` order.
  fn traces(&self) -> Vec<(ItfTrace, &Json)> {
    array(&self.expected["traces"])
      .iter()
      .map(|record| {
        let json = std::fs::read_to_string(self.dir.join(text(&record["file"]))).unwrap();
        (parse_trace(&json).unwrap(), record)
      })
      .collect()
  }

  fn check<D: Driver>(&self, correct: impl Fn() -> D, broken: impl Fn() -> D) {
    let config = self.config();
    for (trace_index, (trace, record)) in self.traces().iter().enumerate() {
      let file = &record["file"];

      let pass = &record["correct"];
      assert_eq!(pass["outcome"], "pass", "{file}");
      let outcome =
        replay_trace(trace, &mut correct(), &config, trace_index).unwrap_or_else(|e| panic!("{file} must pass: {e}"));
      assert_eq!(outcome.steps_checked, index(&pass["steps_checked"]), "{file}");

      let fail = &record["broken"];
      assert_eq!(fail["outcome"], "fail", "{file}");
      assert_eq!(fail["kind"], "Divergence", "{file}");
      let recorded = ReplayError::Divergence(Box::new(Divergence {
        trace_index: index(&fail["trace_index"]),
        step_index: index(&fail["step_index"]),
        action: text(&fail["action"]),
        field: text(&fail["field"]),
        expected: decode_value(&fail["expected"]).unwrap(),
        actual: decode_value(&fail["actual"]).unwrap(),
      }));
      assert_eq!(replay_trace(trace, &mut broken(), &config, trace_index), Err(recorded), "{file}");
    }
  }
}

#[test]
fn counter_replays_as_recorded() {
  Suite::load("").check(CounterDriver::new, CounterDriver::faulty);
}

#[test]
fn values_replay_as_recorded() {
  Suite::load("values").check(ValuesDriver::default, ValuesDriver::broken);
}

#[test]
fn every_committed_trace_has_a_record() {
  for dir in ["", "values"] {
    let suite = Suite::load(dir);
    let committed: BTreeSet<String> = std::fs::read_dir(&suite.dir)
      .unwrap()
      .map(|entry| entry.unwrap().file_name().into_string().unwrap())
      .filter(|name| name.ends_with(".itf.json"))
      .collect();
    let recorded = array(&suite.expected["traces"]).iter().map(|record| text(&record["file"]));
    assert_eq!(recorded.collect::<BTreeSet<_>>(), committed);
  }
}

/// Adds the kind of `value` and of every value inside it to `kinds`.
fn collect_kinds(value: &QuintValue, kinds: &mut BTreeSet<&'static str>) {
  let (kind, children): (_, Vec<&QuintValue>) = match value {
    | QuintValue::Int(n) if *n > BigInt::from(u64::MAX) => ("integer above 64 bits", vec![]),
    | QuintValue::Int(n) if *n < BigInt::from(i64::MIN) => ("integer below 64 bits", vec![]),
    | QuintValue::Int(_) => ("integer", vec![]),
    | QuintValue::Bool(_) => ("boolean", vec![]),
    | QuintValue::Str(_) => ("string", vec![]),
    | QuintValue::Tup(items) => ("tuple", items.iter().collect()),
    | QuintValue::List(items) => ("list", items.iter().collect()),
    | QuintValue::Set(items) => ("set", items.iter().collect()),
    | QuintValue::Map(entries) => ("map", entries.iter().flat_map(|(k, v)| [k, v]).collect()),
    | QuintValue::Record(fields) => ("record", fields.values().collect()),
    | QuintValue::Variant { value, .. } => ("sum type", vec![value]),
  };
  kinds.insert(kind);
  for child in children {
    collect_kinds(child, kinds);
  }
}

#[test]
fn values_traces_cover_every_value_type_in_picks_and_in_states() {
  let suite = Suite::load("values");
  let traces = suite.traces();
  let (mut in_picks, mut in_states, mut first_numbers) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
  for (trace, _) in &traces {
    for state in &trace.states {
      for pick in state.picks.values().filter_map(|pick| pick.as_option().unwrap()) {
        collect_kinds(&pick, &mut in_picks);
      }
      state.state.values().for_each(|value| collect_kinds(value, &mut in_states));
    }
    first_numbers.insert(trace.states[0].picks["firstNumber"].as_option().unwrap().expect("init must use its pick"));
  }
  let all = BTreeSet::from([
    "integer",
    "integer above 64 bits",
    "integer below 64 bits",
    "boolean",
    "string",
    "tuple",
    "list",
    "set",
    "map",
    "record",
    "sum type",
  ]);
  assert_eq!(in_picks, all);
  assert_eq!(in_states, all);
  assert!(first_numbers.len() > 1, "a driver with a fixed initial number must fail");
}
