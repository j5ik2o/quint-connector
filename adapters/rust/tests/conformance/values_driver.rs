//! The driver for the suite `values`. The implementation uses plain Rust
//! types, so every value is read and written.

use quint_connector::{BigInt, Driver, DriverError, Picks, QuintValue, State};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
enum Shape {
  #[default]
  Empty,
  Circle(BigInt),
  Rect {
    width: BigInt,
    height: BigInt,
  },
}

#[derive(Default)]
pub struct ValuesDriver {
  number: BigInt,
  flag: bool,
  text: String,
  pair: (String, BigInt),
  members: BTreeSet<BigInt>,
  labels: BTreeMap<BigInt, String>,
  profile: (String, bool),
  shape: Shape,
  rows: Vec<Vec<BigInt>>,
}

impl ValuesDriver {
  pub fn new(picks: &Picks) -> Result<Self, DriverError> {
    Ok(ValuesDriver { number: int(picks.get("firstNumber")?)?, ..Self::default() })
  }

  /// The negative control: `init` ignores its pick.
  pub fn broken() -> Self {
    Self::default()
  }
}

fn int(value: &QuintValue) -> Result<BigInt, String> {
  value.as_int().cloned()
}

fn field<'a>(value: &'a QuintValue, name: &str) -> Result<&'a QuintValue, String> {
  value.field(name).ok_or_else(|| format!("{value} has no field {name}"))
}

fn shape(value: &QuintValue) -> Result<Shape, String> {
  match value.as_variant()? {
    | ("Empty", _) => Ok(Shape::Empty),
    | ("Circle", radius) => Ok(Shape::Circle(int(radius)?)),
    | ("Rect", sides) => Ok(Shape::Rect { width: int(field(sides, "width")?)?, height: int(field(sides, "height")?)? }),
    | (other, _) => Err(format!("unknown shape {other}")),
  }
}

fn row(value: &QuintValue) -> Result<Vec<BigInt>, String> {
  value.as_list()?.iter().map(int).collect()
}

impl Driver for ValuesDriver {
  fn step(&mut self, action: &str, picks: &Picks) -> Result<(), DriverError> {
    match action {
      | "SetNumber" => self.number = int(picks.get("newNumber")?)?,
      | "SetFlag" => self.flag = picks.get("newFlag")?.as_bool()?,
      | "SetText" => self.text = picks.get("newText")?.as_str()?.to_string(),
      | "SwapPair" => {
        let [first, second] = picks.get("newPair")?.as_tuple()? else {
          return Err("newPair is not a pair".into());
        };
        self.pair = (second.as_str()?.to_string(), int(first)?);
      },
      | "AddMembers" => {
        for member in picks.get("newMembers")?.as_set()? {
          self.members.insert(int(member)?);
        }
      },
      | "MergeLabels" => {
        for (key, label) in picks.get("newLabels")?.as_map()? {
          self.labels.insert(int(key)?, label.as_str()?.to_string());
        }
      },
      | "InvertProfile" => {
        let profile = picks.get("newProfile")?;
        self.profile = (field(profile, "name")?.as_str()?.to_string(), !field(profile, "active")?.as_bool()?);
      },
      | "RotateShape" => {
        self.shape = match shape(picks.get("newShape")?)? {
          | Shape::Rect { width, height } => Shape::Rect { width: height, height: width },
          | other => other,
        };
      },
      | "AppendRows" => {
        for new_row in picks.get("newRows")?.as_list()? {
          self.rows.push(row(new_row)?);
        }
      },
      | other => return Err(format!("no handler for the action {other}").into()),
    }
    Ok(())
  }

  fn project(&self) -> Result<State, DriverError> {
    let int = |n: &BigInt| QuintValue::from(n.clone());
    let string = |s: &String| QuintValue::from(s.as_str());
    let shape = match &self.shape {
      | Shape::Empty => QuintValue::unit_variant("Empty"),
      | Shape::Circle(radius) => QuintValue::variant("Circle", int(radius)),
      | Shape::Rect { width, height } => {
        QuintValue::variant("Rect", QuintValue::record([("width", int(width)), ("height", int(height))]))
      },
    };
    Ok(State::from([
      ("number", int(&self.number)),
      ("flag", self.flag.into()),
      ("text", string(&self.text)),
      ("pair", QuintValue::Tup(vec![string(&self.pair.0), int(&self.pair.1)])),
      ("members", QuintValue::Set(self.members.iter().map(int).collect())),
      ("labels", QuintValue::Map(self.labels.iter().map(|(k, v)| (int(k), string(v))).collect())),
      ("profile", QuintValue::record([("name", string(&self.profile.0)), ("active", self.profile.1.into())])),
      ("shape", shape),
      ("rows", QuintValue::List(self.rows.iter().map(|r| QuintValue::List(r.iter().map(int).collect())).collect())),
    ]))
  }
}
