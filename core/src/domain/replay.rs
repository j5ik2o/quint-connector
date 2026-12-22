//! One-trace replay (Functional Core, pure).
//!
//! Implements `spec/replay-protocol.md` §3. The replay loop is a pure
//! function of the trace, the driver, and the config: it performs no
//! I/O, reads no files, spawns no processes, and consults no clock.
//! The only effects are the driver's own calls, which the driver
//! (Imperative Shell side) is responsible for keeping synchronous
//! and deterministic.

use super::itf::{ItfTrace, TraceError};
use super::value::QuintValue;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// The comparison scope and the known actions for one replay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
  /// State field names to compare, in order. Must be non-empty:
  /// an empty scope would make every replay vacuously pass.
  pub compare_fields: Vec<String>,
  /// Action names the driver knows. An action outside this set is
  /// an unknown action, never a skipped step.
  pub known_actions: BTreeSet<String>,
}

impl Config {
  /// Build a config from the names that a driver declares. A repeated name
  /// is an error, because it is probably a typing error for a field or an
  /// action that is then missing. [`Config::validate`] checks the rest.
  ///
  /// # Errors
  ///
  /// Returns a message that holds the repeated name.
  pub fn from_names(compare_fields: Vec<String>, known_actions: Vec<String>) -> Result<Self, String> {
    for (key, names) in [("compare_fields", &compare_fields), ("known_actions", &known_actions)] {
      if let Some((_, name)) = names.iter().enumerate().find(|(i, name)| names[..*i].contains(name)) {
        return Err(format!("{key:?} holds {name:?} twice"));
      }
    }
    Ok(Config { compare_fields, known_actions: known_actions.into_iter().collect() })
  }

  /// Validate the config. Returns an error for an empty comparison
  /// scope or an empty action table.
  ///
  /// # Errors
  ///
  /// Returns [`ReplayError::InvalidConfig`] for an empty comparison scope or
  /// an empty action table.
  pub fn validate(&self) -> Result<(), ReplayError> {
    if self.compare_fields.is_empty() {
      return Err(ReplayError::InvalidConfig(
        "comparison scope is empty; an empty scope would make every replay vacuously pass".to_string(),
      ));
    }
    if self.known_actions.is_empty() {
      return Err(ReplayError::InvalidConfig("known action table is empty".to_string()));
    }
    Ok(())
  }
}

/// One step of a trace, as handed to the driver.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
  /// Step index in the trace (1-based for steps after the initial
  /// state; the initial state is step 0 and is not a `Step`).
  pub index: usize,
  /// The action name (`mbt::actionTaken` of the state after the step).
  pub action: String,
  /// The nondet picks for this step: binding name -> `Some(v)` / `None`.
  pub picks: BTreeMap<String, QuintValue>,
  /// The specification state after the step.
  pub expected_state: BTreeMap<String, QuintValue>,
}

/// The first divergence of a failed replay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Divergence {
  /// Which trace in the run failed (0-based).
  pub trace_index: usize,
  /// Index of the first divergent step.
  pub step_index: usize,
  /// The action at that step.
  pub action: String,
  /// The first field whose values diverged.
  pub field: String,
  /// The specification's value for that field.
  pub expected: QuintValue,
  /// The implementation's value for that field.
  pub actual: QuintValue,
}

impl fmt::Display for Divergence {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(
      f,
      "trace {} step {} action {}: field {} diverged: expected {}, actual {}",
      self.trace_index, self.step_index, self.action, self.field, self.expected, self.actual
    )
  }
}

/// Which side of a comparison lacks a field of the comparison scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissingFrom {
  /// Only the specification state lacks the field.
  Specification,
  /// Only the implementation state lacks the field.
  Implementation,
  /// Both states lack the field.
  Both,
}

impl fmt::Display for MissingFrom {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      | MissingFrom::Specification => "the specification state",
      | MissingFrom::Implementation => "the implementation state",
      | MissingFrom::Both => "both states",
    })
  }
}

/// The state of a trace at which a replay failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Position {
  /// Which trace in the run (0-based).
  pub trace_index: usize,
  /// Which state of the trace. State 0 is the initial state.
  pub step_index: usize,
  /// The action of that state.
  pub action: String,
}

impl fmt::Display for Position {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "trace {} step {} action {}", self.trace_index, self.step_index, self.action)
  }
}

