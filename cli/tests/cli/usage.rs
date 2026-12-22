//! What stops the core before a replay writes only to stderr.

use crate::support::{counter_trace, example, quoted, start, Scratch};

fn assert_stops(args: &[&str], code: i32, message: &str) {
  let scratch = Scratch::new();
  let output = start(&scratch, args).finish();
  assert_eq!((output.code, output.stdout.as_str()), (Some(code), ""), "{args:?}: {}", output.stderr);
  assert!(output.stderr.contains(message), "{args:?}: {:?} lacks {message:?}", output.stderr);
  assert_eq!(scratch.starts(), 0, "{args:?} started the driver");
}

#[test]
fn the_version_is_one_line_that_adapters_can_read() {
  let output = start(&Scratch::new(), &["--version"]).finish();
  let version = env!("CARGO_PKG_VERSION");
  assert_eq!((output.code, output.stderr.as_str()), (Some(0), ""));
  let quint = include_str!("../../../QUINT_VERSION").trim();
  assert_eq!(output.stdout, format!("quint-connector {version} (Quint {quint})\n"));
  assert_stops(&["--version", "--json"], 2, "unknown subcommand");
}

#[test]
fn a_wrong_option_is_a_usage_error() {
  let cases: [(&[&str], &str); 13] = [
    (&[], "Usage:"),
    (&["replay"], "unknown subcommand"),
    (&["replay-file", "--trace", "t"], "--driver-cmd is required"),
    (&["replay-file", "--driver-cmd", "d"], "--trace is required"),
    (&["replay-file", "--driver-cmd", " ", "--trace", "t"], "driver command is empty"),
    (&["replay-file", "--driver-cmd", "'d", "--trace", "t"], "without its partner"),
    (&["replay-file", "--driver-cmd", "d", "--trace", "t", "--step-timeout-ms", "0"], "integer of at least 1"),
    (&["replay-file", "--driver-cmd", "d", "--trace", "t", "--init-timeout-ms", "1.5"], "integer of at least 1"),
    (&["replay-file", "--driver-cmd", "d", "--trace", "t", "--seed", "51ab"], "invalid seed"),
    (&["replay-file", "--driver-cmd", "d", "--trace", "t", "--spec", "s"], "unknown option --spec"),
    (&["replay-file", "--driver-cmd", "d", "--driver-cmd", "e", "--trace", "t"], "more than once"),
    (&["replay-file", "--driver-cmd", "d", "--trace"], "--trace needs a value"),
    (&["run", "--driver-cmd", "d", "--spec", "s"], "--main is required"),
  ];
  for (args, message) in cases {
    assert_stops(args, 2, message);
  }
}

#[test]
fn an_integer_out_of_range_names_the_limit_that_it_breaks() {
  let replay = ["replay-file", "--driver-cmd", "d", "--trace", "t"];
  let run = ["run", "--driver-cmd", "d", "--spec", "s", "--main", "m"];
  let cases: [(&[&str], &str, &str, &str); 7] = [
    (&replay, "--init-timeout-ms", "18446744073709551616", "at most 18446744073709551615"),
    (&replay, "--step-timeout-ms", "99999999999999999999999", "at most 18446744073709551615"),
    (&replay, "--step-timeout-ms", "-1", "at least 1"),
    (&run, "--max-samples", "4294967296", "at most 4294967295"),
    (&run, "--max-steps", "4294967296", "at most 4294967295"),
    (&run, "--n-traces", "4294967296", "at most 4294967295"),
    (&run, "--n-traces", "0", "at least 1"),
  ];
  for (args, option, value, limit) in cases {
    let message = format!("{option} must be an integer of {limit}, got \"{value}\"");
    assert_stops(&[args, &[option, value]].concat(), 2, &message);
  }
}

#[test]
fn a_trace_that_cannot_be_replayed_stops_the_core() {
  let scratch = Scratch::new();
  let driver = quoted(&example("faulty_driver"));
  let stops = |trace: &str, message: &str| {
    assert_stops(&["replay-file", "--json", "--driver-cmd", &driver, "--trace", trace], 1, message);
  };
  // The scratch directory has no trace yet, only a directory with one.
  std::fs::create_dir(scratch.path().join("nested")).unwrap();
  scratch.write("nested/t.itf.json", &counter_trace(1).to_string());
  stops(scratch.path().to_str().unwrap(), "has no .itf.json file");
  stops(scratch.path().join("missing").to_str().unwrap(), "cannot read trace file");
  stops(scratch.write("text", "text").to_str().unwrap(), "not valid JSON");
  stops(scratch.write("status", r##"{"#meta": {"status": "error"}, "states": []}"##).to_str().unwrap(), "status");
  stops(scratch.write("twice", r#"{"states": [], "states": []}"#).to_str().unwrap(), "repeated key");
}

#[test]
fn run_without_quint_stops_the_core() {
  let args = ["run", "--json", "--driver-cmd", "d", "--spec", "s", "--main", "m", "--seed", "0x1"];
  assert_stops(&args, 1, "cannot run quint");
}

#[cfg(unix)]
#[test]
fn an_argument_that_is_not_unicode_is_a_usage_error() {
  use std::os::unix::ffi::OsStrExt;

  let trace = std::ffi::OsStr::from_bytes(b"t\xff.itf.json");
  let output = std::process::Command::new(env!("CARGO_BIN_EXE_quint-connector"))
    .args(["replay-file", "--driver-cmd", "d", "--trace"])
    .arg(trace)
    .output()
    .unwrap();
  let stderr = String::from_utf8(output.stderr).unwrap();
  assert_eq!((output.status.code(), output.stdout.as_slice()), (Some(2), &[][..]), "{stderr}");
  assert!(stderr.contains(r#"the argument "t\xFF.itf.json" is not valid Unicode"#), "{stderr}");
}
