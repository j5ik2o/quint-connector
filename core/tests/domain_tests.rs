//! Functional Core tests: ITF decoding, seed handling, and
//! fail-closed replay. These tests use no I/O beyond reading the
//! committed conformance trace (via `include_str!`).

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

use counter_example::CounterDriver;
use num_bigint::BigInt;
use quint_connector_core::domain::itf::{decode_value, encode_value, parse_trace, ItfError, ItfTrace, TraceError};
use quint_connector_core::domain::replay::{replay_trace, Config, Driver, ReplayError, State, Step};
use quint_connector_core::domain::seed::resolve_seed;
use quint_connector_core::domain::value::QuintValue;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

fn counter_config() -> Config {
  CounterDriver::config()
}

#[test]
fn bigint_decodes_with_arbitrary_precision() {
  let value = decode_value(&json!({"#bigint": "123456789012345678901234567890"})).unwrap();
  assert_eq!(value, QuintValue::Int(BigInt::from_str("123456789012345678901234567890").unwrap()));
  // A 64-bit integer could not hold this value; decoding must not
  // truncate it.
  assert_ne!(value, QuintValue::Int(BigInt::from(0)));
}

#[test]
fn json_numbers_are_rejected_as_integers() {
  assert!(decode_value(&json!(3)).is_err());
  assert!(decode_value(&json!(-2)).is_err());
}

#[test]
fn set_map_tup_and_sum_types_decode() {
  assert_eq!(
    decode_value(&json!({"#tup": [{"#bigint": "1"}, true]})).unwrap(),
    QuintValue::Tup(vec![QuintValue::Int(BigInt::from(1)), QuintValue::Bool(true),])
  );
  assert_eq!(
    decode_value(&json!({"#set": [{"#bigint": "2"}, {"#bigint": "1"}]})).unwrap(),
    QuintValue::Set([QuintValue::Int(BigInt::from(1)), QuintValue::Int(BigInt::from(2))].into_iter().collect())
  );
  assert_eq!(
    decode_value(&json!({"#map": [[{"#bigint": "1"}, "one"]]})).unwrap(),
    QuintValue::Map([(QuintValue::Int(BigInt::from(1)), QuintValue::Str("one".to_string()))].into_iter().collect())
  );
  assert_eq!(
    decode_value(&json!({"tag": "Some", "value": {"#bigint": "3"}})).unwrap(),
    QuintValue::some(QuintValue::Int(BigInt::from(3)))
  );
  assert_eq!(decode_value(&json!({"tag": "None", "value": {"#tup": []}})).unwrap(), QuintValue::none());
  assert_eq!(
    decode_value(&json!({"count": {"#bigint": "3"}})).unwrap(),
    QuintValue::Record([("count".to_string(), QuintValue::Int(BigInt::from(3)))].into_iter().collect())
  );
}

#[test]
fn duplicate_set_elements_and_map_keys_are_rejected() {
  assert!(decode_value(&json!({"#set": [{"#bigint": "1"}, {"#bigint": "1"}]})).is_err());
  assert!(decode_value(&json!({"#map": [[{"#bigint": "1"}, "a"], [{"#bigint": "1"}, "b"]]})).is_err());
}

#[test]
fn null_and_bare_arrays_are_rejected() {
  assert!(decode_value(&json!(null)).is_err());
  assert!(decode_value(&json!([1, 2])).is_err());
}

#[test]
fn trace_with_zero_states_fails_the_replay_as_empty() {
  let trace = parse_trace(r##"{"#meta": {"format": "ITF", "status": "ok"}, "states": []}"##).unwrap();
  let result = replay_trace(&trace, &mut CounterDriver::new(), &counter_config(), 2);
  assert_eq!(result, Err(ReplayError::EmptyTrace { trace_index: 2 }));
}

#[test]
fn state_without_nondet_picks_is_unreadable_and_named() {
  let text = r##"{"states": [
    {"count": {"#bigint": "0"}, "mbt::actionTaken": "init", "mbt::nondetPicks": {}},
    {"count": {"#bigint": "1"}, "mbt::actionTaken": "Increment"}
  ]}"##;
  let error = parse_trace(text).unwrap_err();
  let reason = "the state has no mbt::nondetPicks".to_string();
  let action = Some("Increment".to_string());
  assert_eq!(error, TraceError::State { step_index: 1, action: action.clone(), reason: ItfError(reason.clone()) });
  assert_eq!(
    ReplayError::from_trace_error(2, error),
    Ok(ReplayError::UnreadableStep { trace_index: 2, step_index: 1, action, reason })
  );
}

