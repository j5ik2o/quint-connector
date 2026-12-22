//! The request loop of the example drivers, which shows how a driver follows
//! `spec/sidecar-protocol.md` §3. The core never sends the wrong requests
//! here, so the tests write them to the driver directly.

use crate::support::{example, int};
use serde_json::{json, Value as Json};
use std::io::Write;
use std::process::{Command, Stdio};

const HELLO: &str = r#"{"op": "hello", "protocol_version": 1}"#;
const SHUTDOWN: &str = r#"{"op": "shutdown"}"#;

fn init(trace_index: usize) -> String {
  json!({"op": "init", "trace_index": trace_index, "picks": {}}).to_string()
}

fn step(trace_index: usize, step_index: usize) -> String {
  let picks = json!({"amount": {"tag": "Some", "value": int(1)}});
  json!({"op": "step", "trace_index": trace_index, "step_index": step_index, "action": "Increment", "picks": picks})
    .to_string()
}

/// The replies to `input`, and whether the exit code was 0.
fn exchange(input: &str) -> (Vec<Json>, bool) {
  let mut child = Command::new(example("counter_driver")).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
  child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
  let output = child.wait_with_output().unwrap();
  let replies = String::from_utf8(output.stdout).unwrap();
  (replies.lines().map(|line| serde_json::from_str(line).unwrap()).collect(), output.status.success())
}

fn lines(requests: &[&str]) -> String {
  requests.iter().map(|request| format!("{request}\n")).collect()
}

fn count(n: usize) -> Json {
  json!({"ok": true, "state": {"count": int(n)}})
}

/// The reply to `request` after `before`. The driver must reject it, end the
/// trace, and still accept `shutdown`.
fn assert_rejected(before: &[&str], request: &str, reason: &str) {
  let after = step(0, 1);
  let (replies, success) = exchange(&lines(&[before, &[request, &after, SHUTDOWN]].concat()));
  assert_eq!(replies.len(), before.len() + 3, "{request}");
  for reply in &replies[..before.len()] {
    assert_eq!(reply["ok"], json!(true), "{request}: {reply}");
  }
  let rejected = replies[before.len()].as_object().unwrap();
  assert_eq!((rejected.len(), &rejected["ok"]), (2, &json!(false)), "{request}");
  let error = rejected["error"].as_str().unwrap();
  assert!(error.contains(reason), "{request}: {error:?} lacks {reason:?}");
  assert_eq!(replies[before.len() + 1]["error"], json!("step before a successful init"), "{request}");
  assert_eq!((&replies[before.len() + 2], success), (&json!({"ok": true}), true), "{request}");
}

#[test]
fn requests_in_order_succeed() {
  // The first `trace_index` is not always 0.
  let (replies, success) = exchange(&lines(&[HELLO, &init(3), &step(3, 1), &step(3, 2), &init(4), SHUTDOWN]));
  assert_eq!(replies[1..], [count(0), count(1), count(2), count(0), json!({"ok": true})]);
  assert!(success);
}

#[test]
fn a_request_out_of_order_is_rejected() {
  let (init_0, init_1) = (init(0), init(1));
  let (step_1, step_2) = (step(0, 1), step(0, 2));
  assert_rejected(&[], &init_0, "init before a successful hello");
  assert_rejected(&[], &step_1, "step before a successful init");
  assert_rejected(&[HELLO], HELLO, "not the first request");
  assert_rejected(&[HELLO, &init_0], HELLO, "not the first request");
  assert_rejected(&[HELLO], &step_1, "step before a successful init");
  assert_rejected(&[HELLO, &init_0], &step(0, 0), "out of order");
  assert_rejected(&[HELLO, &init_0], &step_2, "out of order");
  assert_rejected(&[HELLO, &init_0, &step_1], &step_1, "out of order");
  assert_rejected(&[HELLO, &init_0], &step(1, 1), "out of order");
  assert_rejected(&[HELLO, &init_0], &init_0, "does not follow trace 0");
  assert_rejected(&[HELLO, &init_0], &init(2), "does not follow trace 0");
  assert_rejected(&[HELLO, &init_1], &init_0, "does not follow trace 1");
}

#[test]
fn a_hello_cannot_follow_an_error() {
  for first in ["log", r#"{"op": "hello"}"#, &init(0)] {
    let (replies, success) = exchange(&lines(&[first, HELLO, &init(0), SHUTDOWN]));
    let ok: Vec<&Json> = replies.iter().map(|reply| &reply["ok"]).collect();
    assert_eq!((ok, success), (vec![&json!(false), &json!(false), &json!(false), &json!(true)], true), "{first}");
  }
}

#[test]
fn an_init_can_follow_an_error() {
  let (replies, _) = exchange(&lines(&[HELLO, &init(0), "{}", &step(0, 1), &init(1), &step(1, 1), SHUTDOWN]));
  assert_eq!((&replies[2]["ok"], &replies[3]["ok"]), (&json!(false), &json!(false)));
  assert_eq!(replies[4..6], [count(0), count(1)]);
}

