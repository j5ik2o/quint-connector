//! Canonical Quint values (Functional Core, pure).
//!
//! A `QuintValue` is the canonical, language-neutral form of one Quint
//! value. It is a domain primitive: values are constructed only through
//! the decoding rules in [`super::itf`], never by reinterpreting raw
//! JSON. In particular, integers are arbitrary-precision (`BigInt`),
//! never `i64` and never JSON numbers (see `spec/itf.md` §3.1).

use num_bigint::BigInt;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// One canonical Quint value.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QuintValue {
  /// An arbitrary-precision integer. Decodes only from
  /// `{"#bigint": "<decimal>"}`.
  Int(BigInt),
  /// A boolean.
  Bool(bool),
  /// A string.
  Str(String),
  /// A tuple, in order. `Tup(vec![])` is the empty tuple.
  Tup(Vec<QuintValue>),
  /// A list, in order. It never equals a tuple with the same elements.
  List(Vec<QuintValue>),
  /// A set. Order is not significant; duplicates are impossible by
  /// construction (decoding rejects them).
  Set(BTreeSet<QuintValue>),
  /// A map from Quint values to Quint values.
  Map(BTreeMap<QuintValue, QuintValue>),
  /// A record: field name -> value.
  Record(BTreeMap<String, QuintValue>),
  /// A sum-type variant: `tag` carries `value`.
  /// `Option` is an ordinary sum type here: `Some(v)` and
  /// `None` (carrying the empty tuple).
  Variant {
    /// The variant name.
    tag: String,
    /// The payload. A variant without one carries the empty tuple.
    value: Box<QuintValue>,
  },
}

impl QuintValue {
  /// A record with these fields.
  pub fn record<const N: usize>(fields: [(&str, QuintValue); N]) -> Self {
    QuintValue::Record(fields.into_iter().map(|(name, value)| (name.to_string(), value)).collect())
  }

  /// A variant of a sum type that carries `value`.
  pub fn variant(tag: impl Into<String>, value: QuintValue) -> Self {
    QuintValue::Variant { tag: tag.into(), value: Box::new(value) }
  }

  /// A variant without a payload. In Quint it carries the empty tuple.
  pub fn unit_variant(tag: impl Into<String>) -> Self {
    QuintValue::variant(tag, QuintValue::Tup(vec![]))
  }

  /// The `None` sum-type value: tag `"None"`, carrying the empty tuple.
  pub fn none() -> Self {
    QuintValue::unit_variant("None")
  }

  /// The `Some(v)` sum-type value.
  pub fn some(value: QuintValue) -> Self {
    QuintValue::variant("Some", value)
  }

  /// If this value is `Some(v)`, return `Some(v)`. If it is `None`,
  /// return `Some(None-marker)` as `Ok(None)`. Otherwise it is not
  /// an `Option` at all: return `Err`.
  ///
  /// # Errors
  ///
  /// Returns a message when this value is not an `Option`.
  pub fn as_option(&self) -> Result<Option<QuintValue>, String> {
    match self {
      | QuintValue::Variant { tag, value } if tag == "Some" => Ok(Some((**value).clone())),
      | QuintValue::Variant { tag, value } if tag == "None" => match &**value {
        | QuintValue::Tup(items) if items.is_empty() => Ok(None),
        | _ => Err("None must carry the empty tuple".to_string()),
      },
      | other => Err(format!("expected an Option, got {other}")),
    }
  }

  /// If this value is an integer, return it.
  ///
  /// # Errors
  ///
  /// Returns a message when this value is not an integer.
  pub fn as_int(&self) -> Result<&BigInt, String> {
    match self {
      | QuintValue::Int(n) => Ok(n),
      | other => Err(format!("expected an integer, got {other}")),
    }
  }

  /// If this value is a boolean, return it.
  ///
  /// # Errors
  ///
  /// Returns a message when this value is not a boolean.
  pub fn as_bool(&self) -> Result<bool, String> {
    match self {
      | QuintValue::Bool(b) => Ok(*b),
      | other => Err(format!("expected a boolean, got {other}")),
    }
  }

  /// If this value is a string, return it.
  ///
  /// # Errors
  ///
  /// Returns a message when this value is not a string.
  pub fn as_str(&self) -> Result<&str, String> {
    match self {
      | QuintValue::Str(s) => Ok(s),
      | other => Err(format!("expected a string, got {other}")),
    }
  }

  /// If this value is a tuple, return its elements.
  ///
  /// # Errors
  ///
  /// Returns a message when this value is not a tuple.
  pub fn as_tuple(&self) -> Result<&[QuintValue], String> {
    match self {
      | QuintValue::Tup(items) => Ok(items),
      | other => Err(format!("expected a tuple, got {other}")),
    }
  }