#[test]
fn repeated_keys_are_rejected_at_any_depth() {
  for text in [
    r#"{"states": [], "states": []}"#,
    r#"{"states": [], "x": [{"a": {"b": 1, "c": 2, "b": 1}}]}"#,
    r#"{"states": [], "a": 1, "\u0061": 1}"#,
  ] {
    let error = parse_trace(text).unwrap_err();
    assert!(matches!(&error, TraceError::Document(e) if e.0.contains("repeated key")), "{text}: {error}");
  }
}

#[test]
fn encoding_is_the_inverse_of_decoding() {
  for json in [
    json!({"#bigint": "-123456789012345678901234567890"}),
    json!(true),
    json!("a \"text\""),
    json!({"#tup": []}),
    json!({"#set": [{"#bigint": "1"}, {"#bigint": "2"}]}),
    json!({"#map": [[{"#tup": [{"#bigint": "1"}]}, {"a": false, "b": "x"}]]}),
    json!({"tag": "Some", "value": {"tag": "None", "value": {"#tup": []}}}),
  ] {
    assert_eq!(encode_value(&decode_value(&json).unwrap()), json);
  }
}

#[test]
fn trace_without_mbt_metadata_is_unreadable() {
  // A quint test trace carries no mbt::actionTaken and cannot be
  // replayed in run mode.
  let text = r##"{"#meta": {"format": "ITF", "status": "ok"}, "states": [{"count": {"#bigint": "0"}}]}"##;
  assert!(parse_trace(text).is_err());
}

#[test]
fn trace_with_non_ok_status_is_unreadable() {
  let text = r##"{"#meta": {"format": "ITF", "status": "error"}, "states": [{"count": {"#bigint": "0"}, "mbt::actionTaken": "init", "mbt::nondetPicks": {}}]}"##;
  assert!(parse_trace(text).is_err());
}

#[test]
fn seed_resolution_prefers_explicit_then_env_then_generated() {
  assert_eq!(resolve_seed(Some("0x1"), Some("0x2"), "0x3").unwrap(), "0x1");
  assert_eq!(resolve_seed(None, Some("0x2"), "0x3").unwrap(), "0x2");
  assert_eq!(resolve_seed(None, None, "0x3").unwrap(), "0x3");
  assert!(resolve_seed(Some("42"), None, "0x3").is_err());
  assert!(resolve_seed(Some("0x"), None, "0x3").is_err());
  assert!(resolve_seed(Some("0xzz"), None, "0x3").is_err());
}

#[test]
fn empty_comparison_scope_is_rejected() {
  let config = Config { compare_fields: vec![], known_actions: ["init".to_string()].into_iter().collect() };
  let trace = parse_trace(include_str!("../../spec/conformance/counter_0.itf.json")).unwrap();
  let mut driver = CounterDriver::new();
  assert!(matches!(replay_trace(&trace, &mut driver, &config, 0), Err(ReplayError::InvalidConfig(_))));
}

#[test]
fn correct_counter_passes_the_conformance_trace() {
  let trace = parse_trace(include_str!("../../spec/conformance/counter_0.itf.json")).unwrap();
  assert_eq!(trace.states.len(), 11);
  let mut driver = CounterDriver::new();
  let outcome = replay_trace(&trace, &mut driver, &counter_config(), 0).unwrap();
  assert_eq!(outcome.steps_checked, 10);
  assert_eq!(driver.counter.count, BigInt::from(5));
}

