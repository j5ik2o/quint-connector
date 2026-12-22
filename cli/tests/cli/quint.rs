//! The process of Quint in `run`, with a stand-in for Quint.

use crate::support::{example, quoted, start, wait_until, Run, Scratch};
use serde_json::json;

fn run_quint<'a>(scratch: &'a Scratch, main: &str) -> Run<'a> {
  let quint = example("fake_quint").display().to_string();
  let driver = quoted(&example("faulty_driver"));
  let args = ["run", "--json", "--quint", &quint, "--spec", "s.qnt", "--main", main, "--seed", "0x51ab"];
  start(scratch, &[&args[..], &["--n-traces", "1", "--driver-cmd", &driver]].concat())
}

/// A run in which Quint and a process without a parent never end.
fn start_hanging(scratch: &Scratch) -> Run<'_> {
  let run = run_quint(scratch, "hang");
  // Quint takes this lock when the other process runs and has lost its parent.
  wait_until("Quint and its child run", || scratch.is_alive("alive-quint"));
  run
}

#[cfg(unix)]
#[test]
fn a_signal_to_the_core_kills_quint_and_a_process_without_a_parent() {
  use std::os::unix::process::ExitStatusExt;

  for (name, signal) in [("INT", 2), ("TERM", 15)] {
    let scratch = Scratch::new();
    let mut run = start_hanging(&scratch);
    run.signal(name);
    assert_eq!(run.child.wait().unwrap().signal(), Some(signal));
    scratch.assert_no_process_left(&["alive-child", "alive-quint"]);
  }
}

// Windows has no signal that a program can catch when another one ends it.
#[cfg(windows)]
#[test]
fn the_end_of_the_core_kills_quint_and_a_process_without_a_parent() {
  let scratch = Scratch::new();
  let mut run = start_hanging(&scratch);
  run.child.kill().unwrap();
  run.child.wait().unwrap();
  scratch.assert_no_process_left(&["alive-child", "alive-quint"]);
}

#[test]
fn a_process_that_quint_leaves_behind_is_killed_and_the_run_passes() {
  let scratch = Scratch::new();
  let output = run_quint(&scratch, "leave-child").finish();
  let traces = json!([{"trace_index": 0, "steps_checked": 0}]);
  assert_eq!(output.report(), json!({"outcome": "pass", "seed": "0x51ab", "traces": traces}), "{}", output.stderr);
  assert_eq!(output.code, Some(0));
  scratch.assert_no_process_left(&["alive-child", "alive-driver", "alive-quint"]);
}

#[test]
fn an_error_of_quint_is_reported() {
  let scratch = Scratch::new();
  let output = run_quint(&scratch, "fail").finish();
  assert_eq!((output.code, output.stdout.as_str()), (Some(1), ""));
  for text in ["quint run --mbt failed with status exit ", ": 3: a type error in the specification", "(seed 0x51ab)"] {
    assert!(output.stderr.contains(text), "{:?} lacks {text:?}", output.stderr);
  }
}

#[test]
fn a_damaged_file_of_quint_is_reported_with_the_seed() {
  let scratch = Scratch::new();
  let output = run_quint(&scratch, "damage").finish();
  assert_eq!((output.code, output.stdout.as_str()), (Some(1), ""));
  for text in ["cannot parse trace file", "(seed 0x51ab)"] {
    assert!(output.stderr.contains(text), "{:?} lacks {text:?}", output.stderr);
  }
}
