//! `quint-connector` CLI (Imperative Shell).
//!
//! Two subcommands, both replaying Quint ITF traces 1:1 against a driver
//! in another process (see `spec/replay-protocol.md` and
//! `spec/sidecar-protocol.md`):
//!
//! - `run`: generate traces with `quint run --mbt` (pinned Quint
//!   version only), then replay them.
//! - `replay-file`: replay committed `.itf.json` files. Quint is never
//!   invoked; this is the deterministic regression mode.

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

mod args;
mod report;

use args::{Args, Options};
use quint_connector_core::domain::seed::{seed_suffix, validate_seed};
use quint_connector_core::shell::quint::{GenerateTracesArgs, PINNED_QUINT_VERSION};
use quint_connector_core::shell::sidecar::{replay_traces, RunFailure, SidecarOptions};
use quint_connector_core::shell::{
  find_trace_files, kill_processes_on_signal, new_traces, read_traces, seed_of_new_run, ReadTracesError,
};
use quint_connector_core::{ItfTrace, ReplayOutcome};
use std::ffi::OsString;
use std::fmt::Display;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

const DEFAULT_INIT_TIMEOUT_MS: u64 = 30_000;
const DEFAULT_STEP_TIMEOUT_MS: u64 = 10_000;

const DRIVER_OPTIONS: Options = Options {
  single: &["seed", "driver-cmd", "init-timeout-ms", "step-timeout-ms"],
  repeated: &[],
  flags: &["restart-per-trace", "json"],
};
const RUN_OPTIONS: Options =
  Options { single: &["spec", "main", "max-samples", "max-steps", "n-traces", "quint"], repeated: &[], flags: &[] };
const REPLAY_FILE_OPTIONS: Options = Options { single: &[], repeated: &["trace"], flags: &[] };

fn usage() -> String {
  format!(
    "{}

Usage:

  quint-connector run --spec <path> --main <module> [--seed <0x...>] \\
    [--max-samples <n>] [--max-steps <n>] [--n-traces <n>] [--quint <bin>] \\
    --driver-cmd <command> [options]

  quint-connector replay-file --trace <file or directory> [--trace ...] \\
    [--seed <0x...>] --driver-cmd <command> [options]

  quint-connector --version

run: generate traces with `quint run --mbt` (pinned Quint only) and replay them.
replay-file: replay committed .itf.json files. Quint is never invoked.

Options:
  --driver-cmd <command>  the driver program and its arguments (no shell is started)
  --init-timeout-ms <n>   limit for hello and for each init (default {DEFAULT_INIT_TIMEOUT_MS})
  --step-timeout-ms <n>   limit for each step and for shutdown (default {DEFAULT_STEP_TIMEOUT_MS})
  --restart-per-trace     start a new driver process for each trace
  --json                  write the report to stdout as one JSON object",
    version()
  )
}

/// Adapters read this line to reject a program that does not belong to them
/// (`spec/sidecar-protocol.md` section 7.1).
fn version() -> String {
  format!("quint-connector {} (Quint {PINNED_QUINT_VERSION})", env!("CARGO_PKG_VERSION"))
}

/// Why the program ends without a pass.
enum Failure {
  Usage(String),
  /// Nothing could be replayed.
  Stopped(String),
  Replay {
    failure: RunFailure,
    seed: Option<String>,
  },
}

struct Passed {
  outcomes: Vec<ReplayOutcome>,
  seed: Option<String>,
}

fn sidecar_options(args: &Args) -> Result<SidecarOptions, String> {
  Ok(SidecarOptions {
    command: args.require("driver-cmd")?.parse()?,
    init_timeout: Duration::from_millis(args.integer("init-timeout-ms", 1..=u64::MAX, DEFAULT_INIT_TIMEOUT_MS)?),
    step_timeout: Duration::from_millis(args.integer("step-timeout-ms", 1..=u64::MAX, DEFAULT_STEP_TIMEOUT_MS)?),
    restart_per_trace: args.has("restart-per-trace"),
  })
}

fn replay(
  traces: Result<Vec<ItfTrace>, ReadTracesError>,
  options: &SidecarOptions,
  seed: Option<String>,
) -> Result<Passed, Failure> {
  let replayed = match traces {
    | Ok(traces) => replay_traces(&traces, options),
    | Err(ReadTracesError::State(error)) => Err(error.into()),
    | Err(ReadTracesError::File(e)) => return Err(Failure::Stopped(e.to_string())),
  };
  match replayed {
    | Ok(outcomes) => Ok(Passed { outcomes, seed }),
    | Err(failure) => Err(Failure::Replay { failure, seed }),
  }
}