/// Why a replay failed. Every variant is a failure, never a silent
/// success.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReplayError {
  /// The trace has zero states.
  EmptyTrace {
    /// Which trace in the run failed (0-based).
    trace_index: usize,
  },
  /// The config is invalid (e.g. an empty comparison scope).
  InvalidConfig(String),
  /// A state of the trace cannot be read.
  UnreadableStep {
    /// Which trace in the run failed (0-based).
    trace_index: usize,
    /// Index of the unreadable step.
    step_index: usize,
    /// The action of the step, when known.
    action: Option<String>,
    /// Why the step is unreadable.
    reason: String,
  },
  /// A step names an action the driver does not know.
  UnknownAction {
    /// Which trace in the run failed (0-based).
    trace_index: usize,
    /// Index of the step with the unknown action.
    step_index: usize,
    /// The action that the driver does not know.
    action: String,
  },
  /// The driver failed.
  DriverError {
    /// The state that failed. `None` when the failure belongs to no state,
    /// for example when a driver process does not start.
    position: Option<Position>,
    /// The error that the driver reported.
    reason: String,
  },
  /// A field of the comparison scope is missing, so it cannot be
  /// compared. Missing from both sides is a failure too, never a match.
  MissingField {
    /// Which trace in the run failed (0-based).
    trace_index: usize,
    /// Index of the step whose states lack the field.
    step_index: usize,
    /// The action at that step.
    action: String,
    /// The missing field.
    field: String,
    /// Which side lacks the field.
    missing_from: MissingFrom,
  },
  /// The implementation state diverged from the specification state.
  /// Boxed: the payload holds two arbitrary-precision values, so
  /// the unboxed variant would make every `Result<_, ReplayError>`
  /// large (see `clippy::result_large_err`).
  Divergence(Box<Divergence>),
}

impl fmt::Display for ReplayError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      | ReplayError::EmptyTrace { trace_index } => write!(f, "trace {trace_index} has zero states"),
      | ReplayError::InvalidConfig(reason) => write!(f, "invalid config: {reason}"),
      | ReplayError::UnreadableStep { trace_index, step_index, action, reason } => {
        write!(f, "trace {trace_index} step {step_index}")?;
        if let Some(action) = action {
          write!(f, " action {action}")?;
        }
        write!(f, " is unreadable: {reason}")
      },
      | ReplayError::UnknownAction { trace_index, step_index, action } => {
        write!(f, "trace {trace_index} step {step_index}: unknown action {action:?}")
      },
      | ReplayError::DriverError { position: Some(position), reason } => {
        write!(f, "{position}: driver error: {reason}")
      },
      | ReplayError::DriverError { position: None, reason } => write!(f, "driver error: {reason}"),
      | ReplayError::MissingField { trace_index, step_index, action, field, missing_from } => {
        write!(f, "trace {trace_index} step {step_index} action {action}: field {field} is missing from {missing_from}")
      },
      | ReplayError::Divergence(d) => write!(f, "{d}"),
    }
  }
}

impl std::error::Error for ReplayError {}

impl ReplayError {
  /// The failure for a trace that could not be parsed. A document that is
  /// not a trace has no state to report, so it stays an error of its own.
  ///
  /// # Errors
  ///
  /// Returns `error` itself when it belongs to the document, not to a state.
  pub fn from_trace_error(trace_index: usize, error: TraceError) -> Result<Self, TraceError> {
    match error {
      | TraceError::State { step_index, action, reason } => {
        Ok(ReplayError::UnreadableStep { trace_index, step_index, action, reason: reason.0 })
      },
      | document => Err(document),
    }
  }

  pub(crate) fn no_trace() -> Self {
    ReplayError::InvalidConfig("there is no trace to replay".to_string())
  }

  fn driver(trace_index: usize, step_index: usize, action: &str, reason: String) -> Self {
    ReplayError::DriverError {
      position: Some(Position { trace_index, step_index, action: action.to_string() }),
      reason,
    }
  }
}

/// The successful result of replaying one trace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayOutcome {
  /// Which trace was replayed (0-based).
  pub trace_index: usize,
  /// How many steps were checked (states minus the initial state).
  pub steps_checked: usize,
}

