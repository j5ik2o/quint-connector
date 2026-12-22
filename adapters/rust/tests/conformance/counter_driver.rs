//! The driver for the suite `counter`.

use quint_connector::{BigInt, Driver, DriverError, Picks, State};

#[derive(Default)]
pub struct CounterDriver {
  count: BigInt,
  broken: bool,
}

impl CounterDriver {
  /// The negative control: `Increment` adds one too many.
  pub fn broken() -> Self {
    CounterDriver { broken: true, ..Self::default() }
  }
}

impl Driver for CounterDriver {
  fn step(&mut self, action: &str, picks: &Picks) -> Result<(), DriverError> {
    let amount = picks.get("amount")?.as_int()?;
    match action {
      | "Increment" => self.count += amount + i32::from(self.broken),
      | "Decrement" => self.count -= amount,
      | other => return Err(format!("no handler for the action {other}").into()),
    }
    Ok(())
  }

  fn project(&self) -> Result<State, DriverError> {
    Ok(State::from([("count", self.count.clone())]))
  }
}