#[test]
fn faulty_counter_fails_with_the_first_divergence_named() {
  let trace = parse_trace(include_str!("../../spec/conformance/counter_0.itf.json")).unwrap();
  let mut driver = CounterDriver::faulty();
  let err = replay_trace(&trace, &mut driver, &counter_config(), 0).unwrap_err();
  // Trace 0: steps 1 and 2 are Decrements (the faulty driver only
  // breaks Increment), step 3 is Increment by 3: expected 0,
  // faulty actual -3 + 4 = 1.
  match err {
    | ReplayError::Divergence(d) => {
      assert_eq!(d.trace_index, 0);
      assert_eq!(d.step_index, 3);
      assert_eq!(d.action, "Increment");
      assert_eq!(d.field, "count");
      assert_eq!(d.expected, QuintValue::Int(BigInt::from(0)));
      assert_eq!(d.actual, QuintValue::Int(BigInt::from(1)));
    },
    | other => panic!("expected a Divergence, got {other:?}"),
  }
}

#[test]
fn unknown_action_fails_closed() {
  let text = r##"{
        "#meta": {"format": "ITF", "status": "ok"},
        "states": [
            {"count": {"#bigint": "0"}, "mbt::actionTaken": "init", "mbt::nondetPicks": {}},
            {"count": {"#bigint": "1"}, "mbt::actionTaken": "Teleport", "mbt::nondetPicks": {}}
        ]
    }"##;
  let trace = parse_trace(text).unwrap();
  let mut driver = CounterDriver::new();
  let err = replay_trace(&trace, &mut driver, &counter_config(), 0).unwrap_err();
  assert!(matches!(err, ReplayError::UnknownAction { step_index: 1, .. }));
}

#[test]
fn empty_trace_fails_closed() {
  let trace = ItfTrace { source: None, states: vec![] };
  let mut driver = CounterDriver::new();
  assert!(matches!(
    replay_trace(&trace, &mut driver, &counter_config(), 0),
    Err(ReplayError::EmptyTrace { trace_index: 0 })
  ));
}

#[test]
fn known_actions_must_include_init_and_both_counter_actions() {
  let config = counter_config();
  assert_eq!(
    config.known_actions,
    ["init", "Increment", "Decrement"].iter().map(|s| s.to_string()).collect::<BTreeSet<_>>()
  );
  assert_eq!(config.compare_fields, vec!["count".to_string()]);
}

/// A state record compared as is, so that a test controls which
/// fields each side has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct RecordState(BTreeMap<String, QuintValue>);

impl State<StartDriver> for RecordState {
  fn from_driver(driver: &StartDriver) -> Result<Self, String> {
    Ok(driver.state.clone())
  }

  fn from_spec(value: &QuintValue) -> Result<Self, String> {
    match value {
      | QuintValue::Record(fields) => Ok(RecordState(fields.clone())),
      | other => Err(format!("not a record: {other}")),
    }
  }

  fn field(&self, name: &str) -> Option<QuintValue> {
    self.0.get(name).cloned()
  }
}

/// A counter whose start value is chosen by `nondet start` in `init`.
#[derive(Default)]
struct StartDriver {
  state: RecordState,
}

impl StartDriver {
  fn picked(picks: &BTreeMap<String, QuintValue>, name: &str) -> Result<BigInt, String> {
    let pick = picks.get(name).ok_or_else(|| format!("no {name:?} nondet pick"))?;
    let value = pick.as_option()?.ok_or_else(|| format!("{name:?} is None"))?;
    value.as_int().cloned()
  }

  fn set_count(&mut self, count: BigInt) {
    self.state.0.insert("count".to_string(), QuintValue::Int(count));
  }
}

impl Driver for StartDriver {
  type State = RecordState;

  fn init(&mut self, picks: &BTreeMap<String, QuintValue>) -> Result<(), String> {
    self.set_count(Self::picked(picks, "start")?);
    Ok(())
  }

