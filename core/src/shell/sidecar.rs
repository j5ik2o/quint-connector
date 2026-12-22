//! Replay against a driver in another process (Imperative Shell).
//!
//! Implements the core side of `spec/sidecar-protocol.md`. The replay
//! decisions stay in [`crate::domain::replay`]: this module only carries
//! the calls of the [`Driver`] trait to the process and back.

mod command;
mod message;
mod process;

pub use command::DriverCommand;
pub use process::kill_drivers_on_signal;

use crate::domain::{
  itf::ItfTrace,
  replay::{replay_trace, Config, Driver, ReplayError, ReplayOutcome, State, Step},
  value::QuintValue,
};
use message::Hello;
use process::{Deadline, DriverProcess};
use serde_json::{Map, Value as Json};
use std::collections::BTreeMap;
use std::time::Duration;

/// How to run the driver process.
#[derive(Clone, Debug)]
pub struct SidecarOptions {
  /// The driver program and its arguments.
  pub command: DriverCommand,
  /// Limit for `hello`, and for each `init`.
  pub init_timeout: Duration,
  /// Limit for each `step`, and for `shutdown`.
  pub step_timeout: Duration,
  /// Start a new process for each trace.
  pub restart_per_trace: bool,
}

/// Why a run failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunFailure {
  /// The first failure of the run.
  pub error: ReplayError,
  /// What went wrong while the driver was stopped after `error`.
  pub cleanup: Option<String>,
}

impl From<ReplayError> for RunFailure {
  fn from(error: ReplayError) -> Self {
    RunFailure { error, cleanup: None }
  }
}

/// Replay `traces` in order, and stop at the first failure. No driver
/// process is left when this function returns.
///
/// # Errors
///
/// Returns the first failure of the replay or of the driver process. An
/// empty list of traces is a failure too.
pub fn replay_traces(traces: &[ItfTrace], options: &SidecarOptions) -> Result<Vec<ReplayOutcome>, RunFailure> {
  if traces.is_empty() {
    return Err(ReplayError::InvalidConfig("there is no trace to replay".to_string()).into());
  }
  let traces_per_process = if options.restart_per_trace { 1 } else { traces.len() };
  let mut outcomes = Vec::with_capacity(traces.len());
  for batch in traces.chunks(traces_per_process) {
    outcomes.extend(replay_in_one_process(batch, outcomes.len(), options)?);
  }
  Ok(outcomes)
}

fn replay_in_one_process(
  traces: &[ItfTrace],
  first_index: usize,
  options: &SidecarOptions,
) -> Result<Vec<ReplayOutcome>, RunFailure> {
  let mut session = Session::start(options)?;
  let replayed: Result<Vec<_>, _> = session.hello().and_then(|config| {
    let indexed = traces.iter().enumerate().map(|(i, trace)| (first_index + i, trace));
    indexed
      .map(|(trace_index, trace)| {
        let mut driver = SidecarDriver { session: &mut session, trace_index, state: BTreeMap::new() };
        replay_trace(trace, &mut driver, &config, trace_index)
      })
      .collect()
  });
  let passed = replayed.is_ok();
  match (replayed, session.shutdown(passed)) {
    | (Ok(outcomes), Ok(())) => Ok(outcomes),
    | (Ok(_), Err(reason)) => Err(outside_every_trace(reason).into()),
    | (Err(error), stopped) => Err(RunFailure { error, cleanup: stopped.err() }),
  }
}

fn outside_every_trace(reason: String) -> ReplayError {
  ReplayError::DriverError { position: None, reason }
}

/// The exchange with one driver process.
struct Session<'a> {
  options: &'a SidecarOptions,
  /// `None` after a failure that ends the exchange: the process was
  /// killed, and nothing more can be sent.
  process: Option<DriverProcess>,
}

impl<'a> Session<'a> {
  fn start(options: &'a SidecarOptions) -> Result<Self, ReplayError> {
    let process = DriverProcess::start(&options.command).map_err(outside_every_trace)?;
    Ok(Session { options, process: Some(process) })
  }

  /// Send one request and decode its reply. An `{"ok": false}` reply is an
  /// error that leaves the exchange intact. Any other failure ends it.
  fn request<T>(
    &mut self,
    request: &Json,
    deadline: &Deadline,
    decode: impl FnOnce(Map<String, Json>) -> Result<T, String>,
  ) -> Result<T, String> {
    let process = self.process.as_mut().ok_or("the driver is not running")?;
    let reply = process.exchange(request, deadline).and_then(|line| message::decode_reply(&line, decode));
    reply.unwrap_or_else(|broken| {
      self.process = None;
      Err(broken)
    })
  }

  fn hello(&mut self) -> Result<Config, ReplayError> {
    let deadline = Deadline::after(self.options.init_timeout);
    match self.request(&message::hello(), &deadline, message::decode_hello).map_err(outside_every_trace)? {
      | Hello::Accepted(config) => config.validate().map(|()| config),
      | Hello::OtherVersion(version) => {
        // This core does not know how to stop a driver of another version.
        self.process = None;
        Err(ReplayError::InvalidConfig(format!(
          "protocol version mismatch: the core speaks {}, but the driver speaks {version}",
          message::PROTOCOL_VERSION
        )))
      },
    }
  }

  /// `passed`: whether the replay passed before the shutdown.
  fn shutdown(mut self, passed: bool) -> Result<(), String> {
    if self.process.is_none() {
      return Ok(());
    }
    let deadline = Deadline::after(self.options.step_timeout);
    self.request(&message::shutdown(), &deadline, message::decode_shutdown)?;
    match self.process.take() {
      | Some(process) => process.finish(&deadline, passed),
      | None => Ok(()),
    }
  }
}

/// The driver process as the replay loop sees it, for one trace.
struct SidecarDriver<'s, 'a> {
  session: &'s mut Session<'a>,
  trace_index: usize,
  /// The state in the last reply.
  state: BTreeMap<String, QuintValue>,
}

#[derive(PartialEq)]
struct SidecarState(BTreeMap<String, QuintValue>);

impl Driver for SidecarDriver<'_, '_> {
  type State = SidecarState;

  fn init(&mut self, picks: &BTreeMap<String, QuintValue>) -> Result<(), String> {
    let deadline = Deadline::after(self.session.options.init_timeout);
    let request = message::init(self.trace_index, picks).map_err(|e| e.0)?;
    self.state = self.session.request(&request, &deadline, message::decode_state)?;
    Ok(())
  }

  fn step(&mut self, step: &Step) -> Result<(), String> {
    let deadline = Deadline::after(self.session.options.step_timeout);
    let request = message::step(self.trace_index, step).map_err(|e| e.0)?;
    self.state = self.session.request(&request, &deadline, message::decode_state)?;
    Ok(())
  }
}

impl State<SidecarDriver<'_, '_>> for SidecarState {
  fn from_driver(driver: &SidecarDriver<'_, '_>) -> Result<Self, String> {
    Ok(SidecarState(driver.state.clone()))
  }

  fn from_spec(value: &QuintValue) -> Result<Self, String> {
    match value {
      | QuintValue::Record(fields) => Ok(SidecarState(fields.clone())),
      | other => Err(format!("the specification state is not a record: {other}")),
    }
  }

  fn field(&self, name: &str) -> Option<QuintValue> {
    self.0.get(name).cloned()
  }
}
