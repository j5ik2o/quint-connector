//! Timeouts, blocked pipes, and the end of the driver process.
//!
//! A driver that hangs sleeps for minutes, so the reported timeout can only
//! come from the core. Each test gives the short limit only to the requests
//! that must reach it.

use crate::support::{counter_trace, example, quoted, replay_file, Output, Scratch};
use serde_json::{json, Value as Json};

const SHORT: &str = "300";
/// Also covers the start of the driver, so it must not be too short.
const SHORT_WITH_START: &str = "5000";

fn faulty(request: &str, fault: &str) -> String {
  format!("{} {request} {fault}", quoted(&example("faulty_driver")))
}

fn replay(scratch: &Scratch, trace: &Json, driver: &str, options: &[&str]) -> Output {
  let trace = scratch.write("t.itf.json", &trace.to_string());
  replay_file(scratch, &[&trace], driver, options).finish()
}

fn assert_times_out(output: &Output, limit: &str, mut expected: Json) {
  let mut report = output.report();
  let reason = report["failure"].as_object_mut().unwrap().remove("reason").unwrap();
  assert!(reason.as_str().unwrap().contains(&format!("timeout after {limit} ms")), "{reason}");
  expected["kind"] = json!("DriverError");
  assert_eq!((output.code, report), (Some(1), json!({"outcome": "fail", "failure": expected})));
}

#[test]
fn a_step_that_hangs_times_out_and_kills_the_driver_and_its_child() {
  let scratch = Scratch::new();
  let driver = faulty("step:0:1", "child-then-hang");
  let output = replay(&scratch, &counter_trace(1), &driver, &["--step-timeout-ms", SHORT]);
  assert_times_out(&output, SHORT, json!({"trace_index": 0, "step_index": 1, "action": "Increment"}));
  assert_eq!(scratch.requests(), ["hello", "init:0", "step:0:1"]);
  scratch.assert_no_process_left(&["alive-child", "alive-driver"]);
}

fn assert_start_times_out(request: &str, position: Json) {
  let scratch = Scratch::new();
  let options = ["--init-timeout-ms", SHORT_WITH_START];
  let output = replay(&scratch, &counter_trace(1), &faulty(request, "hang"), &options);
  assert_times_out(&output, SHORT_WITH_START, position);
  scratch.assert_no_process_left(&["alive-driver"]);
}

#[test]
fn hello_times_out() {
  assert_start_times_out("hello", json!({}));
}

#[test]
fn init_times_out() {
  assert_start_times_out("init:0", json!({"trace_index": 0, "step_index": 0, "action": "init"}));
}

#[test]
fn a_driver_that_does_not_end_after_shutdown_times_out() {
  // `child` answers and exits, but its child keeps stdout open.
  for (fault, processes) in [
    ("hang", vec!["alive-driver"]),
    ("hang-after-reply", vec!["alive-driver"]),
    ("child", vec!["alive-child", "alive-driver"]),
  ] {
    let scratch = Scratch::new();
    // Without steps, only shutdown uses the short limit.
    let output = replay(&scratch, &counter_trace(0), &faulty("shutdown", fault), &["--step-timeout-ms", SHORT]);
    assert_times_out(&output, SHORT, json!({}));
    scratch.assert_no_process_left(&processes);
  }
}

#[test]
fn a_blocked_write_times_out() {
  let scratch = Scratch::new();
  let mut trace = counter_trace(1);
  // Larger than any pipe buffer, and the driver has stopped reading.
  trace["states"][1]["mbt::nondetPicks"]["text"] = json!({"tag": "Some", "value": "x".repeat(4 << 20)});
  let output = replay(&scratch, &trace, &faulty("init:0", "hang-after-reply"), &["--step-timeout-ms", SHORT]);
  assert_times_out(&output, SHORT, json!({"trace_index": 0, "step_index": 1, "action": "Increment"}));
  scratch.assert_no_process_left(&["alive-driver"]);
}

