//! `quint-connector` CLI (Imperative Shell).
//!
//! Two subcommands, both replaying Quint ITF traces 1:1 against a
//! driver (see `spec/replay-protocol.md`):
//!
//! - `run`: generate traces with `quint run --mbt` (pinned Quint
//!   version only), then replay them.
//! - `replay-file`: replay a committed `.itf.json` file. Quint is
//!   never invoked; this is the deterministic regression mode.
//!
//! Phase 1 only: the only driver is the counter example driver
//! (`--driver counter`). The binary wires it in so `run` can replay
//! the counter spec end to end; in Phase 2 the binary is driven by
//! sidecar adapters instead.

use counter_example::CounterDriver;
use quint_connector_core::domain::itf::parse_trace;
use quint_connector_core::domain::replay::{replay_trace, ReplayError};
use quint_connector_core::domain::seed::resolve_seed;
use quint_connector_core::shell::quint::{
    generate_traces, GenerateTracesArgs, PINNED_QUINT_VERSION,
};
use quint_connector_core::shell::trace_file::read_trace_file;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

fn usage() -> String {
    format!(
        "quint-connector {PINNED_QUINT_VERSION} (Quint {PINNED_QUINT_VERSION})\n\
         \n\
         Usage:\n\
         \n\
         \x20 quint-connector run --spec <path> [--main <module>] [--seed <0x...>] \\\n\
         \x20   [--max-samples <n>] [--max-steps <n>] [--n-traces <n>] \\\n\
         \x20   [--quint <bin>] [--driver counter] [--broken]\n\
         \n\
         \x20 quint-connector replay-file --trace <path> [--driver counter] [--broken]\n\
         \n\
         run: generate traces with `quint run --mbt` (pinned Quint only) and replay them.\n\
         replay-file: replay a committed .itf.json file. Quint is never invoked.\n\
         --broken: use the deliberately broken counter driver (negative control)."
    )
}

/// A tiny hand-rolled argument parser: `--key value` and `--flag`.
/// Unknown arguments are a usage error, never silently ignored.
struct Args {
    values: Vec<(String, String)>,
    flags: Vec<String>,
}

impl Args {
    fn parse(rest: &[String]) -> Result<Args, String> {
        let mut values = Vec::new();
        let mut flags = Vec::new();
        let mut i = 0;
        while i < rest.len() {
            let arg = &rest[i];
            if let Some(key) = arg.strip_prefix("--") {
                if i + 1 < rest.len() && !rest[i + 1].starts_with("--") {
                    values.push((key.to_string(), rest[i + 1].clone()));
                    i += 2;
                } else {
                    flags.push(key.to_string());
                    i += 1;
                }
            } else {
                return Err(format!("unexpected argument {arg:?}"));
            }
        }
        Ok(Args { values, flags })
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.values
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    fn has(&self, key: &str) -> bool {
        self.flags.iter().any(|f| f == key)
    }
}

fn generated_seed() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("0x{nanos:x}")
}

fn make_driver(broken: bool) -> CounterDriver {
    if broken {
        CounterDriver::faulty()
    } else {
        CounterDriver::new()
    }
}

fn fail(message: &str) -> ExitCode {
    eprintln!("quint-connector: FAILED: {message}");
    ExitCode::from(1)
}

