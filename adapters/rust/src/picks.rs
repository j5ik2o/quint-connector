use crate::QuintValue;
use std::collections::BTreeMap;

/// The values that Quint picked for one state, by the name of the `nondet`
/// binding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picks(BTreeMap<String, Option<QuintValue>>);

impl Picks {
  pub(crate) fn new(picks: &BTreeMap<String, QuintValue>) -> Result<Self, String> {
    let unwrap = |(name, pick): (&String, &QuintValue)| match pick.as_option() {
      | Ok(value) => Ok((name.clone(), value)),
      | Err(reason) => Err(format!("the pick {name:?} is neither Some nor None: {reason}")),
    };
    picks.iter().map(unwrap).collect::<Result<_, _>>().map(Picks)
  }

  /// The value of a pick that the action needs.
  ///
  /// # Errors
  ///
  /// Returns a message when the pick is absent or `None`.
  pub fn get(&self, name: &str) -> Result<&QuintValue, String> {
    self.get_optional(name)?.ok_or_else(|| format!("the pick {name:?} is None, but the action needs it"))
  }

  /// The value of a pick that only some branches of the action use.
  /// `Ok(None)` means that Quint did not use the binding in this step.
  ///
  /// # Errors
  ///
  /// Returns a message when the pick is absent, because the name is then
  /// wrong.
  pub fn get_optional(&self, name: &str) -> Result<Option<&QuintValue>, String> {
    match self.0.get(name) {
      | Some(pick) => Ok(pick.as_ref()),
      | None => Err(format!("there is no pick {name:?}, the picks are {:?}", self.0.keys().collect::<Vec<_>>())),
    }
  }
}
