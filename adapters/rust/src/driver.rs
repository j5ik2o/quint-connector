use crate::{Picks, QuintValue};
use std::{collections::BTreeMap, error::Error};

/// Why a driver could not do its work. `?` converts every error type and
/// `String` to it. The report shows its message.
pub type DriverError = Box<dyn Error>;

/// Connects one fresh implementation to the actions and the state of the
/// specification, for one trace. [`QuintReplay`](crate::QuintReplay) drops it
/// before the next trace starts.
///
/// Return an error, or panic, for anything that goes wrong. The replay then
/// fails with the message and the position. A rejection that the
/// specification describes is an answer to compare, not an error.
pub trait Driver {
  /// Executes one action. Return only when its effect is complete.
  ///
  /// `action` is one of the known actions of the [`DriverConfig`].
  ///
  /// # Errors
  ///
  /// Returns why the action cannot be executed. Return an error for an action
  /// without a handler too, because an ignored action can look correct.
  fn step(&mut self, action: &str, picks: &Picks) -> Result<(), DriverError>;

  /// The state of the implementation. It needs a value for each compared
  /// field of the [`DriverConfig`].
  ///
  /// # Errors
  ///
  /// Returns why the state cannot be read.
  fn project(&self) -> Result<State, DriverError>;
}

/// The comparison scope and the actions of a driver. A replay fails if one of
/// the lists is empty or has a name twice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriverConfig {
  pub(crate) compare_fields: Vec<String>,
  pub(crate) known_actions: Vec<String>,
}

impl DriverConfig {
  /// `compare_fields` are the state variables that must match after every
  /// step, in order. `known_actions` are the actions that [`Driver::step`]
  /// accepts, without `init`.
  pub fn new<F: Into<String>, A: Into<String>>(
    compare_fields: impl IntoIterator<Item = F>,
    known_actions: impl IntoIterator<Item = A>,
  ) -> Self {
    DriverConfig {
      compare_fields: compare_fields.into_iter().map(Into::into).collect(),
      known_actions: known_actions.into_iter().map(Into::into).collect(),
    }
  }
}

/// The state of an implementation: a value for each state variable.
///
/// ```
/// use quint_connector::{QuintValue, State};
///
/// let state = State::from([("count", QuintValue::from(3)), ("open", QuintValue::from(true))]);
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State(pub(crate) BTreeMap<String, QuintValue>);

impl<K: Into<String>, V: Into<QuintValue>, const N: usize> From<[(K, V); N]> for State {
  fn from(fields: [(K, V); N]) -> Self {
    fields.into_iter().collect()
  }
}

impl<K: Into<String>, V: Into<QuintValue>> FromIterator<(K, V)> for State {
  fn from_iter<I: IntoIterator<Item = (K, V)>>(fields: I) -> Self {
    State(fields.into_iter().map(|(name, value)| (name.into(), value.into())).collect())
  }
}