#[test]
fn a_crash_does_not_leave_the_child_of_the_driver() {
  let scratch = Scratch::new();
  // The child keeps stdout open, so the core sees no end of stdout.
  let driver = faulty("step:0:1", "child-then-exit");
  let output = replay(&scratch, &counter_trace(1), &driver, &["--step-timeout-ms", SHORT]);
  assert_times_out(&output, SHORT, json!({"trace_index": 0, "step_index": 1, "action": "Increment"}));
  scratch.assert_no_process_left(&["alive-child", "alive-driver"]);
}

#[test]
fn a_long_log_on_stderr_passes_through() {
  let scratch = Scratch::new();
  let output = replay(&scratch, &counter_trace(1), &faulty("step:0:1", "stderr"), &[]);
  assert_eq!(output.code, Some(0));
  assert_eq!(output.stderr.lines().filter(|line| *line == "a line of a very long log").count(), 100_000);
  assert_eq!(output.report()["outcome"], "pass");
}

#[test]
fn large_messages_and_carriage_returns_pass() {
  let scratch = Scratch::new();
  let mut trace = counter_trace(1);
  trace["states"][1]["mbt::nondetPicks"]["text"] = json!({"tag": "Some", "value": "x".repeat(4 << 20)});
  let output = replay(&scratch, &trace, &faulty("step:0:1", "crlf"), &[]);
  assert_eq!((output.code, &output.report()["outcome"]), (Some(0), &json!("pass")), "{}", output.stderr);
}

#[test]
fn each_trace_gets_a_new_process_on_request() {
  let trace = counter_trace(1).to_string();
  for (options, expected) in [
    (vec![], vec!["hello", "init:0", "step:0:1", "init:1", "step:1:1", "shutdown"]),
    (
      vec!["--restart-per-trace"],
      vec!["hello", "init:0", "step:0:1", "shutdown", "hello", "init:1", "step:1:1", "shutdown"],
    ),
  ] {
    let scratch = Scratch::new();
    let trace = scratch.write("t.itf.json", &trace);
    let output = replay_file(&scratch, &[&trace, &trace], &quoted(&example("faulty_driver")), &options).finish();
    assert_eq!((output.code, scratch.requests()), (Some(0), expected.iter().map(|s| s.to_string()).collect()));
    scratch.assert_no_process_left(&["alive-driver"]);
  }
}

#[cfg(unix)]
#[test]
fn a_signal_to_the_core_kills_the_driver() {
  use crate::support::wait_until;
  use std::os::unix::process::ExitStatusExt;
  use std::process::Command;

  for (name, signal) in [("INT", 2), ("TERM", 15)] {
    let scratch = Scratch::new();
    let trace = scratch.write("t.itf.json", &counter_trace(1).to_string());
    let mut run =
      replay_file(&scratch, &[&trace], &faulty("step:0:1", "child-then-hang"), &["--step-timeout-ms", "600000"]);
    wait_until("the child of the driver runs", || scratch.is_alive("alive-child"));
    let pid = run.child.id().to_string();
    assert!(Command::new("kill").args(["-s", name, &pid]).status().unwrap().success());
    assert_eq!(run.child.wait().unwrap().signal(), Some(signal));
    scratch.assert_no_process_left(&["alive-child", "alive-driver"]);
  }
}

#[cfg(windows)]
#[test]
fn batch_files_get_their_arguments_unchanged() {
  let scratch = Scratch::new();
  let batch = scratch.write("my driver.bat", &format!("@{} %*\r\n", quoted(&example("faulty_driver"))));
  let text = "50% of %OS% & <more> | ^caret (x) !y!";
  let reply = json!({"ok": false, "error": text});
  let driver = format!("{} init:0 reply '{reply}'", quoted(&batch));
  let output = replay(&scratch, &counter_trace(1), &driver, &[]);
  assert_eq!(output.report()["failure"]["reason"], text, "{}", output.stderr);

  // `cmd.exe` cannot get a line break, so the driver must not start.
  let scratch = Scratch::new();
  let output = replay(&scratch, &counter_trace(1), &format!("{} 'a\nb'", quoted(&batch)), &[]);
  let report = output.report();
  assert_eq!(report["failure"]["kind"], "DriverError");
  assert!(report["failure"]["reason"].as_str().unwrap().contains("cannot start the driver"), "{report}");
  scratch.assert_no_process_left(&[]);
}
