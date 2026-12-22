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
use quint_connector_core::domain::itf::{
  decode_fields, decode_value, encode_fields, encode_value, parse_trace, ItfError, ItfTrace, TraceError,
};
use quint_connector_core::domain::json::parse_json;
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

/// Another crate can turn on the feature `arbitrary_precision` of `serde_json`,
/// which shows a number to a parser as an object. CI also runs this test with
/// that feature.
#[test]
fn a_json_number_in_a_trace_is_unreadable_in_every_spelling() {
  for number in ["1", "-1", "1.5", "1e3", "12345678901234567890123"] {
    let error = parse_trace(&trace_text(&format!(r#""x": {number}"#), "{}")).unwrap_err();
    assert!(error.to_string().contains("x: JSON numbers are not Quint values"), "{number}: {error}");
    // In the metadata, a number is not a value, and it is accepted.
    let text = format!(r##"{{"#meta": {{"timestamp": {number}}}, "states": []}}"##);
    assert!(parse_trace(&text).is_ok(), "{number}");
  }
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

fn int(n: i64) -> QuintValue {
  QuintValue::Int(BigInt::from(n))
}

#[test]
fn lists_keep_their_order_and_length() {
  let list = decode_value(&json!([[], [{"#bigint": "2"}, {"#bigint": "1"}, {"#bigint": "1"}]])).unwrap();
  assert_eq!(list, QuintValue::List(vec![QuintValue::List(vec![]), QuintValue::List(vec![int(2), int(1), int(1)])]));
  assert_eq!(list.to_string(), "[[], [2, 1, 1]]");
  assert_ne!(decode_value(&json!(["a", "b"])), decode_value(&json!(["b", "a"])));
  assert_ne!(decode_value(&json!(["a"])), decode_value(&json!(["a", "a"])));
}

#[test]
fn a_list_and_a_tuple_with_equal_elements_differ() {
  let (list, tuple) = (json!([true]), json!({"#tup": [true]}));
  assert_ne!(decode_value(&list), decode_value(&tuple));
  assert_ne!(decode_value(&json!([])), decode_value(&json!({"#tup": []})));
  let QuintValue::Set(both) = decode_value(&json!({"#set": [list, tuple]})).unwrap() else { panic!("not a set") };
  assert_eq!(both.len(), 2);
}

#[test]
fn json_that_is_not_a_value_is_rejected() {
  for json in [
    json!(null),
    json!([null]),
    json!([1, 2]),
    json!({"#set": [[], []]}),
    json!({"#map": [[]]}),
    json!({"#map": [["k", "v", "w"]]}),
    json!({"#map": [{"#tup": ["k", "v"]}]}),
    json!({"#tup": "a"}),
    json!({"#bigint": "1", "x": true}),
    json!({"#tup": [], "#set": []}),
    json!({"a": true, "#x": true}),
    json!({"#meta": {}}),
    json!({"#unserializable": "x"}),
    json!({"tag": "A", "#x": true}),
    json!({"tag": "A", "value": null}),
  ] {
    assert!(decode_value(&json).is_err(), "{json}");
  }
}

fn record(fields: &[(&str, QuintValue)]) -> QuintValue {
  QuintValue::Record(named(fields))
}

fn named(fields: &[(&str, QuintValue)]) -> BTreeMap<String, QuintValue> {
  fields.iter().map(|(name, value)| (name.to_string(), value.clone())).collect()
}

/// Quint 0.35.0 wrote the trace (see `itf/tag_fields.qnt`).
#[test]
fn a_record_written_by_quint_can_have_a_field_named_tag() {
  let trace = parse_trace(include_str!("itf/tag_fields.itf.json")).unwrap();
  let text = |s: &str| QuintValue::Str(s.to_string());
  let int = |n: i64| QuintValue::Int(BigInt::from(n));
  let circle = QuintValue::Variant { tag: "Circle".to_string(), value: Box::new(int(1)) };
  let state = &trace.states[0].state;
  let expected = named(&[
    ("tagOnly", record(&[("tag", text("Circle"))])),
    ("tagAndOther", record(&[("tag", text("Circle")), ("other", int(1))])),
    ("tagValueAndOther", record(&[("tag", text("Circle")), ("value", int(1)), ("other", int(1))])),
    ("tagIsNoString", record(&[("tag", int(1)), ("value", int(1))])),
    ("shape", circle.clone()),
    // The limit of `spec/itf.md` §3.7: this is a record in the specification.
    ("ambiguous", circle),
    ("tag", text("Circle")),
    ("value", int(1)),
  ]);
  assert_eq!(state, &expected);
  let picked = record(&[("tag", text("a")), ("other", int(2))]);
  assert_eq!(trace.states[1].picks["picked"], QuintValue::some(picked.clone()));
  assert_eq!(trace.states[1].state["tagAndOther"], picked);
}

#[test]
fn a_damaged_variant_is_a_record_and_differs_from_the_variant() {
  let whole = decode_value(&json!({"tag": "A", "value": true})).unwrap();
  for damaged in [
    json!({"tag": "A"}),
    json!({"value": true}),
    json!({"tag": "A", "value": true, "other": true}),
    json!({"tag": true, "value": true}),
  ] {
    let decoded = decode_value(&damaged).unwrap();
    assert!(matches!(decoded, QuintValue::Record(_)), "{damaged}: {decoded}");
    assert_ne!(decoded, whole);
  }
}

#[test]
fn a_record_that_looks_like_a_variant_cannot_be_encoded() {
  let ambiguous = named(&[("tag", QuintValue::Str("A".to_string())), ("value", QuintValue::Bool(true))]);
  let value = QuintValue::Record(ambiguous.clone());
  for holder in [
    value.clone(),
    QuintValue::Tup(vec![value.clone()]),
    QuintValue::List(vec![value.clone()]),
    QuintValue::Set([value.clone()].into()),
    QuintValue::Map([(value.clone(), QuintValue::Bool(true))].into()),
    QuintValue::Map([(QuintValue::Bool(true), value.clone())].into()),
    QuintValue::some(value.clone()),
    record(&[("a", value)]),
  ] {
    let error = encode_value(&holder).unwrap_err();
    assert!(error.0.contains("the same JSON as a variant"), "{holder}: {error}");
    assert!(encode_fields(&named(&[("x", holder)])).is_err());
  }
  // Two variables can have these names, because a state is never a variant.
  let state = json!({"tag": "A", "value": true});
  assert_eq!(encode_fields(&ambiguous), Ok(state.clone()));
  assert_eq!(decode_fields(state.as_object().unwrap()), Ok(ambiguous));
}

#[test]
fn an_integer_has_one_spelling() {
  for text in ["", "-", "-0", "+2", "02", "-02", "00", "0_2", " 2", "2.0", "0x2", "\u{661}"] {
    assert!(decode_value(&json!({"#bigint": text})).is_err(), "{text:?}");
  }
  for text in ["0", "7", "-7", "10", "-100"] {
    assert_eq!(decode_value(&json!({"#bigint": text})).unwrap().to_string(), text);
  }
}

/// A trace with one state.
fn trace_text(variables: &str, picks: &str) -> String {
  format!(r##"{{"states": [{{{variables}, "mbt::actionTaken": "init", "mbt::nondetPicks": {picks}}}]}}"##)
}

#[test]
fn half_of_a_surrogate_pair_is_rejected() {
  for text in [r"\ud800", r"\udc00", r"\ud800x", r"\udc00\ud800"] {
    assert!(parse_trace(&trace_text(&format!(r#""x": "{text}""#), "{}")).is_err(), "{text}");
  }
  let trace = parse_trace(&trace_text(r#""x": "\ud83d\ude00""#, "{}")).unwrap();
  assert_eq!(trace.states[0].state["x"], QuintValue::Str("\u{1f600}".to_string()));
}

#[test]
fn a_document_has_at_most_127_nested_arrays_and_objects() {
  let nested = |depth: usize| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
  assert!(parse_json(&nested(127)).is_ok());
  assert!(parse_json(&nested(128)).is_err());
  let mixed = |arrays: usize| format!(r#"{{"a": {}}}"#, nested(arrays));
  assert!(parse_json(&mixed(126)).is_ok());
  assert!(parse_json(&mixed(127)).is_err());
}

#[test]
fn a_variable_can_be_named_tag_but_not_start_with_a_hash() {
  let trace = parse_trace(&trace_text(r#""tag": true, "value": false"#, "{}")).unwrap();
  assert_eq!(trace.states[0].state["tag"], QuintValue::Bool(true));
  assert!(parse_trace(&trace_text(r##""#x": true"##, "{}")).is_err());
  assert!(parse_trace(&trace_text(r#""x": true"#, r##"{"#p": {"tag": "Some", "value": true}}"##)).is_err());
}

#[test]
fn other_mbt_keys_are_not_part_of_the_state() {
  let trace = parse_trace(&trace_text(r#""x": true, "mbt::other": 1"#, "{}")).unwrap();
  assert_eq!(trace.states[0].state.keys().collect::<Vec<_>>(), ["x"]);
}

#[test]
fn a_pick_is_some_or_none() {
  for pick in [
    "true",
    "[]",
    r##"{"#tup": []}"##,
    r#"{"tag": "None", "value": true}"#,
    r#"{"tag": "None", "value": []}"#,
    r#"{"tag": "Other", "value": true}"#,
    r#"{"tag": "None"}"#,
    r#"{"tag": "Some"}"#,
    r#"{"tag": "Some", "value": true, "other": true}"#,
  ] {
    let error = parse_trace(&trace_text(r#""x": true"#, &format!(r#"{{"p": {pick}}}"#))).unwrap_err();
    assert!(matches!(error, TraceError::State { step_index: 0, .. }), "{pick}: {error}");
  }
  let picks = r##"{"p": {"tag": "None", "value": {"#tup": []}}, "q": {"tag": "Some", "value": []}}"##;
  let trace = parse_trace(&trace_text(r#""x": true"#, picks)).unwrap();
  assert_eq!(trace.states[0].picks["p"], QuintValue::none());
  assert_eq!(trace.states[0].picks["q"], QuintValue::some(QuintValue::List(vec![])));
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
    json!([]),
    json!([[], ["a", "a"], [{"#tup": [[], {"#bigint": "1"}]}]]),
    json!({"#set": [[], [{"#bigint": "2"}, {"#bigint": "2"}]]}),
    json!({"#map": [[[], []], [["k"], ["v"]]]}),
    json!({"xs": [true, false]}),
    json!({"tag": "Bag", "value": []}),
    json!({"#set": [{"#bigint": "1"}, {"#bigint": "2"}]}),
    json!({"#map": [[{"#tup": [{"#bigint": "1"}]}, {"a": false, "b": "x"}]]}),
    json!({"tag": "Some", "value": {"tag": "None", "value": {"#tup": []}}}),
    json!({"tag": "a"}),
    json!({"tag": "a", "other": {"#bigint": "1"}}),
    json!({"tag": "a", "value": true, "other": true}),
    json!({"tag": {"#bigint": "1"}, "value": true}),
    json!({"tag": {"tag": "a", "value": true}, "value": true}),
  ] {
    assert_eq!(encode_value(&decode_value(&json).unwrap()), Ok(json));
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
fn trace_with_other_metadata_is_unreadable() {
  let with_meta = |meta: &str| parse_trace(&format!(r##"{{"#meta": {meta}, "states": []}}"##));
  assert!(with_meta(r#"{"format": "ITF", "status": "ok"}"#).is_ok());
  assert!(with_meta(r#"{"format": "ITF"}"#).is_ok());
  for meta in [r#"{"format": "other"}"#, r#"{"status": null}"#, r#"{"status": "violation"}"#, r#""ITF""#, "null"] {
    assert!(with_meta(meta).is_err(), "{meta}");
  }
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
