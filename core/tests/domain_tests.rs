//! Functional Core tests: ITF decoding, seed handling, and
//! fail-closed replay. These tests use no I/O beyond reading the
//! committed conformance trace (via `include_str!`).

use counter_example::CounterDriver;
use num_bigint::BigInt;
use quint_connector_core::domain::itf::{decode_value, parse_trace};
use quint_connector_core::domain::replay::{replay_trace, Config, ReplayError};
use quint_connector_core::domain::seed::resolve_seed;
use quint_connector_core::domain::value::QuintValue;
use serde_json::json;
use std::collections::BTreeSet;
use std::str::FromStr;

fn counter_config() -> Config {
    CounterDriver::config()
}

#[test]
fn bigint_decodes_with_arbitrary_precision() {
    let value = decode_value(&json!({"#bigint": "123456789012345678901234567890"})).unwrap();
    assert_eq!(
        value,
        QuintValue::Int(BigInt::from_str("123456789012345678901234567890").unwrap())
    );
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
        QuintValue::Tup(vec![
            QuintValue::Int(BigInt::from(1)),
            QuintValue::Bool(true),
        ])
    );
    assert_eq!(
        decode_value(&json!({"#set": [{"#bigint": "2"}, {"#bigint": "1"}]})).unwrap(),
        QuintValue::Set(
            [
                QuintValue::Int(BigInt::from(1)),
                QuintValue::Int(BigInt::from(2))
            ]
            .into_iter()
            .collect()
        )
    );
    assert_eq!(
        decode_value(&json!({"#map": [[{"#bigint": "1"}, "one"]]})).unwrap(),
        QuintValue::Map(
            [(
                QuintValue::Int(BigInt::from(1)),
                QuintValue::Str("one".to_string())
            )]
            .into_iter()
            .collect()
        )
    );
    assert_eq!(
        decode_value(&json!({"tag": "Some", "value": {"#bigint": "3"}})).unwrap(),
        QuintValue::some(QuintValue::Int(BigInt::from(3)))
    );
    assert_eq!(
        decode_value(&json!({"tag": "None", "value": {"#tup": []}})).unwrap(),
        QuintValue::none()
    );
    assert_eq!(
        decode_value(&json!({"count": {"#bigint": "3"}})).unwrap(),
        QuintValue::Record(
            [("count".to_string(), QuintValue::Int(BigInt::from(3)))]
                .into_iter()
                .collect()
        )
    );
}

#[test]
fn duplicate_set_elements_and_map_keys_are_rejected() {
    assert!(decode_value(&json!({"#set": [{"#bigint": "1"}, {"#bigint": "1"}]})).is_err());
    assert!(
        decode_value(&json!({"#map": [[{"#bigint": "1"}, "a"], [{"#bigint": "1"}, "b"]]})).is_err()
    );
}

#[test]
fn null_and_bare_arrays_are_rejected() {
    assert!(decode_value(&json!(null)).is_err());
    assert!(decode_value(&json!([1, 2])).is_err());
}

#[test]
fn trace_with_zero_states_is_unreadable() {
    let text = r##"{"#meta": {"format": "ITF", "status": "ok"}, "states": []}"##;
    assert!(parse_trace(text).is_err());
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
    assert_eq!(
        resolve_seed(Some("0x1"), Some("0x2"), "0x3").unwrap(),
        "0x1"
    );
    assert_eq!(resolve_seed(None, Some("0x2"), "0x3").unwrap(), "0x2");
    assert_eq!(resolve_seed(None, None, "0x3").unwrap(), "0x3");
    assert!(resolve_seed(Some("42"), None, "0x3").is_err());
    assert!(resolve_seed(Some("0x"), None, "0x3").is_err());
    assert!(resolve_seed(Some("0xzz"), None, "0x3").is_err());
}

#[test]
fn empty_comparison_scope_is_rejected() {
    let config = Config {
        compare_fields: vec![],
        known_actions: ["init".to_string()].into_iter().collect(),
    };
    let trace = parse_trace(include_str!("../../spec/conformance/counter_0.itf.json")).unwrap();
    let mut driver = CounterDriver::new();
    assert!(matches!(
        replay_trace(&trace, &mut driver, &config, 0),
        Err(ReplayError::InvalidConfig(_))
    ));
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
        ReplayError::Divergence(d) => {
            assert_eq!(d.trace_index, 0);
            assert_eq!(d.step_index, 3);
            assert_eq!(d.action, "Increment");
            assert_eq!(d.field, "count");
            assert_eq!(d.expected, QuintValue::Int(BigInt::from(0)));
            assert_eq!(d.actual, QuintValue::Int(BigInt::from(1)));
        }
        other => panic!("expected a Divergence, got {other:?}"),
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
    assert!(matches!(
        err,
        ReplayError::UnknownAction { step_index: 1, .. }
    ));
}

#[test]
fn empty_trace_fails_closed() {
    let trace = quint_connector_core::domain::itf::ItfTrace {
        source: None,
        states: vec![],
    };
    let mut driver = CounterDriver::new();
    assert!(matches!(
        replay_trace(&trace, &mut driver, &counter_config(), 0),
        Err(ReplayError::EmptyTrace)
    ));
}

#[test]
fn known_actions_must_include_init_and_both_counter_actions() {
    let config = counter_config();
    assert_eq!(
        config.known_actions,
        ["init", "Increment", "Decrement"]
            .iter()
            .map(|s| s.to_string())
            .collect::<BTreeSet<_>>()
    );
    assert_eq!(config.compare_fields, vec!["count".to_string()]);
}