/// The observable state of an implementation, as the driver projects
/// it. `State` is a typed view of the implementation state that can
/// be built from the driver and from the specification, and compared
/// field by field.
pub trait State<D>: Sized + PartialEq {
  /// Build the state from the driver (the implementation side).
  ///
  /// # Errors
  ///
  /// Returns the reason when the implementation state cannot be projected.
  fn from_driver(driver: &D) -> Result<Self, String>;
  /// Build the state from the specification side: `value` is the
  /// decoded specification state record for one step.
  ///
  /// # Errors
  ///
  /// Returns the reason when `value` does not have the expected shape.
  fn from_spec(value: &QuintValue) -> Result<Self, String>;
  /// The value of one compared field. `None` means that this state
  /// has no such field, which fails the replay.
  fn field(&self, name: &str) -> Option<QuintValue>;
}

/// A driver that projects its state as named Quint values. With
/// [`ProjectedState`] as [`Driver::State`], it needs no typed view.
pub trait Project {
  /// The state of the implementation, by field name.
  ///
  /// # Errors
  ///
  /// Returns the reason when the implementation state cannot be projected.
  fn project(&self) -> Result<BTreeMap<String, QuintValue>, String>;
}

/// The state of a [`Project`] driver, or of the specification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectedState(BTreeMap<String, QuintValue>);

impl<D: Project> State<D> for ProjectedState {
  fn from_driver(driver: &D) -> Result<Self, String> {
    driver.project().map(ProjectedState)
  }

  fn from_spec(value: &QuintValue) -> Result<Self, String> {
    value.as_record().map(|fields| ProjectedState(fields.clone()))
  }

  fn field(&self, name: &str) -> Option<QuintValue> {
    self.0.get(name).cloned()
  }
}

/// A driver: the language-specific code that executes Quint actions
/// on a real implementation.
pub trait Driver: Sized {
  /// The driver's observable state type.
  type State: State<Self>;

  /// Initialise the implementation (the trace's initial state).
  /// `picks` are the nondet picks of state 0, in the same shape as
  /// [`Step::picks`]: a binding `init` did not use is `None`.
  ///
  /// # Errors
  ///
  /// Returns the reason when the implementation cannot be initialised.
  fn init(&mut self, picks: &BTreeMap<String, QuintValue>) -> Result<(), String>;
  /// Execute one step: the action named in `step.action`, with the
  /// nondet picks in `step.picks`.
  ///
  /// # Errors
  ///
  /// Returns the reason when the step cannot be executed. A rejection that
  /// the specification models is an answer to compare, not an error.
  fn step(&mut self, step: &Step) -> Result<(), String>;
}

/// Compare one actual state against one expected state, restricted to
/// the comparison scope, in scope order. Fails at the first field that
/// diverges or is missing. Pure: no I/O, no driver calls.
///
/// # Errors
///
/// Returns [`ReplayError::Divergence`] when a field has two different
/// values, and [`ReplayError::MissingField`] when a side lacks it.
pub fn compare_states<D, S>(
  trace_index: usize,
  step_index: usize,
  action: &str,
  actual: &S,
  expected: &S,
  config: &Config,
) -> Result<(), ReplayError>
where
  S: State<D>,
{
  for field in &config.compare_fields {
    let missing_from = match (expected.field(field), actual.field(field)) {
      | (Some(expected), Some(actual)) if expected == actual => continue,
      | (Some(expected), Some(actual)) => {
        return Err(ReplayError::Divergence(Box::new(Divergence {
          trace_index,
          step_index,
          action: action.to_string(),
          field: field.clone(),
          expected,
          actual,
        })));
      },
      | (None, Some(_)) => MissingFrom::Specification,
      | (Some(_), None) => MissingFrom::Implementation,
      | (None, None) => MissingFrom::Both,
    };
    return Err(ReplayError::MissingField {
      trace_index,
      step_index,
      action: action.to_string(),
      field: field.clone(),
      missing_from,
    });
  }
  Ok(())
}

