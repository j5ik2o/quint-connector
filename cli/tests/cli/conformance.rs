//! Both conformance suites (`spec/conformance/README.md`), through the CLI.

use crate::support::{example, quoted, replay_file, repository, Scratch};
use serde_json::{json, Value as Json};
use std::path::{Path, PathBuf};

struct Suite {
  dir: PathBuf,
  driver: String,
  /// The trace records of `expected.json`.
  traces: Vec<Json>,
}

fn suite(dir: &str, driver: &str) -> Suite {
  let dir = repository().join("spec/conformance").join(dir);
  let expected: Json = serde_json::from_str(&std::fs::read_to_string(dir.join("expected.json")).unwrap()).unwrap();
  let traces = expected["traces"].as_array().unwrap().clone();
  Suite { dir, driver: quoted(&example(driver)), traces }
}

fn suites() -> [Suite; 2] {
  [suite("", "counter_driver"), suite("values", "values_driver")]
}

impl Suite {
  fn files(&self) -> Vec<PathBuf> {
    self.traces.iter().map(|record| self.dir.join(record["file"].as_str().unwrap())).collect()
  }

  fn passing_report(&self) -> Json {
    let traces: Vec<Json> = (self.traces.iter().enumerate())
      .map(|(i, record)| json!({"trace_index": i, "steps_checked": record["correct"]["steps_checked"]}))
      .collect();
    json!({"outcome": "pass", "seed": "0x51ab", "traces": traces})
  }
}

#[test]
fn the_correct_drivers_pass_every_trace() {
  for suite in suites() {
    let files = suite.files();
    let one_by_one: Vec<&Path> = files.iter().map(PathBuf::as_path).collect();
    // The second run finds the same traces in the directory.
    for traces in [one_by_one, vec![suite.dir.as_path()]] {
      for options in [vec!["--seed", "0x51ab"], vec!["--seed", "0x51ab", "--restart-per-trace"]] {
        let scratch = Scratch::new();
        let output = replay_file(&scratch, &traces, &suite.driver, &options).finish();
        assert_eq!((output.code, output.report()), (Some(0), suite.passing_report()), "{}", output.stderr);
      }
    }
  }
}

#[test]
fn the_broken_drivers_fail_every_trace_as_recorded() {
  for suite in suites() {
    let driver = format!("{} --broken", suite.driver);
    for (file, record) in suite.files().iter().zip(&suite.traces) {
      let mut failure = record["broken"].clone();
      assert_eq!(failure.as_object_mut().unwrap().remove("outcome"), Some(json!("fail")));
      // Each file is a run of its own, so its position is always 0.
      failure["trace_index"] = json!(0);

      let scratch = Scratch::new();
      let output = replay_file(&scratch, &[file], &driver, &[]).finish();
      assert_eq!(output.report(), json!({"outcome": "fail", "failure": failure}), "{}", file.display());
      assert_eq!(output.code, Some(1), "{}", file.display());

      let number = |key: &str| failure[key]["#bigint"].as_str().unwrap().to_string();
      let text = format!(
        "FAILED: trace 0 step {} action {}: field {} diverged: expected {}, actual {}\n",
        failure["step_index"],
        failure["action"].as_str().unwrap(),
        failure["field"].as_str().unwrap(),
        number("expected"),
        number("actual"),
      );
      assert!(output.stderr.ends_with(&text), "{:?} does not end with {text:?}", output.stderr);
    }
  }
}
