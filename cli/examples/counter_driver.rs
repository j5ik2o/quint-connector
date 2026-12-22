//! The reference driver: the counter example in a process of its own.
//!
//! `--broken` is the negative control of `spec/conformance/README.md`.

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