/// Project both sides of one step and compare them.
///
/// A typed `from_spec` can reject a state that lacks a scope field
/// before [`compare_states`] sees it. That is still a missing field, not
/// an unreadable step.
fn check_state<D: Driver>(
  trace_index: usize,
  step_index: usize,
  action: &str,
  spec_state: &BTreeMap<String, QuintValue>,
  driver: &D,
  config: &Config,
) -> Result<(), ReplayError> {
  let actual =
    D::State::from_driver(driver).map_err(|reason| ReplayError::driver(trace_index, step_index, action, reason))?;
  let expected = D::State::from_spec(&QuintValue::Record(spec_state.clone())).map_err(|reason| {
    match config.compare_fields.iter().find(|field| !spec_state.contains_key(*field)) {
      | Some(field) => ReplayError::MissingField {
        trace_index,
        step_index,
        action: action.to_string(),
        field: field.clone(),
        missing_from: if actual.field(field).is_some() { MissingFrom::Specification } else { MissingFrom::Both },
      },
      | None => ReplayError::UnreadableStep { trace_index, step_index, action: Some(action.to_string()), reason },
    }
  })?;
  compare_states(trace_index, step_index, action, &actual, &expected, config)
}

/// Build the [`Step`]s of a trace (states 1..n) without running any
/// driver. Fails closed on an unreadable step.
///
/// # Errors
///
/// Returns [`ReplayError::UnreadableStep`] when a step has no action.
pub fn steps_of(trace: &ItfTrace, trace_index: usize) -> Result<Vec<Step>, ReplayError> {
  let mut steps = Vec::with_capacity(trace.states.len().saturating_sub(1));
  for (i, state) in trace.states.iter().enumerate().skip(1) {
    if state.action.is_empty() {
      return Err(ReplayError::UnreadableStep {
        trace_index,
        step_index: i,
        action: None,
        reason: "mbt::actionTaken is empty".to_string(),
      });
    }
    steps.push(Step {
      index: i,
      action: state.action.clone(),
      picks: state.picks.clone(),
      expected_state: state.state.clone(),
    });
  }
  Ok(steps)
}

/// Replay one trace against a driver, following
/// `spec/replay-protocol.md` §3. Pure apart from the driver's own
/// calls: no I/O, no files, no processes, no clock.
///
/// Success requires every state to decode (done by [`super::itf`]
/// before this call), every step to dispatch, every scope field to be
/// present on both sides, and no step to diverge.
/// The first failure stops the replay and is reported; later
/// steps are not checked.
///
/// # Errors
///
/// Returns the first failure: an invalid config, an empty trace, an
/// unreadable step, an unknown action, a driver error, a missing field, or
/// a divergence.
pub fn replay_trace<D>(
  trace: &ItfTrace,
  driver: &mut D,
  config: &Config,
  trace_index: usize,
) -> Result<ReplayOutcome, ReplayError>
where
  D: Driver,
{
  config.validate()?;
  if trace.states.is_empty() {
    return Err(ReplayError::EmptyTrace { trace_index });
  }
  let initial = &trace.states[0];
  if initial.action != "init" {
    return Err(ReplayError::UnreadableStep {
      trace_index,
      step_index: 0,
      action: Some(initial.action.clone()),
      reason: format!("initial state action must be \"init\", got {:?}", initial.action),
    });
  }
  driver.init(&initial.picks).map_err(|reason| ReplayError::driver(trace_index, 0, "init", reason))?;
  check_state(trace_index, 0, "init", &initial.state, driver, config)?;

  let steps = steps_of(trace, trace_index)?;
  for step in &steps {
    if !config.known_actions.contains(&step.action) {
      return Err(ReplayError::UnknownAction { trace_index, step_index: step.index, action: step.action.clone() });
    }
    driver.step(step).map_err(|reason| ReplayError::driver(trace_index, step.index, &step.action, reason))?;
    check_state(trace_index, step.index, &step.action, &step.expected_state, driver, config)?;
  }

  Ok(ReplayOutcome { trace_index, steps_checked: steps.len() })
}

/// Replay `traces` in order against one driver in this process, and stop at
/// the first failure. The position in `traces` is the `trace_index`.
///
/// # Errors
///
/// Returns the first failure of [`replay_trace`]. An empty list of traces is
/// a failure too.
pub fn replay_traces<D: Driver>(
  traces: &[ItfTrace],
  driver: &mut D,
  config: &Config,
) -> Result<Vec<ReplayOutcome>, ReplayError> {
  if traces.is_empty() {
    return Err(ReplayError::no_trace());
  }
  traces.iter().enumerate().map(|(trace_index, trace)| replay_trace(trace, driver, config, trace_index)).collect()
}
