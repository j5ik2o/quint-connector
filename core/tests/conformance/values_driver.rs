//! Driver for `spec/conformance/values/values.qnt`. The implementation
//! state uses plain Rust types, so every value is decoded and encoded.

use num_bigint::BigInt;
use quint_connector_core::{Driver, QuintValue, State, Step};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq)]
enum Shape {
  #[default]
  Empty,
  Circle(BigInt),
  Rect {
    width: BigInt,
    height: BigInt,
  },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Values {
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

#[derive(Default)]
pub struct ValuesDriver {
  values: Values,
  broken: bool,
}

impl ValuesDriver {
  /// The negative control: `init` ignores its nondet pick.
  pub fn broken() -> Self {
    Self { broken: true, ..Self::default() }
  }
}

fn mismatch<T>(wanted: &str, got: &QuintValue) -> Result<T, String> {
  Err(format!("expected {wanted}, got {got}"))
}

fn int(value: &QuintValue) -> Result<BigInt, String> {
  value.as_int().cloned()
}

fn boolean(value: &QuintValue) -> Result<bool, String> {
  match value {
    | QuintValue::Bool(b) => Ok(*b),
    | other => mismatch("a boolean", other),
  }
}

fn string(value: &QuintValue) -> Result<String, String> {
  match value {
    | QuintValue::Str(s) => Ok(s.clone()),
    | other => mismatch("a string", other),
  }
}

fn field<'a>(value: &'a QuintValue, name: &str) -> Result<&'a QuintValue, String> {
  value.field(name).ok_or_else(|| format!("{value} has no field {name}"))
}

fn pair(value: &QuintValue) -> Result<(&QuintValue, &QuintValue), String> {
  match value {
    | QuintValue::Tup(items) if items.len() == 2 => Ok((&items[0], &items[1])),
    | other => mismatch("a pair", other),
  }
}

fn members(value: &QuintValue) -> Result<BTreeSet<BigInt>, String> {
  match value {
    | QuintValue::Set(items) => items.iter().map(int).collect(),
    | other => mismatch("a set", other),
  }
}

fn labels(value: &QuintValue) -> Result<BTreeMap<BigInt, String>, String> {
  match value {
    | QuintValue::Map(entries) => entries.iter().map(|(k, v)| Ok((int(k)?, string(v)?))).collect(),
    | other => mismatch("a map", other),
  }
}

fn list<T>(value: &QuintValue, item: impl Fn(&QuintValue) -> Result<T, String>) -> Result<Vec<T>, String> {
  match value {
    | QuintValue::List(items) => items.iter().map(item).collect(),
    | other => mismatch("a list", other),
  }
}

fn rows(value: &QuintValue) -> Result<Vec<Vec<BigInt>>, String> {
  list(value, |row| list(row, int))
}

fn profile(value: &QuintValue) -> Result<(String, bool), String> {
  Ok((string(field(value, "name")?)?, boolean(field(value, "active")?)?))
}

fn shape(value: &QuintValue) -> Result<Shape, String> {
  match value {
    | QuintValue::Variant { tag, value } => match tag.as_str() {
      | "Empty" => Ok(Shape::Empty),
      | "Circle" => Ok(Shape::Circle(int(value)?)),
      | "Rect" => Ok(Shape::Rect { width: int(field(value, "width")?)?, height: int(field(value, "height")?)? }),
      | other => Err(format!("unknown shape {other}")),
    },
    | other => mismatch("a shape", other),
  }
}

fn pick(picks: &BTreeMap<String, QuintValue>, name: &str) -> Result<QuintValue, String> {
  picks
    .get(name)
    .ok_or_else(|| format!("no pick named {name}"))?
    .as_option()?
    .ok_or_else(|| format!("pick {name} is None"))
}

fn record<const N: usize>(fields: [(&str, QuintValue); N]) -> QuintValue {
  QuintValue::Record(fields.into_iter().map(|(name, value)| (name.to_string(), value)).collect())
}

impl State<ValuesDriver> for Values {
  fn from_driver(driver: &ValuesDriver) -> Result<Self, String> {
    Ok(driver.values.clone())
  }

  fn from_spec(value: &QuintValue) -> Result<Self, String> {
    let (first, second) = pair(field(value, "pair")?)?;
    Ok(Values {
      number: int(field(value, "number")?)?,
      flag: boolean(field(value, "flag")?)?,
      text: string(field(value, "text")?)?,
      pair: (string(first)?, int(second)?),
      members: members(field(value, "members")?)?,
      labels: labels(field(value, "labels")?)?,
      profile: profile(field(value, "profile")?)?,
      shape: shape(field(value, "shape")?)?,
      rows: rows(field(value, "rows")?)?,
    })
  }

  fn field(&self, name: &str) -> Option<QuintValue> {
    let int = |n: &BigInt| QuintValue::Int(n.clone());
    let string = |s: &String| QuintValue::Str(s.clone());
    Some(match name {
      | "number" => int(&self.number),
      | "flag" => QuintValue::Bool(self.flag),
      | "text" => string(&self.text),
      | "pair" => QuintValue::Tup(vec![string(&self.pair.0), int(&self.pair.1)]),
      | "members" => QuintValue::Set(self.members.iter().map(int).collect()),
      | "labels" => QuintValue::Map(self.labels.iter().map(|(k, v)| (int(k), string(v))).collect()),
      | "profile" => record([("name", string(&self.profile.0)), ("active", QuintValue::Bool(self.profile.1))]),
      | "shape" => {
        let (tag, value) = match &self.shape {
          | Shape::Empty => ("Empty", QuintValue::Tup(vec![])),
          | Shape::Circle(radius) => ("Circle", int(radius)),
          | Shape::Rect { width, height } => ("Rect", record([("width", int(width)), ("height", int(height))])),
        };
        QuintValue::Variant { tag: tag.to_string(), value: Box::new(value) }
      },
      | "rows" => {
        QuintValue::List(self.rows.iter().map(|row| QuintValue::List(row.iter().map(int).collect())).collect())
      },
      | _ => return None,
    })
  }
}

impl Driver for ValuesDriver {
  type State = Values;

  fn init(&mut self, picks: &BTreeMap<String, QuintValue>) -> Result<(), String> {
    self.values = Values::default();
    if !self.broken {
      self.values.number = int(&pick(picks, "firstNumber")?)?;
    }
    Ok(())
  }

  fn step(&mut self, step: &Step) -> Result<(), String> {
    let values = &mut self.values;
    let pick = |name| pick(&step.picks, name);
    match step.action.as_str() {
      | "SetNumber" => values.number = int(&pick("newNumber")?)?,
      | "SetFlag" => values.flag = boolean(&pick("newFlag")?)?,
      | "SetText" => values.text = string(&pick("newText")?)?,
      | "SwapPair" => {
        let new_pair = pick("newPair")?;
        let (first, second) = pair(&new_pair)?;
        values.pair = (string(second)?, int(first)?);
      },
      | "AddMembers" => values.members.extend(members(&pick("newMembers")?)?),
      | "MergeLabels" => values.labels.extend(labels(&pick("newLabels")?)?),
      | "InvertProfile" => {
        let (name, active) = profile(&pick("newProfile")?)?;
        values.profile = (name, !active);
      },
      | "RotateShape" => {
        values.shape = match shape(&pick("newShape")?)? {
          | Shape::Rect { width, height } => Shape::Rect { width: height, height: width },
          | other => other,
        }
      },
      | "AppendRows" => values.rows.extend(rows(&pick("newRows")?)?),
      | other => return Err(format!("unknown action {other}")),
    }
    Ok(())
  }
}
