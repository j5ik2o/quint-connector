//! A stand-in for Quint, for the CLI tests. The value of `--main` says what
//! it does:
//!
//! - `hang`: start a process that loses its parent, write a trace, and never
//!   end;
//! - `leave-child`: start the same process, write a trace, and end;
//! - `read-spec`: read the specification, and write a trace;
//! - `damage`: write a file that is not a trace;
//! - `fail`: write to stderr and end with exit code 3.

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

mod alive;

use quint_connector_core::PINNED_QUINT_VERSION;
use std::error::Error;
use std::io::Write;
use std::process::{Command, ExitCode, Stdio};

const TRACE: &str = r##"{"#meta": {"status": "ok"}, "states": [
  {"count": {"#bigint": "0"}, "mbt::actionTaken": "init", "mbt::nondetPicks": {}}
]}"##;

/// The parent of the child ends, but the child runs on and holds the stdout
/// of this process open.
fn spawn_orphan() -> Result<(), Box<dyn Error>> {
  Command::new(std::env::current_exe()?).arg("parent").status()?;
  Ok(())
}

fn main() -> Result<ExitCode, Box<dyn Error>> {
  let args: Vec<String> = std::env::args().skip(1).collect();
  let value = |key: &str| args.iter().skip_while(|arg| *arg != key).nth(1).map_or("", String::as_str);
  let dir = alive::directory()?;
  match args.first().map(String::as_str) {
    | Some("--version") => writeln!(std::io::stdout(), "{PINNED_QUINT_VERSION}")?,
    | Some("parent") => alive::spawn_child(&dir, Stdio::inherit())?,
    | Some("child") => alive::run_as_child(&dir)?,
    | _ => {
      let main = value("--main");
      if matches!(main, "hang" | "leave-child") {
        spawn_orphan()?;
      }
      if main == "hang" {
        std::fs::write(value("--out-itf").replace("{seq}", "0"), TRACE)?;
      }
      // Only now, so that a test that waits for the lock does not kill the
      // parent of the orphan while it ends. In a coverage build, that could
      // leave a half-written profile, which fails the report.
      let _alive = alive::lock(&dir, "alive-quint")?;
      match main {
        | "hang" => alive::hang(),
        | "leave-child" => {
          std::fs::write(value("--out-itf").replace("{seq}", "0"), TRACE)?;
        },
        | "read-spec" => {
          std::fs::read(args.iter().skip_while(|arg| *arg != "--main").nth(2).map_or("", String::as_str))?;
          std::fs::write(value("--out-itf").replace("{seq}", "0"), TRACE)?;
        },
        | "damage" => std::fs::write(value("--out-itf").replace("{seq}", "0"), "text")?,
        | "fail" => {
          eprintln!("a type error in the specification");
          return Ok(ExitCode::from(3));
        },
        | other => return Err(format!("unknown module {other:?}").into()),
      }
    },
  }
  Ok(ExitCode::SUCCESS)
}
