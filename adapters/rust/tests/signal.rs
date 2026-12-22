//! Quint must not outlive the test process (`spec/replay-protocol.md` §6.1).

#![cfg(unix)]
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

use quint_connector::{Driver, DriverConfig, DriverError, Picks, QuintReplay, Simulation, State};
use std::{
  fs,
  os::unix::{fs::PermissionsExt, process::ExitStatusExt},
  path::Path,
  process::{Command, Stdio},
  thread::sleep,
  time::{Duration, Instant},
};

/// Set in the process that gets the signal. It names the directory.
const DIRECTORY: &str = "QUINT_CONNECTOR_SIGNAL_TEST";

/// Has the version of Quint, writes a trace and its process ID, and never ends.
const HANGING_QUINT: &str = r#"#!/bin/sh
if [ "$1" = --version ]; then echo "$VERSION"; exit; fi
while [ "$1" != --out-itf ]; do shift; done
echo '{}' > "$2"
echo $$ > "$QUINT_CONNECTOR_SIGNAL_TEST/pid.tmp"
mv "$QUINT_CONNECTOR_SIGNAL_TEST/pid.tmp" "$QUINT_CONNECTOR_SIGNAL_TEST/pid"
exec sleep 600
"#;

struct NoDriver;

impl Driver for NoDriver {
  fn step(&mut self, _: &str, _: &Picks) -> Result<(), DriverError> {
    Ok(())
  }

  fn project(&self) -> Result<State, DriverError> {
    Ok(State::default())
  }
}

fn wait_until(what: &str, condition: impl Fn() -> bool) {
  let start = Instant::now();
  while !condition() {
    assert!(start.elapsed() < Duration::from_secs(30), "timeout: {what}");
    sleep(Duration::from_millis(20));
  }
}

fn signal(name: &str, pid: &str) -> bool {
  Command::new("kill").args([name, pid]).stderr(Stdio::null()).status().unwrap().success()
}

#[test]
fn a_signal_to_the_test_process_kills_quint_and_removes_the_traces() {
  if let Ok(directory) = std::env::var(DIRECTORY) {
    let quint = Path::new(&directory).join("quint").display().to_string();
    let replay = QuintReplay::new(DriverConfig::new(["x"], ["Step"]), |_| Ok(NoDriver));
    panic!("Quint must hang: {:?}", replay.run(&Simulation::new("s.qnt", "s").quint(quint)));
  }

  // The process below inherits an ignored SIGHUP, and then does not end.
  let ignores_hangup = Command::new("/bin/sh").args(["-c", "kill -HUP $$"]).status().unwrap().success();
  for (name, number) in [("-HUP", 1), ("-INT", 2), ("-TERM", 15)] {
    if name == "-HUP" && ignores_hangup {
      continue;
    }
    let directory = std::env::temp_dir().join(format!("quint-connector-signal-{}{name}", std::process::id()));
    let temporary = directory.join("tmp");
    fs::create_dir_all(&temporary).unwrap();
    let quint = directory.join("quint");
    let version = include_str!("../../../QUINT_VERSION").trim();
    fs::write(&quint, HANGING_QUINT.replace("$VERSION", version)).unwrap();
    fs::set_permissions(&quint, fs::Permissions::from_mode(0o755)).unwrap();

    let mut test = Command::new(std::env::current_exe().unwrap())
      .args(["--exact", "a_signal_to_the_test_process_kills_quint_and_removes_the_traces"])
      .env(DIRECTORY, &directory)
      .env("TMPDIR", &temporary)
      .stdout(Stdio::null())
      .spawn()
      .unwrap();
    wait_until("Quint runs", || directory.join("pid").exists());
    let quint = fs::read_to_string(directory.join("pid")).unwrap();
    assert_eq!(fs::read_dir(&temporary).unwrap().count(), 1);
    assert!(signal(name, &test.id().to_string()));
    assert_eq!(test.wait().unwrap().signal(), Some(number));
    wait_until("Quint is killed", || !signal("-0", quint.trim()));
    assert_eq!(fs::read_dir(&temporary).unwrap().count(), 0, "after {name}");
    fs::remove_dir_all(directory).unwrap();
  }
}
