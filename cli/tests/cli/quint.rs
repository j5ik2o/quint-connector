//! The process of Quint in `run`, with a stand-in for Quint.

use crate::support::{example, install_batch_file, quoted, start_with, wait_until, Run, Scratch};
use serde_json::json;
use std::process::Command;

fn core() -> Command {
  Command::new(env!("CARGO_BIN_EXE_quint-connector"))
}

/// How the core gets the stand-in.
#[derive(Clone, Copy, Debug)]
enum Quint {
  /// The option `--quint` has its path.
  Named,
  /// It is `quint.cmd` on `PATH`, as npm installs Quint.
  BatchFile,
}

const QUINTS: &[Quint] = if cfg!(windows) { &[Quint::Named, Quint::BatchFile] } else { &[Quint::Named] };

fn run_quint<'a>(mut core: Command, scratch: &'a Scratch, quint: Quint, main: &str) -> Run<'a> {
  let driver = quoted(&example("faulty_driver"));
  let mut args = vec!["run", "--json", "--spec", "s.qnt", "--main", main, "--seed", "0x51ab", "--n-traces", "1"];
  args.extend(["--driver-cmd", &driver]);
  let program = example("fake_quint").display().to_string();
  match quint {
    | Quint::Named => args.extend(["--quint", &program]),
    | Quint::BatchFile => {
      let directory = scratch.path().join("bin");
      install_batch_file(&directory, "quint.cmd");
      core.env("PATH", directory);
    },
  }
  start_with(core, scratch, &args)
}

/// A run in which Quint and a process without a parent never end.
fn start_hanging(core: Command, scratch: &Scratch, quint: Quint) -> Run<'_> {
  let run = run_quint(core, scratch, quint, "hang");
  // Quint takes this lock when the other process runs and has lost its parent.
  wait_until("Quint and its child run", || scratch.is_alive("alive-quint"));
  run
}

#[cfg(unix)]
#[test]
fn a_signal_to_the_core_kills_quint_and_a_process_without_a_parent_and_removes_the_traces() {
  use crate::support::ending_signals;
  use std::os::unix::process::ExitStatusExt;

  for (name, signal) in ending_signals() {
    let scratch = Scratch::new();
    let mut run = start_hanging(core(), &scratch, Quint::Named);
    assert_eq!(scratch.temporary_files(), 1);
    run.signal(name);
    assert_eq!(run.child.wait().unwrap().signal(), Some(signal));
    scratch.assert_no_process_left(&["alive-child", "alive-quint"]);
    assert_eq!(scratch.temporary_files(), 0, "after SIG{name}");
  }
}

