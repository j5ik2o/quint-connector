//! Strict JSON parsing (Functional Core, pure).
//!
//! `serde_json` keeps the last value of a repeated key and drops the
//! others. A trace or a message with a repeated key is damaged, so this
//! parser rejects it at any depth.
//!
//! `serde_json` accepts at most 127 nested arrays and objects. That is the
//! limit in `spec/itf.md` §3.10, which the language adapters share.

use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value as Json};
use std::fmt;

/// The only key of the object that `serde_json` shows to a parser in place of a
/// number, if some crate of the program turns on its feature
/// `arbitrary_precision`. The value is the text of the number.
const NUMBER_KEY: &str = "$serde_json::private::Number";

/// Whether that feature is on. Only then does a number keep its text.
fn has_arbitrary_precision() -> bool {
  "0.10".parse::<Number>().is_ok_and(|number| number.to_string() == "0.10")
}

/// Parse one JSON document. Fails for a repeated key.
///
/// # Errors
///
/// Returns a message when the text is not valid JSON or repeats a key.
pub fn parse_json(text: &str) -> Result<Json, String> {
  serde_json::from_str::<Strict>(text).map(|strict| strict.0).map_err(|e| e.to_string())
}

struct Strict(Json);

impl<'de> Deserialize<'de> for Strict {
  fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    deserializer.deserialize_any(StrictVisitor).map(Strict)
  }
}

struct StrictVisitor;

impl<'de> Visitor<'de> for StrictVisitor {
  type Value = Json;

  fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str("a JSON value")
  }

  fn visit_unit<E: Error>(self) -> Result<Json, E> {
    Ok(Json::Null)
  }

  fn visit_bool<E: Error>(self, value: bool) -> Result<Json, E> {
    Ok(Json::Bool(value))
  }

  fn visit_i64<E: Error>(self, value: i64) -> Result<Json, E> {
    Ok(Json::Number(value.into()))
  }

  fn visit_u64<E: Error>(self, value: u64) -> Result<Json, E> {
    Ok(Json::Number(value.into()))
  }

  fn visit_f64<E: Error>(self, value: f64) -> Result<Json, E> {
    Number::from_f64(value).map(Json::Number).ok_or_else(|| E::custom("number is not finite"))
  }

  fn visit_str<E: Error>(self, value: &str) -> Result<Json, E> {
    Ok(Json::String(value.to_string()))
  }

  fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Json, A::Error> {
    let mut array = Vec::new();
    while let Some(Strict(item)) = items.next_element()? {
      array.push(item);
    }
    Ok(Json::Array(array))
  }

  fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Json, A::Error> {
    let mut object = Map::new();
    while let Some((key, Strict(value))) = entries.next_entry::<String, Strict>()? {
      if object.contains_key(&key) {
        return Err(A::Error::custom(format!("repeated key {key:?}")));
      }
      object.insert(key, value);
    }
    if let (1, Some(Json::String(text))) = (object.len(), object.get(NUMBER_KEY)) {
      if has_arbitrary_precision() {
        return text.parse().map(Json::Number).map_err(A::Error::custom);
      }
    }
    Ok(Json::Object(object))
  }
}
