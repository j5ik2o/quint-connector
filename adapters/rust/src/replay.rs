use crate::{Driver, DriverConfig, DriverError, Picks, QuintValue, ReplayFailedError, ReplayFailure, ReplayOutcome};
use quint_connector_core::{
  domain::{
    replay::{self as core, replay_traces, Config, Project, ProjectedState},
    seed::validate_seed,
  },
  shell::{
    find_trace_files, kill_processes_on_signal, new_traces, read_traces, seed_of_new_run, GenerateTracesArgs,
    ReadTracesError,
  },
  ItfTrace,
};
use std::{
  any::Any,
  collections::BTreeMap,
  panic::{catch_unwind, AssertUnwindSafe},
  path::{Path, PathBuf},
};

type InitDriver<D> = Box<dyn Fn(&Picks) -> Result<D, DriverError>>;

/// Replays traces of a Quint specification against a [`Driver`].
///
/// The replay runs in the thread of the test, so a breakpoint in the driver
/// works, and `cargo test` captures its output. There is no time limit.
pub struct QuintReplay<D> {
  config: DriverConfig,
  init: InitDriver<D>,
  seed: Option<String>,
}

impl<D: Driver> QuintReplay<D> {
  /// `init` runs at the start of every trace, with the picks of state 0. It
  /// must create a new driver with a new implementation.
  pub fn new(config: DriverConfig, init: impl Fn(&Picks) -> Result<D, DriverError> + 'static) -> Self {
    QuintReplay { config, init: Box::new(init), seed: None }
  }

  /// Sets the seed, for example `0x51ab`. [`QuintReplay::run`] generates the
  /// traces from it. [`QuintReplay::replay_files`] only shows it in the
  /// report.
  #[must_use]
  pub fn seed(mut self, seed: impl Into<String>) -> Self {
    self.seed = Some(seed.into());
    self
  }

  /// Replays committed traces. This does not need Quint.
  ///
  /// `traces` are files, or directories with files that end in `.itf.json`.
  /// A relative path starts at the directory of your package, because
  /// `cargo test` runs the tests there.
  ///
  /// # Errors
  ///
  /// Returns the first failure of the replay, or why a trace cannot be read.
  /// No trace at all is a failure too.
  pub fn replay_files<P: AsRef<Path>>(
    &self,
    traces: impl IntoIterator<Item = P>,
  ) -> Result<ReplayPass, ReplayFailedError> {
    if let Some(seed) = &self.seed {
      validate_seed(seed).map_err(invalid_seed)?;
    }
    let paths: Vec<PathBuf> = traces.into_iter().map(|path| path.as_ref().to_path_buf()).collect();
    let traces = find_trace_files(&paths).map_err(ReadTracesError::File).and_then(|files| read_traces(&files));
    self.replay(traces, self.seed.clone())
  }

  /// Generates new traces with Quint, and replays them. This needs the
  /// [pinned version](https://github.com/j5ik2o/quint-connector/blob/main/QUINT_VERSION)
  /// of Quint.
  ///
  /// Without [`QuintReplay::seed`], the environment variable `QUINT_SEED`
  /// sets the seed. Otherwise it is a new one in every run. A failure always
  /// names it.
  ///
  /// On Unix, the first call installs a handler for SIGHUP, SIGINT, and
  /// SIGTERM. It kills Quint, removes the generated traces, and then ends the
  /// test process as the signal asks. An ignored SIGHUP stays ignored. On
  /// Windows, the handler does the same for Ctrl-C, Ctrl-Break, and the end of
  /// the console.
  ///
  /// # Errors
  ///
  /// Returns the first failure of the replay, or why there are no traces.
  pub fn run(&self, simulation: &Simulation) -> Result<ReplayPass, ReplayFailedError> {
    let seed = seed_of_new_run(self.seed.as_deref()).map_err(invalid_seed)?;
    kill_processes_on_signal()
      .map_err(|e| ReplayFailedError::not_run(format!("cannot handle signals: {e}"), Some(seed.clone())))?;
    let traces = new_traces(&GenerateTracesArgs {
      quint_bin: &simulation.quint,
      spec_path: &simulation.spec,
      main_module: &simulation.main,
      seed: &seed,
      max_samples: simulation.max_samples,
      max_steps: simulation.max_steps,
      n_traces: simulation.traces,
    });
    self.replay(traces, Some(seed))
  }

  fn replay(
    &self,
    traces: Result<Vec<ItfTrace>, ReadTracesError>,
    seed: Option<String>,
  ) -> Result<ReplayPass, ReplayFailedError> {
    let replayed = match traces {
      | Ok(traces) => self.replay_in_process(&traces),
      | Err(ReadTracesError::State(failure)) => Err(failure),
      | Err(ReadTracesError::File(e)) => return Err(ReplayFailedError::not_run(e.to_string(), seed)),
    };
    match replayed {
      | Ok(traces) => Ok(ReplayPass { traces, seed }),
      | Err(failure) => Err(ReplayFailedError::failed(failure, seed)),
    }
  }