#[cfg(unix)]
#[test]
fn a_core_that_starts_with_an_ignored_sighup_goes_on_ignoring_it() {
  use std::os::unix::process::ExitStatusExt;

  let mut core = Command::new("/bin/sh");
  core.args(["-c", r#"trap "" HUP; exec "$0" "$@""#, env!("CARGO_BIN_EXE_quint-connector")]);
  let scratch = Scratch::new();
  let mut run = start_hanging(core, &scratch, Quint::Named);
  run.signal("HUP");
  // The core would handle SIGHUP first, because it arrives first.
  run.signal("TERM");
  assert_eq!(run.child.wait().unwrap().signal(), Some(15));
  scratch.assert_no_process_left(&["alive-child", "alive-quint"]);
  assert_eq!(scratch.temporary_files(), 0);
}

#[cfg(windows)]
#[test]
fn ctrl_c_and_ctrl_break_kill_quint_and_a_process_without_a_parent_and_remove_the_traces() {
  use std::os::windows::process::CommandExt;
  use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;

  /// The core gets a console of its own, so that the event reaches no test.
  const CREATE_NO_WINDOW: u32 = 0x0800_0000;
  const STATUS_CONTROL_C_EXIT: i32 = 0xC000_013A_u32 as i32;

  // The core inherits whether Ctrl+C is ignored. Git Bash starts this test so.
  // SAFETY: without a handler, the function only changes that attribute.
  assert_ne!(unsafe { SetConsoleCtrlHandler(None, 0) }, 0);

  for (event, quint) in
    ["ctrl-c", "ctrl-break"].into_iter().flat_map(|event| QUINTS.iter().map(move |quint| (event, *quint)))
  {
    let scratch = Scratch::new();
    let mut core = core();
    core.creation_flags(CREATE_NO_WINDOW);
    let mut run = start_hanging(core, &scratch, quint);
    assert_eq!(scratch.temporary_files(), 1);
    let sent = Command::new(example("console_event")).args([event, &run.child.id().to_string()]).status().unwrap();
    assert!(sent.success(), "{event}");
    wait_until("the core has ended", || run.child.try_wait().unwrap().is_some());
    assert_eq!(run.child.wait().unwrap().code(), Some(STATUS_CONTROL_C_EXIT), "{event}, {quint:?}");
    scratch.assert_no_process_left(&["alive-child", "alive-quint"]);
    assert_eq!(scratch.temporary_files(), 0, "after {event}, {quint:?}");
  }
}

// Windows has no signal that a program can catch when another one ends it.
#[cfg(windows)]
#[test]
fn the_end_of_the_core_kills_quint_and_a_process_without_a_parent() {
  for quint in QUINTS {
    let scratch = Scratch::new();
    let mut run = start_hanging(core(), &scratch, *quint);
    run.child.kill().unwrap();
    run.child.wait().unwrap();
    scratch.assert_no_process_left(&["alive-child", "alive-quint"]);
  }
}

#[test]
fn a_process_that_quint_leaves_behind_is_killed_and_the_run_passes() {
  for quint in QUINTS {
    let scratch = Scratch::new();
    let output = run_quint(core(), &scratch, *quint, "leave-child").finish();
    let traces = json!([{"trace_index": 0, "steps_checked": 0}]);
    assert_eq!(output.report(), json!({"outcome": "pass", "seed": "0x51ab", "traces": traces}), "{}", output.stderr);
    assert_eq!(output.code, Some(0));
    scratch.assert_no_process_left(&["alive-child", "alive-driver", "alive-quint"]);
  }
}

#[test]
fn a_temporary_directory_can_have_the_placeholder_of_quint_in_its_name() {
  let scratch = Scratch::new();
  scratch.write("s.qnt", "");
  let temporary = scratch.path().join("tmp").join("a{seq}b");
  let quint = example("fake_quint");
  // A relative entry of `PATH`, such as `node_modules/.bin`.
  std::fs::create_dir(scratch.path().join("bin")).unwrap();
  let linked = format!("quint-on-path{}", std::env::consts::EXE_SUFFIX);
  std::fs::hard_link(&quint, scratch.path().join("bin").join(&linked)).unwrap();
  let mut quints = vec![quint.to_str().unwrap(), &linked];
  if cfg!(windows) {
    install_batch_file(&scratch.path().join("bin"), "quint-batch.cmd");
    quints.push("quint-batch");
  }
  let driver = quoted(&example("faulty_driver"));
  for quint in quints {
    let output = core()
      .args(["run", "--quint", quint, "--spec", "s.qnt", "--main", "read-spec", "--n-traces", "1"])
      .args(["--driver-cmd", &driver])
      .current_dir(scratch.path())
      .env("PATH", "bin")
      .env("TMPDIR", &temporary)
      // The name of that variable on Windows.
      .env("TMP", &temporary)
      .env("FAULTY_DRIVER_DIR", scratch.path())
      .output()
      .unwrap();
    assert_eq!(output.status.code(), Some(0), "{quint}: {}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(std::fs::read_dir(&temporary).unwrap().count(), 0);
  }
}

#[test]
fn an_error_of_quint_is_reported() {
  for quint in QUINTS {
    let scratch = Scratch::new();
    let output = run_quint(core(), &scratch, *quint, "fail").finish();
    assert_eq!((output.code, output.stdout.as_str()), (Some(1), ""));
    for text in ["quint run --mbt failed with status exit ", ": 3: a type error in the specification", "(seed 0x51ab)"]
    {
      assert!(output.stderr.contains(text), "{:?} lacks {text:?}", output.stderr);
    }
  }
}

#[test]
fn a_damaged_file_of_quint_is_reported_with_the_seed() {
  let scratch = Scratch::new();
  let output = run_quint(core(), &scratch, Quint::Named, "damage").finish();
  assert_eq!((output.code, output.stdout.as_str()), (Some(1), ""));
  for text in ["cannot parse trace file", "(seed 0x51ab)"] {
    assert!(output.stderr.contains(text), "{:?} lacks {text:?}", output.stderr);
  }
}

#[cfg(unix)]
#[test]
fn a_seed_in_the_environment_that_is_not_unicode_is_an_error() {
  use std::os::unix::ffi::OsStrExt;

  let scratch = Scratch::new();
  let mut core = core();
  core.env("QUINT_SEED", std::ffi::OsStr::from_bytes(b"0x51\xff"));
  let quint = example("fake_quint").display().to_string();
  let args = ["run", "--quint", &quint, "--spec", "s.qnt", "--main", "leave-child", "--n-traces", "1"];
  let output = start_with(core, &scratch, &[&args[..], &["--driver-cmd", "d"]].concat()).finish();
  assert_eq!(output.code, Some(2), "{}", output.stderr);
  assert!(output.stderr.contains("invalid seed: seed \"0x51\u{fffd}\""), "{}", output.stderr);
}
