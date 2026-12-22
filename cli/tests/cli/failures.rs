//! Every failure of `spec/sidecar-protocol.md` §5, with its kind and its
//! position.

use crate::support::{counter_trace, example, int, quoted, replay_file, Output, Scratch};
use serde_json::{json, Value as Json};
use std::path::PathBuf;

/// The state of the second trace at which most faults happen.
fn at_step(kind: &str) -> Json {
  json!({"kind": kind, "trace_index": 1, "step_index": 1, "action": "Increment"})
}

fn at_init(kind: &str) -> Json {
  json!({"kind": kind, "trace_index": 1, "step_index": 0, "action": "init"})
}

fn outside(kind: &str) -> Json {
  json!({"kind": kind})
}

fn faulty(request: &str, fault: &str, text: &str) -> String {
  format!("{} {request} {fault} '{text}'", quoted(&example("faulty_driver")))
}

/// Two traces of two steps each.
fn traces(scratch: &Scratch) -> [PathBuf; 2] {
  ["a.itf.json", "b.itf.json"].map(|name| scratch.write(name, &counter_trace(2).to_string()))
}

fn replay(scratch: &Scratch, driver: &str) -> Output {
  let [a, b] = traces(scratch);
  replay_file(scratch, &[&a, &b], driver, &["--seed", "0x51ab"]).finish()
}

/// Take `reason` out of the failure, and check that it is the text on stderr.
fn failure_and_reason(output: &Output) -> (Json, String) {
  let mut report = output.report();
  assert_eq!((output.code, &report["outcome"], &report["seed"]), (Some(1), &json!("fail"), &json!("0x51ab")));
  let failure = report["failure"].as_object_mut().unwrap();
  let reason = failure.remove("reason").map_or(String::new(), |reason| reason.as_str().unwrap().to_string());
  assert!(output.stderr.contains(&reason), "{:?} lacks {reason:?}", output.stderr);
  (report["failure"].take(), reason)
}

/// The requests of a run up to and including `last`.
fn requests_up_to(last: &str) -> Vec<&str> {
  let all = ["hello", "init:0", "step:0:1", "step:0:2", "init:1", "step:1:1", "step:1:2", "shutdown"];
  let end = all.iter().position(|request| *request == last).unwrap();
  all[..=end].to_vec()
}

fn assert_fails(request: &str, fault: &str, text: &str, expected: &Json, reason: &str, sends_shutdown: bool) {
  let scratch = Scratch::new();
  let output = replay(&scratch, &faulty(request, fault, text));
  let context = format!("{request} {fault} {text}");
  let (failure, actual_reason) = failure_and_reason(&output);
  assert_eq!(&failure, expected, "{context}: {actual_reason}");
  assert!(actual_reason.contains(reason), "{context}: {actual_reason:?} lacks {reason:?}");
  let mut requests = requests_up_to(request);
  if sends_shutdown {
    requests.push("shutdown");
  }
  assert_eq!(scratch.requests(), requests, "{context}");
  scratch.assert_no_process_left(&["alive-driver"]);
}

