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
    Variant { tag: String, value: Box<QuintValue> },
}

impl QuintValue {
    /// The `None` sum-type value: tag `"None"`, carrying the empty tuple.
    pub fn none() -> Self {
        QuintValue::Variant {
            tag: "None".to_string(),
            value: Box::new(QuintValue::Tup(vec![])),
        }
    }

    /// The `Some(v)` sum-type value.
    pub fn some(value: QuintValue) -> Self {
        QuintValue::Variant {
            tag: "Some".to_string(),
            value: Box::new(value),
        }
    }

    /// If this value is `Some(v)`, return `Some(v)`. If it is `None`,
    /// return `Some(None-marker)` as `Ok(None)`. Otherwise it is not
    /// an `Option` at all: return `Err`.
    pub fn as_option(&self) -> Result<Option<QuintValue>, String> {
        match self {
            QuintValue::Variant { tag, value } if tag == "Some" => Ok(Some((**value).clone())),
            QuintValue::Variant { tag, value } if tag == "None" => match &**value {
                QuintValue::Tup(items) if items.is_empty() => Ok(None),
                _ => Err("None must carry the empty tuple".to_string()),
            },
            other => Err(format!("expected an Option, got {other}")),
        }
    }

    /// If this value is an integer, return it.
    pub fn as_int(&self) -> Result<&BigInt, String> {
        match self {
            QuintValue::Int(n) => Ok(n),
            other => Err(format!("expected an integer, got {other}")),
        }
    }

    /// If this value is a record, return the named field.
    pub fn field(&self, name: &str) -> Option<&QuintValue> {
        match self {
            QuintValue::Record(fields) => fields.get(name),
            _ => None,
        }
    }
}

impl fmt::Display for QuintValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            QuintValue::Int(n) => write!(f, "{n}"),
            QuintValue::Bool(b) => write!(f, "{b}"),
            QuintValue::Str(s) => write!(f, "{s:?}"),
            QuintValue::Tup(items) => {
                write!(f, "(")?;
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{item}")?;
                }
                write!(f, ")")
            }
            QuintValue::Set(items) => {
                write!(f, "Set(")?;
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{item}")?;
                }
                write!(f, ")")
            }
            QuintValue::Map(entries) => {
                write!(f, "Map(")?;
                for (i, (k, v)) in entries.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{k} -> {v}")?;
                }
                write!(f, ")")
            }
            QuintValue::Record(fields) => {
                write!(f, "{{")?;
                for (i, (k, v)) in fields.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{k}: {v}")?;
                }
                write!(f, "}}")
            }
            QuintValue::Variant { tag, value } => write!(f, "{tag}({value})"),
        }
    }
}
