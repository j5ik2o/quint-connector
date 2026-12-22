//! The reference driver: the counter example in a process of its own.
//!
//! `--broken` is the negative control of `spec/conformance/README.md`.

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

mod serve;

use counter_example::CounterDriver;
use std::process::ExitCode;

fn main() -> ExitCode {
  let args: Vec<String> = std::env::args().skip(1).collect();
  let driver = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
    | [] => CounterDriver::new(),
    | ["--broken"] => CounterDriver::faulty(),
    | _ => {
      eprintln!("usage: counter_driver [--broken]");
      return ExitCode::from(2);
    },
  };
  serve::serve(driver, &CounterDriver::config())
}