  fn replay_in_process(&self, traces: &[ItfTrace]) -> Result<Vec<ReplayOutcome>, ReplayFailure> {
    let DriverConfig { compare_fields, known_actions } = self.config.clone();
    let config = Config::from_names(compare_fields, known_actions).map_err(ReplayFailure::InvalidConfig)?;
    let mut driver = CoreDriver { init: &self.init, driver: None };
    let replayed = replay_traces(traces, &mut driver, &config);
    // A panic here must not hide the first failure.
    let ended = driver.end_trace().map_err(|reason| ReplayFailure::DriverError { position: None, reason });
    replayed.and_then(|traces| ended.map(|()| traces))
  }
}

fn invalid_seed(reason: String) -> ReplayFailedError {
  ReplayFailedError::not_run(format!("invalid seed: {reason}"), None)
}

/// How Quint generates traces from a specification: by default ten traces of
/// at most ten steps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Simulation {
  spec: PathBuf,
  main: String,
  max_samples: u32,
  max_steps: u32,
  traces: u32,
  quint: String,
}

impl Simulation {
  /// `spec` is the `.qnt` file, and `main` is its module with `init` and
  /// `step`.
  pub fn new(spec: impl Into<PathBuf>, main: impl Into<String>) -> Self {
    Simulation {
      spec: spec.into(),
      main: main.into(),
      max_samples: 10,
      max_steps: 10,
      traces: 10,
      quint: "quint".to_string(),
    }
  }

  /// How many runs Quint tries. It must not be less than the number of
  /// traces.
  #[must_use]
  pub fn max_samples(mut self, count: u32) -> Self {
    self.max_samples = count;
    self
  }

  /// How many steps a trace has at most.
  #[must_use]
  pub fn max_steps(mut self, count: u32) -> Self {
    self.max_steps = count;
    self
  }

  /// How many traces Quint writes. All of them are replayed.
  #[must_use]
  pub fn traces(mut self, count: u32) -> Self {
    self.traces = count;
    self
  }

  /// The Quint program: a path, or a name on `PATH`. The default is `quint`.
  /// On Windows, a name without an extension also finds a `.cmd` file, such as
  /// the `quint.cmd` that npm installs.
  #[must_use]
  pub fn quint(mut self, program: impl Into<String>) -> Self {
    self.quint = program.into();
    self
  }
}

/// The report of a replay that passed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayPass {
  traces: Vec<ReplayOutcome>,
  seed: Option<String>,
}

impl ReplayPass {
  /// The replayed traces, in order. There is at least one.
  pub fn traces(&self) -> &[ReplayOutcome] {
    &self.traces
  }

  /// The seed of the traces, when it is known.
  pub fn seed(&self) -> Option<&str> {
    self.seed.as_deref()
  }
}

/// The driver as the core sees it. It holds the driver of the current trace.
struct CoreDriver<'a, D> {
  init: &'a InitDriver<D>,
  driver: Option<D>,
}

impl<D> CoreDriver<'_, D> {
  /// Drops the driver of the last trace, which can run code of the user.
  fn end_trace(&mut self) -> Result<(), String> {
    let driver = self.driver.take();
    guarded(|| {
      drop(driver);
      Ok(())
    })
  }
}

impl<D: Driver> core::Driver for CoreDriver<'_, D> {
  type State = ProjectedState;

  fn init(&mut self, picks: &BTreeMap<String, QuintValue>) -> Result<(), String> {
    // The previous implementation may hold what the new one needs, for
    // example a port.
    self.end_trace()?;
    let picks = Picks::new(picks)?;
    self.driver = Some(guarded(|| (self.init)(&picks))?);
    Ok(())
  }

  fn step(&mut self, step: &core::Step) -> Result<(), String> {
    let picks = Picks::new(&step.picks)?;
    let driver = self.driver.as_mut().ok_or(NO_DRIVER)?;
    guarded(|| driver.step(&step.action, &picks))
  }
}

impl<D: Driver> Project for CoreDriver<'_, D> {
  fn project(&self) -> Result<BTreeMap<String, QuintValue>, String> {
    let driver = self.driver.as_ref().ok_or(NO_DRIVER)?;
    guarded(|| driver.project()).map(|state| state.0)
  }
}

const NO_DRIVER: &str = "init did not create a driver";

/// Calls code of the user. A panic becomes an error, so that the report has
/// the position. The replay ends there, so nothing uses the driver again.
fn guarded<T>(call: impl FnOnce() -> Result<T, DriverError>) -> Result<T, String> {
  // The conversion of the error can run code of the user too.
  match catch_unwind(AssertUnwindSafe(|| call().map_err(|e| e.to_string()))) {
    | Ok(result) => result,
    | Err(panic) => Err(format!("panicked: {}", message_of(&*panic))),
  }
}

fn message_of(panic: &(dyn Any + Send)) -> &str {
  match (panic.downcast_ref::<String>(), panic.downcast_ref::<&str>()) {
    | (Some(message), _) => message,
    | (None, Some(message)) => message,
    | (None, None) => "the panic has no message",
  }
}
