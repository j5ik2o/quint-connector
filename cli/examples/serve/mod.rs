//! The driver side of `spec/sidecar-protocol.md`, for the example drivers.
//!
//! It serves any in-process [`Driver`]: it reads requests, calls the driver,
//! and writes the projected state. It never compares states.

use quint_connector_core::domain::itf::{decode_fields, encode_fields};
use quint_connector_core::domain::json::parse_json;
use quint_connector_core::{Config, Driver, QuintValue, State, Step};
use serde_json::{json, Value as Json};
use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::process::ExitCode;

/// Answer requests until `shutdown`. Only this function writes to stdout.
pub fn serve<D: Driver>(mut driver: D, config: &Config) -> ExitCode {
  let mut stdout = std::io::stdout().lock();
  for line in std::io::stdin().lock().lines() {
    let request = match line.map_err(|e| e.to_string()).and_then(|line| parse_json(&line)) {
      | Ok(request) => request,
      | Err(e) => json!({"op": format!("unreadable request: {e}")}),
    };
    let reply = answer(&mut driver, config, &request).unwrap_or_else(|error| json!({"ok": false, "error": error}));
    if let Err(e) = writeln!(stdout, "{reply}").and_then(|()| stdout.flush()) {
      eprintln!("cannot write the reply: {e}");
      return ExitCode::FAILURE;
    }
    if request["op"] == "shutdown" {
      return ExitCode::SUCCESS;
    }
  }
  eprintln!("stdin ended without shutdown");
  ExitCode::FAILURE
}

pub fn answer<D: Driver>(driver: &mut D, config: &Config, request: &Json) -> Result<Json, String> {
  match request["op"].as_str() {
    | Some("hello") => Ok(json!({
      "ok": true,
      "protocol_version": 1,
      "compare_fields": config.compare_fields,
      "known_actions": config.known_actions,
    })),
    | Some("init") => {
      driver.init(&picks(request)?)?;
      project(driver, config)
    },
    | Some("step") => {
      driver.step(&Step {
        index: request["step_index"].as_u64().ok_or("no step_index")? as usize,
        action: request["action"].as_str().ok_or("no action")?.to_string(),
        picks: picks(request)?,
        // The core never sends the specification state.
        expected_state: BTreeMap::new(),
      })?;
      project(driver, config)
    },
    | Some("shutdown") => Ok(json!({"ok": true})),
    | _ => Err(format!("unknown request {request}")),
  }
}

fn picks(request: &Json) -> Result<BTreeMap<String, QuintValue>, String> {
  decode_fields(request["picks"].as_object().ok_or("no picks")?).map_err(|e| e.to_string())
}

fn project<D: Driver>(driver: &D, config: &Config) -> Result<Json, String> {
  let state = D::State::from_driver(driver)?;
  let fields = config.compare_fields.iter().filter_map(|name| Some((name.clone(), state.field(name)?)));
  Ok(json!({"ok": true, "state": encode_fields(&fields.collect())}))
}
