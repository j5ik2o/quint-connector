//! The driver side of `spec/sidecar-protocol.md`, for the example drivers.
//!
//! It serves any in-process [`Driver`]: it reads requests, calls the driver,
//! and writes the projected state. It never compares states.

use quint_connector_core::domain::itf::{decode_fields, encode_fields};
use quint_connector_core::domain::json::parse_json;
use quint_connector_core::{Config, Driver, QuintValue, State, Step};
use serde_json::{json, Map, Value as Json};
use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::process::ExitCode;

const PROTOCOL_VERSION: u64 = 1;

type Fields = Map<String, Json>;

/// Answer requests until `shutdown`. Only this function writes to stdout.
pub fn serve<D: Driver>(driver: D, config: Config) -> ExitCode {
  let mut session = Session::new(driver, config);
  let mut stdin = std::io::stdin().lock();
  let mut stdout = std::io::stdout().lock();
  while !session.is_shut_down() {
    let mut line = Vec::new();
    if let Err(e) = stdin.read_until(b'\n', &mut line) {
      eprintln!("cannot read a request: {e}");
      return ExitCode::FAILURE;
    }
    // A last line without `\n` is not a request.
    if line.pop() != Some(b'\n') {
      eprintln!("stdin ended without shutdown");
      return ExitCode::FAILURE;
    }
    let reply = session.answer(&line);
    if let Err(e) = writeln!(stdout, "{reply}").and_then(|()| stdout.flush()) {
      eprintln!("cannot write the reply: {e}");
      return ExitCode::FAILURE;
    }
  }
  ExitCode::SUCCESS
}

#[derive(PartialEq)]
enum Phase {
  /// No request was answered. Only `hello` can start the exchange.
  Start,
  /// The first request failed, or the core named another version. No trace
  /// can start in this process.
  NoHello,
  /// Only `init` can start a trace.
  NoTrace,
  /// The trace `last_trace` accepts only this step next.
  Trace {
    next_step: u64,
  },
  ShutDown,
}

/// The exchange of one process. It accepts the requests only in the order of
/// the protocol.
pub struct Session<D> {
  driver: D,
  config: Config,
  phase: Phase,
  /// The `trace_index` of the last `init`.
  last_trace: Option<u64>,
}

impl<D: Driver> Session<D> {
  pub fn new(driver: D, config: Config) -> Self {
    Session { driver, config, phase: Phase::Start, last_trace: None }
  }

  pub fn is_shut_down(&self) -> bool {
    self.phase == Phase::ShutDown
  }

  /// The reply to one request line. An error reply ends the trace.
  pub fn answer(&mut self, line: &[u8]) -> Json {
    self.handle(line).unwrap_or_else(|error| {
      // From here only `init` or `shutdown` can succeed, and `init` only
      // after a successful `hello`.
      match self.phase {
        | Phase::Start => self.phase = Phase::NoHello,
        | Phase::Trace { .. } => self.phase = Phase::NoTrace,
        | Phase::NoHello | Phase::NoTrace | Phase::ShutDown => {},
      }
      json!({"ok": false, "error": error})
    })
  }

  fn handle(&mut self, line: &[u8]) -> Result<Json, String> {
    let text = std::str::from_utf8(line).map_err(|e| e.to_string())?;
    let Json::Object(mut request) = parse_json(text)? else {
      return Err("a request must be a JSON object".to_string());
    };
    match take_string(&mut request, "op")?.as_str() {
      | "hello" => self.hello(request),
      | "init" => self.init(request),
      | "step" => self.step(request),
      | "shutdown" => {
        no_more(&request)?;
        self.phase = Phase::ShutDown;
        Ok(json!({"ok": true}))
      },
      | op => Err(format!("unknown op {op:?}")),
    }
  }