  fn step(&mut self, step: &Step) -> Result<(), String> {
    let count = self.state.0["count"].as_int()?.clone();
    self.set_count(count + Self::picked(&step.picks, "amount")?);
    Ok(())
  }
}

fn start_config(compare_fields: &[&str]) -> Config {
  Config {
    compare_fields: compare_fields.iter().map(|s| s.to_string()).collect(),
    known_actions: ["init", "Add"].iter().map(|s| s.to_string()).collect(),
  }
}

/// The trace shape Quint 0.35.0 emits for
/// `action init = { nondet start = Set(3, 4, 5).oneOf()  count' = start }` and
/// `action Add = { nondet amount = Set(1, 2).oneOf()  count' = count + amount }`:
/// every state lists every binding, and the unused ones are `None`.
fn start_trace(start: i64) -> ItfTrace {
  let none = json!({"tag": "None", "value": {"#tup": []}});
  let some = |n: i64| json!({"tag": "Some", "value": {"#bigint": n.to_string()}});
  let document = json!({
    "#meta": {"format": "ITF", "status": "ok"},
    "states": [
      {
        "count": {"#bigint": start.to_string()},
        "mbt::actionTaken": "init",
        "mbt::nondetPicks": {"amount": none, "start": some(start)}
      },
      {
        "count": {"#bigint": (start + 1).to_string()},
        "mbt::actionTaken": "Add",
        "mbt::nondetPicks": {"amount": some(1), "start": none}
      }
    ]
  });
  parse_trace(&document.to_string()).unwrap()
}

#[test]
fn init_receives_the_nondet_picks_of_state_0() {
  // Two start values, so a driver with a fixed start cannot pass.
  for start in [3, 5] {
    let mut driver = StartDriver::default();
    let outcome = replay_trace(&start_trace(start), &mut driver, &start_config(&["count"]), 0)
      .unwrap_or_else(|e| panic!("start {start} should pass, got: {e}"));
    assert_eq!(outcome.steps_checked, 1);
  }
}

#[test]
fn misspelled_scope_field_fails_closed() {
  let trace = parse_trace(include_str!("../../spec/conformance/counter_0.itf.json")).unwrap();
  let config = Config { compare_fields: vec!["cuont".to_string()], ..counter_config() };
  let err = replay_trace(&trace, &mut CounterDriver::new(), &config, 2).unwrap_err();
  assert_eq!(err.to_string(), "trace 2 step 0 action init: field cuont is missing from both states");
}

#[test]
fn scope_field_missing_from_one_side_fails_closed() {
  let mut trace = start_trace(3);
  trace.states[0].state.insert("extra".to_string(), QuintValue::Bool(true));
  let err = replay_trace(&trace, &mut StartDriver::default(), &start_config(&["count", "extra"]), 2).unwrap_err();
  assert_eq!(err.to_string(), "trace 2 step 0 action init: field extra is missing from the implementation state");

  let mut trace = start_trace(3);
  trace.states[1].state.clear();
  let err = replay_trace(&trace, &mut StartDriver::default(), &start_config(&["count"]), 2).unwrap_err();
  assert_eq!(err.to_string(), "trace 2 step 1 action Add: field count is missing from the specification state");
}

#[test]
fn scope_field_that_the_projection_needs_is_reported_as_missing() {
  let mut trace = parse_trace(include_str!("../../spec/conformance/counter_0.itf.json")).unwrap();
  trace.states[1].state.clear();
  let err = replay_trace(&trace, &mut CounterDriver::new(), &counter_config(), 2).unwrap_err();
  assert_eq!(err.to_string(), "trace 2 step 1 action Decrement: field count is missing from the specification state");

  // Present but of the wrong type: unreadable, not missing.
  trace.states[1].state.insert("count".to_string(), QuintValue::Bool(true));
  let err = replay_trace(&trace, &mut CounterDriver::new(), &counter_config(), 2).unwrap_err();
  assert!(matches!(err, ReplayError::UnreadableStep { step_index: 1, .. }), "got: {err}");
}