#[test]
fn a_well_formed_failure_is_followed_by_shutdown() {
  let not_ok = r#"{"ok": false, "error": "out of order"}"#;
  let empty_scope = r#"{"ok": true, "protocol_version": 1, "compare_fields": [], "known_actions": ["Increment"]}"#;
  let empty_actions = r#"{"ok": true, "protocol_version": 1, "compare_fields": ["count"], "known_actions": []}"#;
  assert_fails("hello", "reply", empty_scope, &outside("InvalidConfig"), "comparison scope is empty", true);
  assert_fails("hello", "reply", empty_actions, &outside("InvalidConfig"), "action table is empty", true);
  assert_fails("hello", "reply", not_ok, &outside("DriverError"), "out of order", true);
  assert_fails("init:1", "reply", not_ok, &at_init("DriverError"), "out of order", true);
  assert_fails("step:1:1", "reply", not_ok, &at_step("DriverError"), "out of order", true);

  let mut missing = at_step("MissingField");
  missing["field"] = json!("count");
  missing["missing_from"] = json!("Implementation");
  assert_fails("step:1:1", "reply", r#"{"ok": true, "state": {}}"#, &missing, "", true);

  let mut divergence = at_step("Divergence");
  divergence["field"] = json!("count");
  divergence["expected"] = int(1);
  divergence["actual"] = json!({"#bigint": "123456789012345678901234567890"});
  let wrong = r##"{"ok": true, "state": {"count": {"#bigint": "123456789012345678901234567890"}, "other": true}}"##;
  assert_fails("step:1:1", "reply", wrong, &divergence, "", true);
}

#[test]
fn another_protocol_version_fails_whatever_the_other_keys_are() {
  for version in ["2", "0", "-1", "18446744073709551616", "1180591620717411303424", "-1180591620717411303424"] {
    let nested = r#""something": {"protocol_version": 1.5}"#;
    for reply in [
      format!(r#"{{"ok": true, "protocol_version": {version}, {nested}}}"#),
      format!(r#"{{ {nested} , "ok" : true , "protocol\u005fversion" : {version} }}"#),
    ] {
      let reason = format!("speaks 1, but the driver speaks {version}");
      assert_fails("hello", "reply", &reply, &outside("InvalidConfig"), &reason, false);
    }
  }
}

#[test]
fn a_malformed_reply_fails_and_nothing_more_is_sent() {
  let too_deep = format!(r#"{{"ok": true, "state": {{"count": {}{}}}}}"#, "[".repeat(126), "]".repeat(126));
  let cases = [
    ("a log line", "not valid JSON-ish", "malformed reply"),
    ("an empty line", "", "malformed reply"),
    ("truncated JSON", r#"{"ok": true"#, "malformed reply"),
    ("not an object", "[]", "not a JSON object"),
    ("no ok", r#"{"state": {}}"#, r#"missing key "ok""#),
    ("ok is not a boolean", r#"{"ok": 1, "state": {}}"#, "not a boolean"),
    ("the reply of another operation", r#"{"ok": true}"#, r#"missing key "state""#),
    ("an unknown key", r#"{"ok": true, "state": {}, "log": "x"}"#, r#"unknown key "log""#),
    ("an error without a reason", r#"{"ok": false}"#, r#"missing key "error""#),
    ("an error with a state", r#"{"ok": false, "error": "x", "state": {}}"#, r#"unknown key "state""#),
    ("a repeated key", r#"{"ok": false, "ok": true, "state": {}}"#, r#"repeated key "ok""#),
    ("a repeated field", r##"{"ok": true, "state": {"count": true, "count": {"#bigint": "1"}}}"##, "repeated key"),
    ("a JSON number", r#"{"ok": true, "state": {"count": 1}}"#, "JSON numbers are not Quint values"),
    ("null", r#"{"ok": true, "state": {"count": null}}"#, "null is not a Quint value"),
    ("a value out of scope", r##"{"ok": true, "state": {"count": {"#bigint": "1"}, "x": 1}}"##, "x: JSON numbers"),
    ("an integer with a sign", r##"{"ok": true, "state": {"count": {"#bigint": "+1"}}}"##, "not a decimal integer"),
    ("an integer with a gap", r##"{"ok": true, "state": {"count": {"#bigint": "1_0"}}}"##, "not a decimal integer"),
    ("an integer with a zero", r##"{"ok": true, "state": {"count": {"#bigint": "01"}}}"##, "not a decimal integer"),
    ("an empty integer", r##"{"ok": true, "state": {"count": {"#bigint": ""}}}"##, "not a decimal integer"),
    ("negative zero", r##"{"ok": true, "state": {"count": {"#bigint": "-0"}}}"##, "not a decimal integer"),
    (
      "a name with a hash",
      r##"{"ok": true, "state": {"count": {"#bigint": "1"}, "#x": true}}"##,
      "cannot start with #",
    ),
    ("half of a surrogate pair", r#"{"ok": true, "state": {"count": "\ud800"}}"#, "malformed reply"),
    ("nesting", &too_deep, "malformed reply"),
    ("an unknown tag", r##"{"ok": true, "state": {"count": {"#int": "1"}}}"##, "unknown #-prefixed key"),
  ];
  for (_, reply, reason) in cases {
    assert_fails("step:1:1", "reply", reply, &at_step("DriverError"), reason, false);
  }
  assert_fails("step:1:1", "endless-line", "", &at_step("DriverError"), "longer than 67108864 bytes", false);
  assert_fails("init:1", "reply", "log", &at_init("DriverError"), "malformed reply", false);
  assert_fails("hello", "reply", "log", &outside("DriverError"), "malformed reply", false);
  let without_version = r#"{"ok": true, "compare_fields": ["count"], "known_actions": ["Increment"]}"#;
  assert_fails("hello", "reply", without_version, &outside("DriverError"), "protocol_version", false);
  for version in ["1.0", "1e0", "1e21", "1180591620717411303424.0", r#""1""#, "true"] {
    let reply = format!(
      r#"{{"ok": true, "protocol_version": {version}, "compare_fields": ["count"], "known_actions": ["Increment"]}}"#
    );
    assert_fails("hello", "reply", &reply, &outside("DriverError"), "not an integer", false);
  }
  let repeated_field =
    r#"{"ok": true, "protocol_version": 1, "compare_fields": ["count", "count"], "known_actions": ["Increment"]}"#;
  let repeated_action =
    r#"{"ok": true, "protocol_version": 1, "compare_fields": ["count"], "known_actions": ["Increment", "Increment"]}"#;
  assert_fails("hello", "reply", repeated_field, &outside("DriverError"), r#""count" twice"#, false);
  assert_fails("hello", "reply", repeated_action, &outside("DriverError"), r#""Increment" twice"#, false);
  assert_fails("shutdown", "reply", "log", &outside("DriverError"), "malformed reply", false);
}

#[test]
fn a_damaged_variant_diverges_from_the_variant() {
  let whole = json!({"tag": "Some", "value": true});
  let damaged = [json!({"tag": "Some"}), json!({"tag": "Some", "value": true, "other": true})];
  let pairs = damaged.iter().flat_map(|damaged| [(&whole, damaged), (damaged, &whole)]);
  for (expected, actual) in pairs {
    let scratch = Scratch::new();
    let mut trace = counter_trace(1);
    trace["states"][1]["count"] = expected.clone();
    let trace = scratch.write("t.itf.json", &trace.to_string());
    let reply = json!({"ok": true, "state": {"count": actual}}).to_string();
    let output = replay_file(&scratch, &[&trace], &faulty("step:0:1", "reply", &reply), &["--seed", "0x51ab"]).finish();
    let divergence = json!({
      "kind": "Divergence",
      "trace_index": 0,
      "step_index": 1,
      "action": "Increment",
      "field": "count",
      "expected": expected,
      "actual": actual,
    });
    assert_eq!(failure_and_reason(&output).0, divergence);
  }
}

#[test]
fn an_early_end_fails_with_any_exit_code() {
  for (code, status) in [("0", ": 0)"), ("3", ": 3)")] {
    assert_fails("hello", "exit", code, &outside("DriverError"), status, false);
    assert_fails("init:1", "exit", code, &at_init("DriverError"), status, false);
    assert_fails("step:1:1", "exit", code, &at_step("DriverError"), status, false);
    assert_fails("shutdown", "exit", code, &outside("DriverError"), status, false);
  }
  let whole_reply = r##"{"ok": true, "state": {"count": {"#bigint": "1"}}}"##;
  assert_fails("step:1:1", "unterminated", whole_reply, &at_step("DriverError"), "inside a reply", false);
}

#[test]
fn an_exit_between_two_requests_fails_the_next_one() {
  let scratch = Scratch::new();
  let output = replay(&scratch, &faulty("init:1", "exit-after-reply", "0"));
  assert_eq!(failure_and_reason(&output).0, at_step("DriverError"));
  scratch.assert_no_process_left(&["alive-driver"]);
}

#[test]
fn an_extra_line_fails() {
  // The extra line equals the next reply, so the run gets to shutdown.
  let scratch = Scratch::new();
  let next = r##"{"ok": true, "state": {"count": {"#bigint": "2"}}}"##;
  let output = replay(&scratch, &faulty("step:1:1", "extra", next));
  let (failure, reason) = failure_and_reason(&output);
  assert_eq!(failure, outside("DriverError"));
  assert!(reason.contains(r#"unknown key "state""#), "{reason}");

  assert_fails("shutdown", "extra", "bye", &outside("DriverError"), "wrote more after the shutdown reply", false);
}

#[test]
fn shutdown_must_succeed() {
  let not_ok = r#"{"ok": false, "error": "disk full"}"#;
  assert_fails("shutdown", "reply", not_ok, &outside("DriverError"), "disk full", false);
  assert_fails("shutdown", "exit-after-reply", "4", &outside("DriverError"), ": 4 after shutdown", false);
}

#[test]
fn a_cleanup_failure_does_not_replace_the_reported_one() {
  let scratch = Scratch::new();
  // `Teleport` fails the run, and then the driver fails to shut down.
  let mut trace = counter_trace(1);
  trace["states"][1]["mbt::actionTaken"] = json!("Teleport");
  let trace = scratch.write("t.itf.json", &trace.to_string());
  let driver = faulty("shutdown", "reply", r#"{"ok": false, "error": "disk full"}"#);
  let output = replay_file(&scratch, &[&trace], &driver, &["--seed", "0x51ab"]).finish();
  let expected = json!({"kind": "UnknownAction", "trace_index": 0, "step_index": 1, "action": "Teleport"});
  assert_eq!(failure_and_reason(&output).0, expected);
  assert!(output.stderr.contains("failed to shut down: disk full"), "{}", output.stderr);
  // The unknown action was never sent.
  assert_eq!(scratch.requests(), ["hello", "init:0", "shutdown"]);
}

#[test]
fn a_driver_that_does_not_start_fails() {
  let scratch = Scratch::new();
  let (failure, reason) = failure_and_reason(&replay(&scratch, "no-such-driver-program"));
  assert_eq!(failure, outside("DriverError"));
  assert!(reason.contains("cannot start the driver"), "{reason}");
}

#[test]
fn an_unreadable_state_fails_before_the_driver_starts() {
  type Damage = fn(&mut Json);
  let cases: [(&str, Damage, Json, &str); 6] = [
    (
      "no picks",
      |state| {
        state.as_object_mut().unwrap().remove("mbt::nondetPicks");
      },
      at_step("UnreadableStep"),
      "no mbt::nondetPicks",
    ),
    (
      "no action",
      |state| {
        state.as_object_mut().unwrap().remove("mbt::actionTaken");
      },
      json!({"kind": "UnreadableStep", "trace_index": 1, "step_index": 1}),
      "no usable mbt::actionTaken",
    ),
    ("a number", |state| state["count"] = json!(1), at_step("UnreadableStep"), "count: JSON numbers"),
    ("a bad pick", |state| state["mbt::nondetPicks"]["amount"] = json!(null), at_step("UnreadableStep"), "amount"),
    (
      "a pick without a value",
      |state| state["mbt::nondetPicks"]["amount"] = json!({"tag": "None"}),
      at_step("UnreadableStep"),
      "amount",
    ),
    (
      "a pick with an extra key",
      |state| state["mbt::nondetPicks"]["amount"]["other"] = json!(true),
      at_step("UnreadableStep"),
      "amount",
    ),
  ];
  for (name, damage, expected, expected_reason) in cases {
    let scratch = Scratch::new();
    let good = scratch.write("a.itf.json", &counter_trace(2).to_string());
    let mut trace = counter_trace(2);
    damage(&mut trace["states"][1]);
    let bad = scratch.write("b.itf.json", &trace.to_string());
    let output = replay_file(&scratch, &[&good, &bad], &faulty("", "", ""), &["--seed", "0x51ab"]).finish();
    let (failure, reason) = failure_and_reason(&output);
    assert_eq!(failure, expected, "{name}");
    assert!(reason.contains(expected_reason), "{name}: {reason}");
    scratch.assert_no_process_left(&[]);
  }
}

#[test]
fn a_trace_without_states_fails() {
  let scratch = Scratch::new();
  let good = scratch.write("a.itf.json", &counter_trace(1).to_string());
  let empty = scratch.write("b.itf.json", r##"{"#meta": {"status": "ok"}, "states": []}"##);
  let output = replay_file(&scratch, &[&good, &empty], &faulty("", "", ""), &["--seed", "0x51ab"]).finish();
  assert_eq!(failure_and_reason(&output).0, json!({"kind": "EmptyTrace", "trace_index": 1}));
  assert_eq!(scratch.requests(), ["hello", "init:0", "step:0:1", "shutdown"]);
}

#[test]
fn a_first_action_that_is_not_init_fails_before_the_driver_starts() {
  let scratch = Scratch::new();
  // The driver would fail trace 0 if it started.
  let good = scratch.write("a.itf.json", &counter_trace(1).to_string());
  let mut trace = counter_trace(1);
  trace["states"][0]["mbt::actionTaken"] = json!("Increment");
  let bad = scratch.write("b.itf.json", &trace.to_string());
  let driver = faulty("init:0", "reply", r#"{"ok": false, "error": "no database"}"#);
  let output = replay_file(&scratch, &[&good, &bad], &driver, &["--seed", "0x51ab"]).finish();
  let (failure, reason) = failure_and_reason(&output);
  let expected = json!({"kind": "UnreadableStep", "trace_index": 1, "step_index": 0, "action": "Increment"});
  assert_eq!(failure, expected);
  assert!(reason.contains(r#"must be "init""#), "{reason}");
  assert_eq!(scratch.starts(), 0);
}

#[test]
fn the_report_is_written_when_nobody_reads_stderr() {
  let scratch = Scratch::new();
  let trace = scratch.write("t.itf.json", &counter_trace(1).to_string());
  let (reader, writer) = std::io::pipe().unwrap();
  drop(reader);
  let output = std::process::Command::new(env!("CARGO_BIN_EXE_quint-connector"))
    .args(["replay-file", "--json", "--driver-cmd", "no-such-driver-program", "--trace"])
    .arg(&trace)
    .stderr(writer)
    .output()
    .unwrap();
  let report: Json = serde_json::from_slice(&output.stdout).unwrap();
  assert_eq!((output.status.code(), &report["failure"]["kind"]), (Some(1), &json!("DriverError")));
}