fn run_command(args: &Args) -> Result<Passed, Failure> {
  let options = sidecar_options(args).map_err(Failure::Usage)?;
  let spec = PathBuf::from(args.require("spec").map_err(Failure::Usage)?);
  let main_module = args.require("main").map_err(Failure::Usage)?;
  let max_samples = args.integer("max-samples", 0..=u32::MAX, 10).map_err(Failure::Usage)?;
  let max_steps = args.integer("max-steps", 0..=u32::MAX, 10).map_err(Failure::Usage)?;
  let n_traces = args.integer("n-traces", 1..=u32::MAX, 10).map_err(Failure::Usage)?;
  let seed = seed_of_new_run(args.get("seed")).map_err(|e| Failure::Usage(format!("invalid seed: {e}")))?;
  let traces = new_traces(&GenerateTracesArgs {
    quint_bin: args.get("quint").unwrap_or("quint"),
    spec_path: &spec,
    main_module,
    seed: &seed,
    max_samples,
    max_steps,
    n_traces,
  });
  replay(traces, &options, Some(seed))
}

fn replay_file_command(args: &Args) -> Result<Passed, Failure> {
  let options = sidecar_options(args).map_err(Failure::Usage)?;
  let seed = args.get("seed").map(str::to_string);
  if let Some(seed) = &seed {
    validate_seed(seed).map_err(|e| Failure::Usage(format!("invalid seed: {e}")))?;
  }
  args.require("trace").map_err(Failure::Usage)?;
  let paths: Vec<PathBuf> = args.get_all("trace").map(PathBuf::from).collect();
  // Quint is never invoked here. This is the deterministic regression mode.
  let files = find_trace_files(&paths).map_err(|e| Failure::Stopped(e.to_string()))?;
  replay(read_traces(&files), &options, seed)
}

/// Write one line of the report. A report that cannot be written must not
/// look like a pass, so this panics, as `println!` does.
fn print_line(line: impl Display) {
  if let Err(e) = writeln!(std::io::stdout().lock(), "{line}") {
    panic!("failed printing to stdout: {e}");
  }
}

/// Write a message to stderr. Nobody may read it, and the report and the exit
/// code still count.
fn print_message(message: impl Display) {
  let _ = writeln!(std::io::stderr().lock(), "{message}");
}

fn print_passed(passed: &Passed, as_json: bool) {
  let seed = passed.seed.as_deref();
  if as_json {
    print_line(report::pass(&passed.outcomes, seed));
    return;
  }
  for outcome in &passed.outcomes {
    print_line(format_args!("trace {}: pass ({} steps checked)", outcome.trace_index, outcome.steps_checked));
  }
  print_line(format_args!("pass: {} trace(s) replayed{}", passed.outcomes.len(), seed_suffix(seed)));
}

fn print_replay_failure(failure: &RunFailure, seed: Option<&str>, as_json: bool) {
  print_message(format_args!("quint-connector: FAILED: {}{}", failure.error, seed_suffix(seed)));
  if let Some(cleanup) = &failure.cleanup {
    print_message(format_args!("quint-connector: the driver also failed to shut down: {cleanup}"));
  }
  if as_json {
    match report::fail(&failure.error, seed) {
      | Ok(report) => print_line(report),
      | Err(e) => print_message(format_args!("quint-connector: cannot write the report: {}", e.0)),
    }
  }
}

fn main() -> ExitCode {
  let argv: Vec<String> = match std::env::args_os().skip(1).map(OsString::into_string).collect() {
    | Ok(argv) => argv,
    | Err(argument) => {
      print_message(format_args!("quint-connector: the argument {argument:?} is not valid Unicode"));
      return ExitCode::from(2);
    },
  };
  if argv == ["--version"] {
    print_line(version());
    return ExitCode::SUCCESS;
  }
  let (command, options): (fn(&Args) -> _, _) = match argv.first().map(String::as_str) {
    | Some("run") => (run_command, &RUN_OPTIONS),
    | Some("replay-file") => (replay_file_command, &REPLAY_FILE_OPTIONS),
    | other => {
      if let Some(other) = other {
        print_message(format_args!("quint-connector: unknown subcommand {other:?}"));
      }
      print_message(format_args!("{}", usage()));
      return ExitCode::from(2);
    },
  };
  if let Err(e) = kill_processes_on_signal() {
    print_message(format_args!("quint-connector: cannot handle signals: {e}"));
    return ExitCode::from(1);
  }
  let mut as_json = false;
  let result = Args::parse(&argv[1..], &[&DRIVER_OPTIONS, options]).map_err(Failure::Usage).and_then(|args| {
    as_json = args.has("json");
    command(&args)
  });
  match result {
    | Ok(passed) => {
      print_passed(&passed, as_json);
      ExitCode::SUCCESS
    },
    | Err(Failure::Usage(message)) => {
      print_message(format_args!("quint-connector: {message}\n{}", usage()));
      ExitCode::from(2)
    },
    | Err(Failure::Stopped(message)) => {
      print_message(format_args!("quint-connector: FAILED: {message}"));
      ExitCode::from(1)
    },
    | Err(Failure::Replay { failure, seed }) => {
      print_replay_failure(&failure, seed.as_deref(), as_json);
      ExitCode::from(1)
    },
  }
}
