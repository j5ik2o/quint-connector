use crate::ReplayFailure;
use quint_connector_core::domain::seed::seed_suffix;
use std::{error::Error, fmt};

/// The replay found a failure, or it could not take place.
///
/// The text is the one that the `quint-connector` program prints. `Debug`
/// writes the same text, because `unwrap` and a test that returns this error
/// show it.
#[derive(Clone, PartialEq, Eq)]
pub struct ReplayFailedError {
  message: String,
  failure: Option<Box<ReplayFailure>>,
  seed: Option<String>,
}

impl ReplayFailedError {
  pub(crate) fn not_run(message: String, seed: Option<String>) -> Self {
    ReplayFailedError { message, failure: None, seed }
  }

  pub(crate) fn failed(failure: ReplayFailure, seed: Option<String>) -> Self {
    let message = format!("{failure}{}", seed_suffix(seed.as_deref()));
    ReplayFailedError { message, failure: Some(Box::new(failure)), seed }
  }

  /// The report of the core, for a test that expects a failure. `None` when
  /// there was no replay, for example because a trace file is missing.
  pub fn failure(&self) -> Option<&ReplayFailure> {
    self.failure.as_deref()
  }

  /// The seed of the traces, when it is known.
  pub fn seed(&self) -> Option<&str> {
    self.seed.as_deref()
  }
}

impl fmt::Display for ReplayFailedError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(&self.message)
  }
}

impl fmt::Debug for ReplayFailedError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(self, f)
  }
}

impl Error for ReplayFailedError {}
