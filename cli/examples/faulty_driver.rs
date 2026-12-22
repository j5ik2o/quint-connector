//! A correct counter driver, except at one request. The CLI tests use it to
//! show that every fault fails the run.
//!
//! ```text
//! faulty_driver [<request> <fault> [<text>]]
//! ```
//!
//! `<request>` is `hello`, `init:<trace>`, `step:<trace>:<step>`, or
//! `shutdown`. `FAULTY_DRIVER_DIR` names a directory in which the driver
//! leaves traces of what it did:
//!
//! - `starts` has one line for each time that the driver started;
//! - `requests` has one line for each request that the driver read;
//! - `alive-*` is locked by one process as long as that process lives.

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
#[expect(dead_code, reason = "this driver has a request loop of its own")]
mod serve;

use counter_example::CounterDriver;
use quint_connector_core::domain::json::parse_json;
use serde_json::Value as Json;
use std::error::Error;
use std::fs::OpenOptions;
use std::io::{self, BufRead, Write};
use std::process::{exit, Stdio};

fn request_name(request: &Json) -> Option<String> {
  let op = request["op"].as_str()?;
  Some(match op {
    | "init" => format!("init:{}", request["trace_index"]),
    | "step" => format!("step:{}:{}", request["trace_index"], request["step_index"]),
    | _ => op.to_string(),
  })
}

fn main() {
  // Only the requested fault may end this driver in another way.
  if let Err(e) = run() {
    panic!("the faulty driver itself failed: {e}");
  }
}

fn run() -> Result<(), Box<dyn Error>> {
  let dir = alive::directory()?;
  let args: Vec<String> = std::env::args().skip(1).collect();
  if args == ["child"] {
    alive::run_as_child(&dir)?;
  }
  let _alive = alive::lock(&dir, "alive-driver")?;
  let arg = |i: usize| args.get(i).map_or("", String::as_str);
  let (at, fault, text) = (arg(0), arg(1), arg(2));

  let append = |name: &str| OpenOptions::new().create(true).append(true).open(dir.join(name));
  writeln!(append("starts")?, "start")?;
  let mut log = append("requests")?;
  let mut stdout = io::stdout();
  let mut write = |text: &str| {
    stdout.write_all(text.as_bytes())?;
    stdout.flush()
  };
  let mut session = serve::Session::new(CounterDriver::new(), CounterDriver::config());
  let mut is_killed_at_shutdown = false;
  for line in io::stdin().lock().lines() {
    let line = line?;
    let request = parse_json(&line)?;
    let name = request_name(&request).ok_or("a request without op")?;
    writeln!(log, "{name}")?;
    let reply = format!("{}\n", session.answer(line.as_bytes()));
    let fault = if name == at { fault } else { "" };
    // The core gets a wrong answer to `shutdown`: this one, or the extra line.
    is_killed_at_shutdown |= fault == "extra" || (fault == "reply" && name == "shutdown");
    match fault {
      | "" => write(&reply)?,
      | "reply" => write(&format!("{text}\n"))?,
      | "unterminated" => {
        write(text)?;
        exit(0);
      },
      | "extra" => write(&format!("{reply}{text}\n"))?,
      | "crlf" => write(&reply.replace('\n', "\r\n"))?,
      | "endless-line" => loop {
        write(&"x".repeat(1 << 20))?;
      },
      | "exit" => exit(text.parse()?),
      | "exit-after-reply" => {
        write(&reply)?;
        exit(text.parse()?);
      },
      | "hang" => alive::hang(),
      | "hang-after-reply" => {
        write(&reply)?;
        alive::hang();
      },
      | "child" => {
        alive::spawn_child(&dir, Stdio::inherit())?;
        write(&reply)?;
      },
      | "quiet-child" => {
        alive::spawn_child(&dir, Stdio::null())?;
        write(&reply)?;
      },
      | "child-then-hang" => {
        alive::spawn_child(&dir, Stdio::inherit())?;
        alive::hang();
      },
      | "child-then-exit" => {
        alive::spawn_child(&dir, Stdio::inherit())?;
        exit(3);
      },
      | "stderr" => {
        eprint!("{}", "a line of a very long log\n".repeat(100_000));
        write(&reply)?;
      },
      | other => panic!("unknown fault {other}"),
    }
    if name == "shutdown" {
      if is_killed_at_shutdown {
        // An exit here would race with the kill. In a coverage build, the kill
        // could then leave a half-written profile, which fails the report.
        alive::hang();
      }
      exit(0);
    }
  }
  exit(1);
}