  /// If this value is a list, return its elements.
  ///
  /// # Errors
  ///
  /// Returns a message when this value is not a list.
  pub fn as_list(&self) -> Result<&[QuintValue], String> {
    match self {
      | QuintValue::List(items) => Ok(items),
      | other => Err(format!("expected a list, got {other}")),
    }
  }

  /// If this value is a set, return its elements.
  ///
  /// # Errors
  ///
  /// Returns a message when this value is not a set.
  pub fn as_set(&self) -> Result<&BTreeSet<QuintValue>, String> {
    match self {
      | QuintValue::Set(items) => Ok(items),
      | other => Err(format!("expected a set, got {other}")),
    }
  }

  /// If this value is a map, return its entries.
  ///
  /// # Errors
  ///
  /// Returns a message when this value is not a map.
  pub fn as_map(&self) -> Result<&BTreeMap<QuintValue, QuintValue>, String> {
    match self {
      | QuintValue::Map(entries) => Ok(entries),
      | other => Err(format!("expected a map, got {other}")),
    }
  }

  /// If this value is a record, return its fields.
  ///
  /// # Errors
  ///
  /// Returns a message when this value is not a record.
  pub fn as_record(&self) -> Result<&BTreeMap<String, QuintValue>, String> {
    match self {
      | QuintValue::Record(fields) => Ok(fields),
      | other => Err(format!("expected a record, got {other}")),
    }
  }

  /// If this value is a variant of a sum type, return its name and its
  /// payload. The payload is the empty tuple when the variant has none.
  ///
  /// # Errors
  ///
  /// Returns a message when this value is not a variant.
  pub fn as_variant(&self) -> Result<(&str, &QuintValue), String> {
    match self {
      | QuintValue::Variant { tag, value } => Ok((tag, value)),
      | other => Err(format!("expected a variant of a sum type, got {other}")),
    }
  }

  /// If this value is a record, return the named field.
  pub fn field(&self, name: &str) -> Option<&QuintValue> {
    match self {
      | QuintValue::Record(fields) => fields.get(name),
      | _ => None,
    }
  }
}

impl From<bool> for QuintValue {
  fn from(value: bool) -> Self {
    QuintValue::Bool(value)
  }
}

impl From<&str> for QuintValue {
  fn from(value: &str) -> Self {
    QuintValue::Str(value.to_string())
  }
}

impl From<String> for QuintValue {
  fn from(value: String) -> Self {
    QuintValue::Str(value)
  }
}

impl From<BigInt> for QuintValue {
  fn from(value: BigInt) -> Self {
    QuintValue::Int(value)
  }
}

macro_rules! from_integers {
  ($($integer:ty)*) => {
    $(impl From<$integer> for QuintValue {
      fn from(value: $integer) -> Self {
        QuintValue::Int(BigInt::from(value))
      }
    })*
  };
}

from_integers!(i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize);

fn write_items<'a>(
  f: &mut fmt::Formatter<'_>,
  open: &str,
  items: impl IntoIterator<Item = &'a QuintValue>,
  close: &str,
) -> fmt::Result {
  f.write_str(open)?;
  for (i, item) in items.into_iter().enumerate() {
    if i > 0 {
      f.write_str(", ")?;
    }
    write!(f, "{item}")?;
  }
  f.write_str(close)
}

impl fmt::Display for QuintValue {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      | QuintValue::Int(n) => write!(f, "{n}"),
      | QuintValue::Bool(b) => write!(f, "{b}"),
      | QuintValue::Str(s) => write!(f, "{s:?}"),
      | QuintValue::Tup(items) => write_items(f, "(", items, ")"),
      | QuintValue::List(items) => write_items(f, "[", items, "]"),
      | QuintValue::Set(items) => write_items(f, "Set(", items, ")"),
      | QuintValue::Map(entries) => {
        write!(f, "Map(")?;
        for (i, (k, v)) in entries.iter().enumerate() {
          if i > 0 {
            write!(f, ", ")?;
          }
          write!(f, "{k} -> {v}")?;
        }
        write!(f, ")")
      },
      | QuintValue::Record(fields) => {
        write!(f, "{{")?;
        for (i, (k, v)) in fields.iter().enumerate() {
          if i > 0 {
            write!(f, ", ")?;
          }
          write!(f, "{k}: {v}")?;
        }
        write!(f, "}}")
      },
      | QuintValue::Variant { tag, value } => write!(f, "{tag}({value})"),
    }
  }
}