  fn hello(&mut self, mut request: Fields) -> Result<Json, String> {
    let version = take(&mut request, "protocol_version")?;
    if !(version.is_u64() || version.is_i64()) {
      return Err("\"protocol_version\" is not an integer".to_string());
    }
    let is_same_version = version == json!(PROTOCOL_VERSION);
    // Another version can have other keys.
    if is_same_version {
      no_more(&request)?;
    }
    if self.phase != Phase::Start {
      return Err("hello is not the first request".to_string());
    }
    self.phase = if is_same_version { Phase::NoTrace } else { Phase::NoHello };
    Ok(json!({
      "ok": true,
      "protocol_version": PROTOCOL_VERSION,
      "compare_fields": self.config.compare_fields,
      "known_actions": self.config.known_actions,
    }))
  }

  fn init(&mut self, mut request: Fields) -> Result<Json, String> {
    let trace_index = take_index(&mut request, "trace_index")?;
    let picks = take_picks(&mut request)?;
    no_more(&request)?;
    if !matches!(self.phase, Phase::NoTrace | Phase::Trace { .. }) {
      return Err("init before a successful hello".to_string());
    }
    // The first index that a process sees is not always 0.
    if let Some(last) = self.last_trace {
      if last.checked_add(1) != Some(trace_index) {
        return Err(format!("trace {trace_index} does not follow trace {last}"));
      }
    }
    self.last_trace = Some(trace_index);
    self.driver.init(&picks)?;
    self.phase = Phase::Trace { next_step: 1 };
    self.project()
  }

  fn step(&mut self, mut request: Fields) -> Result<Json, String> {
    let trace_index = take_index(&mut request, "trace_index")?;
    let step_index = take_index(&mut request, "step_index")?;
    let action = take_string(&mut request, "action")?;
    let picks = take_picks(&mut request)?;
    no_more(&request)?;
    let Phase::Trace { next_step } = self.phase else {
      return Err("step before a successful init".to_string());
    };
    if self.last_trace != Some(trace_index) || step_index != next_step {
      return Err(format!("step {step_index} of trace {trace_index} is out of order, expected step {next_step}"));
    }
    if !self.config.known_actions.contains(&action) {
      return Err(format!("unknown action {action:?}"));
    }
    let index = usize::try_from(step_index).map_err(|e| e.to_string())?;
    // The core never sends the specification state.
    self.driver.step(&Step { index, action, picks, expected_state: BTreeMap::new() })?;
    self.phase = Phase::Trace { next_step: next_step + 1 };
    self.project()
  }

  fn project(&self) -> Result<Json, String> {
    let state = D::State::from_driver(&self.driver)?;
    let fields = self.config.compare_fields.iter().filter_map(|name| Some((name.clone(), state.field(name)?)));
    let state = encode_fields(&fields.collect()).map_err(|e| e.0)?;
    Ok(json!({"ok": true, "state": state}))
  }
}

fn take(request: &mut Fields, key: &str) -> Result<Json, String> {
  request.remove(key).ok_or_else(|| format!("missing key {key:?}"))
}

fn no_more(request: &Fields) -> Result<(), String> {
  match request.keys().next() {
    | Some(key) => Err(format!("unknown key {key:?}")),
    | None => Ok(()),
  }
}

fn take_string(request: &mut Fields, key: &str) -> Result<String, String> {
  match take(request, key)? {
    | Json::String(text) => Ok(text),
    | _ => Err(format!("{key:?} is not a string")),
  }
}

fn take_index(request: &mut Fields, key: &str) -> Result<u64, String> {
  take(request, key)?.as_u64().ok_or_else(|| format!("{key:?} is not an integer from 0"))
}

fn take_picks(request: &mut Fields) -> Result<BTreeMap<String, QuintValue>, String> {
  let Json::Object(picks) = take(request, "picks")? else {
    return Err("\"picks\" is not an object".to_string());
  };
  let picks = decode_fields(&picks).map_err(|e| e.0)?;
  for (name, pick) in &picks {
    pick.as_option().map_err(|e| format!("pick {name}: {e}"))?;
  }
  Ok(picks)
}