#[test]
fn a_request_with_other_keys_or_types_is_rejected() {
  for (request, reason) in [
    ("log", "expected value"),
    ("[]", "must be a JSON object"),
    ("{}", r#"missing key "op""#),
    (r#"{"op": 1}"#, r#""op" is not a string"#),
    (r#"{"op": "stop"}"#, r#"unknown op "stop""#),
    (r#"{"op": "shutdown", "op": "shutdown"}"#, r#"repeated key "op""#),
    (r#"{"op": "shutdown", "x": 1}"#, r#"unknown key "x""#),
    (r#"{"op": "init", "trace_index": 1}"#, r#"missing key "picks""#),
    (r#"{"op": "init", "picks": {}}"#, r#"missing key "trace_index""#),
    (r#"{"op": "init", "trace_index": 1, "picks": {}, "step_index": 0}"#, r#"unknown key "step_index""#),
    (r#"{"op": "init", "trace_index": 1.0, "picks": {}}"#, r#""trace_index" is not an integer"#),
    (r#"{"op": "init", "trace_index": 1e0, "picks": {}}"#, r#""trace_index" is not an integer"#),
    (r#"{"op": "init", "trace_index": -1, "picks": {}}"#, r#""trace_index" is not an integer"#),
    (r#"{"op": "init", "trace_index": "1", "picks": {}}"#, r#""trace_index" is not an integer"#),
    (r#"{"op": "init", "trace_index": 1, "picks": []}"#, r#""picks" is not an object"#),
    (r#"{"op": "init", "trace_index": 1, "picks": {"p": true}}"#, "pick p: expected an Option"),
    (r#"{"op": "init", "trace_index": 1, "picks": {"p": {"tag": "None"}}}"#, "pick p: expected an Option"),
    (r#"{"op": "init", "trace_index": 1, "picks": {"p": null}}"#, "null is not a Quint value"),
    (r##"{"op": "init", "trace_index": 1, "picks": {"#p": {"tag": "Some", "value": true}}}"##, "cannot start with #"),
  ] {
    assert_rejected(&[HELLO, &init(0)], request, reason);
  }
  let changed = |key: &str, value: Option<Json>| {
    let mut request: Json = serde_json::from_str(&step(0, 1)).unwrap();
    match value {
      | Some(value) => request[key] = value,
      | None => drop(request.as_object_mut().unwrap().remove(key)),
    }
    request.to_string()
  };
  for (request, reason) in [
    (changed("trace_index", None), r#"missing key "trace_index""#),
    (changed("step_index", None), r#"missing key "step_index""#),
    (changed("action", None), r#"missing key "action""#),
    (changed("picks", None), r#"missing key "picks""#),
    (changed("state", Some(json!({}))), r#"unknown key "state""#),
    (changed("step_index", Some(json!(1.0))), r#""step_index" is not an integer"#),
    (changed("action", Some(json!(1))), r#""action" is not a string"#),
    (changed("action", Some(json!("Teleport"))), r#"unknown action "Teleport""#),
    (changed("picks", Some(json!({}))), r#"no "amount" nondet pick"#),
  ] {
    assert_rejected(&[HELLO, &init(0)], &request, reason);
  }
}

#[test]
fn hello_is_answered_for_every_version() {
  let other = r#"{"op": "hello", "protocol_version": 2, "something": "new"}"#;
  let (replies, _) = exchange(&lines(&[HELLO, SHUTDOWN]));
  let mut hello = replies[0].clone();
  // The order of the known actions has no meaning.
  hello["known_actions"].as_array_mut().unwrap().sort_by_key(ToString::to_string);
  let expected = json!({
    "ok": true,
    "protocol_version": 1,
    "compare_fields": ["count"],
    "known_actions": ["Decrement", "Increment", "init"],
  });
  assert_eq!(hello, expected);
  assert_eq!(exchange(&lines(&[other, SHUTDOWN])).0, replies);

  assert_rejected(&[other], &init(0), "init before a successful hello");
  assert_rejected(&[other], HELLO, "not the first request");
  assert_rejected(&[], r#"{"op": "hello"}"#, r#"missing key "protocol_version""#);
  assert_rejected(&[], r#"{"op": "hello", "protocol_version": 1.0}"#, "not an integer");
  assert_rejected(&[], r#"{"op": "hello", "protocol_version": "1"}"#, "not an integer");
  assert_rejected(&[], r#"{"op": "hello", "protocol_version": 1, "x": 1}"#, r#"unknown key "x""#);
}

#[test]
fn an_end_of_stdin_without_shutdown_fails() {
  assert_eq!(exchange(""), (vec![], false));
  let (replies, success) = exchange(&lines(&[HELLO]));
  assert_eq!((replies.len(), success), (1, false));
  // The last line has no `\n`, so it is not a request.
  let (replies, success) = exchange(&format!("{HELLO}\n{SHUTDOWN}"));
  assert_eq!((replies.len(), success), (1, false));
}
