//! Driver of the `values` suite (`spec/conformance/README.md`) in a process
//! of its own. `--broken` is the negative control.

mod serve;
// The conformance test of the core replays the same driver in process.
#[path = "../../core/tests/conformance/values_driver.rs"]
mod values;

use quint_connector_core::Config;
use std::process::ExitCode;
use values::ValuesDriver;

fn main() -> ExitCode {
  let args: Vec<String> = std::env::args().skip(1).collect();
  let driver = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
    | [] => ValuesDriver::default(),
    | ["--broken"] => ValuesDriver::broken(),
    | _ => {
      eprintln!("usage: values_driver [--broken]");
      return ExitCode::from(2);
    },
  };
  let names = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
  let config = Config {
    compare_fields: names(&["number", "flag", "text", "pair", "members", "labels", "profile", "shape", "rows"]),
    known_actions: names(&[
      "SetNumber",
      "SetFlag",
      "SetText",
      "SwapPair",
      "AddMembers",
      "MergeLabels",
      "InvertProfile",
      "RotateShape",
      "AppendRows",
    ])
    .into_iter()
    .collect(),
  };
  serve::serve(driver, &config)
}
