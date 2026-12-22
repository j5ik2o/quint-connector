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
fn a_failed_replay_does_not_leave_a_child_after_a_clean_shutdown() {
  let scratch = Scratch::new();
  let mut trace = counter_trace(1);
  trace["states"][1]["mbt::actionTaken"] = json!("Teleport");
  let output = replay(&scratch, &trace, &faulty("init:0", "quiet-child"), &[]);
  let failure = json!({"kind": "UnknownAction", "trace_index": 0, "step_index": 1, "action": "Teleport"});
  assert_eq!(output.report(), json!({"outcome": "fail", "failure": failure}));
  assert_eq!(scratch.requests(), ["hello", "init:0", "shutdown"]);
  scratch.assert_no_process_left(&["alive-child", "alive-driver"]);
}

#[test]
fn a_process_that_the_driver_leaves_behind_does_not_hold_the_output_of_the_core() {
  use crate::support::wait_until;
  use std::io::Read;
  use std::process::{Command, Stdio};

  let scratch = Scratch::new();
  let trace = scratch.write("t.itf.json", &counter_trace(1).to_string());
  let mut core = Command::new(env!("CARGO_BIN_EXE_quint-connector"))
    .args(["replay-file", "--json", "--driver-cmd", &faulty("shutdown", "quiet-child"), "--trace"])
    .arg(trace)
    .env("FAULTY_DRIVER_DIR", scratch.path())
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .unwrap();
  let read_to_end = |mut pipe: Box<dyn Read + Send>| {
    std::thread::spawn(move || {
      let mut text = String::new();
      pipe.read_to_string(&mut text).map(|_| text)
    })
  };
  let stdout = read_to_end(Box::new(core.stdout.take().unwrap()));
  let stderr = read_to_end(Box::new(core.stderr.take().unwrap()));
  let status = core.wait().unwrap();
  // Only a pipe that something still holds takes this long.
  let limit = std::time::Instant::now() + std::time::Duration::from_secs(5);
  while !(stdout.is_finished() && stderr.is_finished()) && std::time::Instant::now() < limit {
    std::thread::sleep(std::time::Duration::from_millis(5));
  }
  let ended = [stdout.is_finished(), stderr.is_finished()];
  let child_ran = scratch.is_alive("alive-child");
  scratch.write("end-child", "");
  wait_until("the child has ended", || !scratch.is_alive("alive-child"));
  let (stdout, stderr) = (stdout.join().unwrap().unwrap(), stderr.join().unwrap().unwrap());
  assert_eq!(status.code(), Some(0), "{stdout}{stderr}");
  assert!(child_ran);
  assert_eq!(ended, [true, true], "[stdout, stderr] ended while the child ran");
}

#[test]
fn each_trace_gets_a_new_process_on_request() {
  let trace = counter_trace(1).to_string();
  let together = ["hello", "init:0", "step:0:1", "init:1", "step:1:1", "shutdown"];
  let apart = ["hello", "init:0", "step:0:1", "shutdown", "hello", "init:1", "step:1:1", "shutdown"];
  for (options, starts, requests) in [(&[][..], 1, &together[..]), (&["--restart-per-trace"], 2, &apart)] {
    let scratch = Scratch::new();
    let trace = scratch.write("t.itf.json", &trace);
    let output = replay_file(&scratch, &[&trace, &trace], &quoted(&example("faulty_driver")), options).finish();
    assert_eq!((output.code, scratch.starts()), (Some(0), starts));
    assert_eq!(scratch.requests(), requests);
    scratch.assert_no_process_left(&["alive-driver"]);
  }
}

#[test]
fn a_directory_is_replayed_in_the_order_of_its_numbers() {
  let scratch = Scratch::new();
  let dir = scratch.path().join("traces");
  // The directory in it is not a trace, whatever its name is.
  std::fs::create_dir_all(dir.join("t_1.itf.json")).unwrap();
  for steps in [10, 2, 9] {
    scratch.write(&format!("traces/t_{steps}.itf.json"), &counter_trace(steps).to_string());
  }
  let output = replay_file(&scratch, &[&dir], &quoted(&example("faulty_driver")), &[]).finish();
  let traces = json!([
    {"trace_index": 0, "steps_checked": 2},
    {"trace_index": 1, "steps_checked": 9},
    {"trace_index": 2, "steps_checked": 10},
  ]);
  assert_eq!(output.report(), json!({"outcome": "pass", "traces": traces}));
}

#[cfg(unix)]
#[test]
fn a_signal_to_the_core_kills_the_driver() {
  use crate::support::{ending_signals, wait_until};
  use std::os::unix::process::ExitStatusExt;

  for (name, signal) in ending_signals() {
    let scratch = Scratch::new();
    let trace = scratch.write("t.itf.json", &counter_trace(1).to_string());
    let mut run =
      replay_file(&scratch, &[&trace], &faulty("step:0:1", "child-then-hang"), &["--step-timeout-ms", "600000"]);
    wait_until("the child of the driver runs", || scratch.is_alive("alive-child"));
    run.signal(name);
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