fn run_command(args: &Args) -> ExitCode {
    let spec = match args.get("spec") {
        Some(s) => PathBuf::from(s),
        None => {
            eprintln!("{}", usage());
            return ExitCode::from(2);
        }
    };
    if args.get("driver").is_some_and(|d| d != "counter") {
        return fail("Phase 1 only supports --driver counter");
    }
    let main_module = args.get("main").unwrap_or("counter").to_string();
    let max_samples: u32 = match args.get("max-samples").unwrap_or("10").parse() {
        Ok(n) => n,
        Err(_) => return fail("--max-samples must be a non-negative integer"),
    };
    let max_steps: u32 = match args.get("max-steps").unwrap_or("10").parse() {
        Ok(n) => n,
        Err(_) => return fail("--max-steps must be a non-negative integer"),
    };
    let n_traces: u32 = match args.get("n-traces").unwrap_or("10").parse() {
        Ok(n) => n,
        Err(_) => return fail("--n-traces must be a non-negative integer"),
    };
    if n_traces == 0 {
        return fail("--n-traces must be at least 1; zero traces would vacuously pass");
    }
    let quint_bin = args.get("quint").unwrap_or("quint").to_string();
    let seed = match resolve_seed(
        args.get("seed"),
        std::env::var("QUINT_SEED").ok().as_deref(),
        &generated_seed(),
    ) {
        Ok(seed) => seed,
        Err(e) => return fail(&format!("invalid seed: {e}")),
    };

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let out_dir =
        std::env::temp_dir().join(format!("quint-connector-{}-{nanos:x}", std::process::id()));
    let traces = match generate_traces(&GenerateTracesArgs {
        quint_bin: &quint_bin,
        spec_path: &spec,
        main_module: &main_module,
        seed: &seed,
        max_samples,
        max_steps,
        n_traces,
        out_dir: &out_dir,
    }) {
        Ok(traces) => traces,
        Err(e) => return fail(&format!("{e}")),
    };

    let config = CounterDriver::config();
    let mut replayed = 0usize;
    for (trace_index, path) in traces.iter().enumerate() {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) => {
                return fail(&format!(
                    "cannot read generated trace {}: {e}",
                    path.display()
                ))
            }
        };
        let trace = match parse_trace(&text) {
            Ok(trace) => trace,
            Err(e) => {
                return fail(&format!(
                    "trace {trace_index} ({}): unreadable: {e}",
                    path.display()
                ))
            }
        };
        let mut driver = make_driver(args.has("broken"));
        match replay_trace(&trace, &mut driver, &config, trace_index) {
            Ok(outcome) => {
                replayed += 1;
                println!(
                    "trace {trace_index}: pass ({} steps checked)",
                    outcome.steps_checked
                );
            }
            Err(e) => {
                return fail(&format!("trace {trace_index}: {e}"));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&out_dir);
    println!("pass: {replayed} trace(s) replayed, seed {seed}");
    ExitCode::SUCCESS
}

fn replay_file_command(args: &Args) -> ExitCode {
    let trace_path = match args.get("trace") {
        Some(s) => PathBuf::from(s),
        None => {
            eprintln!("{}", usage());
            return ExitCode::from(2);
        }
    };
    if args.get("driver").is_some_and(|d| d != "counter") {
        return fail("Phase 1 only supports --driver counter");
    }
    // Note: Quint is deliberately never invoked here. This is the
    // deterministic regression mode.
    let trace = match read_trace_file(&trace_path) {
        Ok(trace) => trace,
        Err(e) => return fail(&format!("{e}")),
    };
    let config = CounterDriver::config();
    let mut driver = make_driver(args.has("broken"));
    match replay_trace(&trace, &mut driver, &config, 0) {
        Ok(outcome) => {
            println!(
                "pass: {} ({} steps checked, no Quint invoked)",
                trace_path.display(),
                outcome.steps_checked
            );
            ExitCode::SUCCESS
        }
        Err(ReplayError::Divergence(d)) => fail(&format!("{d}")),
        Err(e) => fail(&format!("{}: {e}", trace_path.display())),
    }
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.is_empty() {
        eprintln!("{}", usage());
        return ExitCode::from(2);
    }
    let (subcommand, rest) = argv.split_first().unwrap();
    let args = match Args::parse(rest) {
        Ok(args) => args,
        Err(e) => {
            eprintln!("quint-connector: {e}\n{}", usage());
            return ExitCode::from(2);
        }
    };
    match subcommand.as_str() {
        "run" => run_command(&args),
        "replay-file" => replay_file_command(&args),
        other => {
            eprintln!("quint-connector: unknown subcommand {other:?}\n{}", usage());
            ExitCode::from(2)
        }
    }
}
