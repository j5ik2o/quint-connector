//! ITF decoding (Functional Core, pure).
//!
//! Implements the decoding rules in `spec/itf.md`. Decoding is total
//! and fail-closed: any JSON value that does not match a rule is an
//! error, and the trace is unreadable. Nothing is coerced, truncated,
//! or silently dropped.

use super::json::parse_json;
use super::value::QuintValue;
use num_bigint::BigInt;
use serde_json::{json, Value as Json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;

/// An error of the ITF encoding, in either direction. The message always says what was wrong and
/// where, so a failure can be diagnosed without guessing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItfError(pub String);

impl fmt::Display for ItfError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "ITF error: {}", self.0)
  }
}

impl std::error::Error for ItfError {}

/// Why a trace document could not be turned into an [`ItfTrace`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TraceError {
  /// The document is not a usable ITF trace, so there is nothing to
  /// replay.
  Document(ItfError),
  /// One state cannot be read.
  State {
    /// Index of the unreadable state.
    step_index: usize,
    /// The action of that state, when known.
    action: Option<String>,
    /// Why the state is unreadable.
    reason: ItfError,
  },
}

impl fmt::Display for TraceError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      | TraceError::Document(e) => write!(f, "{e}"),
      | TraceError::State { step_index, action: None, reason } => write!(f, "step {step_index}: {reason}"),
      | TraceError::State { step_index, action: Some(action), reason } => {
        write!(f, "step {step_index} action {action}: {reason}")
      },
    }
  }
}

impl std::error::Error for TraceError {}

fn err<T>(msg: impl Into<String>) -> Result<T, ItfError> {
  Err(ItfError(msg.into()))
}

/// Decode one JSON value into a canonical Quint value, following
/// `spec/itf.md` §3.
///
/// # Errors
///
/// Returns an [`ItfError`] when the JSON value, or a value inside it, does
/// not match a decoding rule.
pub fn decode_value(json: &Json) -> Result<QuintValue, ItfError> {
  match json {
    | Json::Bool(b) => Ok(QuintValue::Bool(*b)),
    | Json::String(s) => Ok(QuintValue::Str(s.clone())),
    // A JSON number is NEVER a Quint integer (spec/itf.md §3.1).
    | Json::Number(_) => err("JSON numbers are not Quint values; integers must use {\"#bigint\": \"...\"}"),
    | Json::Null => err("JSON null is not a Quint value"),
    | Json::Array(items) => Ok(QuintValue::List(decode_items(items)?)),
    | Json::Object(fields) => decode_object(fields),
  }
}

fn decode_items(items: &[Json]) -> Result<Vec<QuintValue>, ItfError> {
  items.iter().map(decode_value).collect()
}

/// `BigInt::from_str` alone is too lenient: it accepts `+5`, `1_000`, and
/// `-0`.
fn decode_integer(text: &str) -> Option<BigInt> {
  let digits = text.strip_prefix('-').unwrap_or(text);
  let has_leading_zero = digits.starts_with('0') && text != "0";
  if has_leading_zero || !digits.bytes().all(|b| b.is_ascii_digit()) {
    return None;
  }
  BigInt::from_str(text).ok()
}

fn decode_object(fields: &serde_json::Map<String, Json>) -> Result<QuintValue, ItfError> {
  // Tagged forms first.
  if let Some(tagged) = fields.get("#bigint") {
    if fields.len() != 1 {
      return err("a #bigint object must have exactly one key");
    }
    let Json::String(text) = tagged else {
      return err("#bigint value must be a string");
    };
    return match decode_integer(text) {
      | Some(n) => Ok(QuintValue::Int(n)),
      | None => err(format!("#bigint value is not a decimal integer: {text:?}")),
    };
  }
  if let Some(items) = fields.get("#tup") {
    if fields.len() != 1 {
      return err("a #tup object must have exactly one key");
    }
    let Json::Array(items) = items else {
      return err("#tup value must be an array");
    };
    return Ok(QuintValue::Tup(decode_items(items)?));
  }
  if let Some(items) = fields.get("#set") {
    if fields.len() != 1 {
      return err("a #set object must have exactly one key");
    }
    let Json::Array(items) = items else {
      return err("#set value must be an array");
    };
    let mut set = BTreeSet::new();
    for item in items {
      let value = decode_value(item)?;
      if !set.insert(value) {
        return err("a #set contains a duplicate element");
      }
    }
    return Ok(QuintValue::Set(set));
  }
  if let Some(pairs) = fields.get("#map") {
    if fields.len() != 1 {
      return err("a #map object must have exactly one key");
    }
    let Json::Array(pairs) = pairs else {
      return err("#map value must be an array of pairs");
    };
    let mut map = BTreeMap::new();
    for pair in pairs {
      let pair = match pair {
        | Json::Array(pair) if pair.len() == 2 => pair,
        | _ => return err("a #map entry must be a two-element array"),
      };
      let key = decode_value(&pair[0])?;
      let value = decode_value(&pair[1])?;
      if map.insert(key, value).is_some() {
        return err("a #map contains a duplicate key");
      }
    }
    return Ok(QuintValue::Map(map));
  }
  if fields.keys().any(|k| k.starts_with('#')) {
    return err(format!(
      "unknown #-prefixed key in ITF object: {:?}",
      fields.keys().filter(|k| k.starts_with('#')).collect::<Vec<_>>()
    ));
  }
  if let (2, Some(Json::String(tag)), Some(value)) = (fields.len(), fields.get("tag"), fields.get("value")) {
    return Ok(QuintValue::Variant { tag: tag.clone(), value: Box::new(decode_value(value)?) });
  }
  // Every other object is a record, also when it has a field `tag`.
  let mut record = BTreeMap::new();
  for (key, value) in fields {
    record.insert(key.clone(), decode_value(value)?);
  }
  Ok(QuintValue::Record(record))
}

/// Encode a Quint value as JSON, the inverse of [`decode_value`].
///
/// # Errors
///
/// Returns an [`ItfError`] when the value holds a record with exactly the
/// fields `tag` (a string) and `value`. Its JSON would be that of a variant.
pub fn encode_value(value: &QuintValue) -> Result<Json, ItfError> {
  Ok(match value {
    | QuintValue::Int(n) => json!({"#bigint": n.to_string()}),
    | QuintValue::Bool(b) => json!(b),
    | QuintValue::Str(s) => json!(s),
    | QuintValue::Tup(items) => json!({"#tup": encode_items(items)?}),
    | QuintValue::List(items) => encode_items(items)?,
    | QuintValue::Set(items) => json!({"#set": encode_items(items)?}),
    | QuintValue::Map(entries) => {
      let pairs = entries.iter().map(|(k, v)| encode_items([k, v])).collect::<Result<Vec<_>, _>>()?;
      json!({"#map": pairs})
    },
    | QuintValue::Record(fields) if looks_like_a_variant(fields) => {
      return err("a record with exactly the fields \"tag\" (a string) and \"value\" has the same JSON as a variant");
    },
    | QuintValue::Record(fields) => encode_fields(fields)?,
    | QuintValue::Variant { tag, value } => json!({"tag": tag, "value": encode_value(value)?}),
  })
}

fn encode_items<'a>(items: impl IntoIterator<Item = &'a QuintValue>) -> Result<Json, ItfError> {
  items.into_iter().map(encode_value).collect::<Result<_, _>>().map(Json::Array)
}

fn looks_like_a_variant(fields: &BTreeMap<String, QuintValue>) -> bool {
  fields.len() == 2 && matches!(fields.get("tag"), Some(QuintValue::Str(_))) && fields.contains_key("value")
}

/// Encode named values, such as picks or a state, as one JSON object. Unlike
/// the fields of a record, they can be exactly `tag` (a string) and `value`,
/// because picks and a state are never variants.
///
/// # Errors
///
/// Returns an [`ItfError`] when [`encode_value`] fails for one of the values.
pub fn encode_fields(fields: &BTreeMap<String, QuintValue>) -> Result<Json, ItfError> {
  fields
    .iter()
    .map(|(name, value)| Ok((name.clone(), encode_value(value)?)))
    .collect::<Result<_, _>>()
    .map(Json::Object)
}

/// Decode a JSON object of named values, such as picks or a state. The
/// result is never a variant, whatever the names are.
///
/// # Errors
///
/// Returns an [`ItfError`] when a value does not decode, or when a name
/// starts with `#`.
pub fn decode_fields(fields: &serde_json::Map<String, Json>) -> Result<BTreeMap<String, QuintValue>, ItfError> {
  fields
    .iter()
    .map(|(name, value)| {
      if name.starts_with('#') {
        return err(format!("a name cannot start with #: {name:?}"));
      }
      match decode_value(value) {
        | Ok(value) => Ok((name.clone(), value)),
        | Err(e) => err(format!("{name}: {}", e.0)),
      }
    })
    .collect()
}

/// Decode the nondet picks of a state. Every pick must be `Some` or `None`.
fn decode_picks(picks: &serde_json::Map<String, Json>) -> Result<BTreeMap<String, QuintValue>, ItfError> {
  let picks = decode_fields(picks)?;
  for (name, pick) in &picks {
    if let Err(reason) = pick.as_option() {
      return err(format!("{name}: {reason}"));
    }
  }
  Ok(picks)
}

/// One decoded state of an ITF trace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItfState {
  /// State index (from `#meta.index`, when present; otherwise the
  /// position in the trace).
  pub index: usize,
  /// The action that produced this state (`mbt::actionTaken`).
  /// State 0 has action `"init"`.
  pub action: String,
  /// The nondet picks for this step (`mbt::nondetPicks`):
  /// binding name -> `Some(value)` / `None`.
  pub picks: BTreeMap<String, QuintValue>,
  /// The specification state: variable name -> decoded Quint value.
  /// `#meta` and `mbt::` keys are removed.
  pub state: BTreeMap<String, QuintValue>,
}

/// One decoded ITF trace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItfTrace {
  /// The `source` from the trace `#meta`, when present.
  pub source: Option<String>,
  /// States in order. State 0 is the initial state.
  pub states: Vec<ItfState>,
}

/// Parse an ITF trace document (already read as text; reading the file
/// is the shell's job) into an [`ItfTrace`].
///
/// Fail-closed: a document that is not valid JSON, has a repeated key,
/// has unusable `#meta`, has a state without its `mbt::` metadata, or does
/// not start with `init` is unreadable. A trace without states parses, and the replay rejects it
/// with `EmptyTrace`.
///
/// # Errors
///
/// Returns a [`TraceError`] that tells whether the whole document or one
/// state is unreadable.
pub fn parse_trace(text: &str) -> Result<ItfTrace, TraceError> {
  let (source, states_json) = parse_document(text).map_err(TraceError::Document)?;
  let states = states_json.iter().enumerate().map(|(position, state)| decode_state(state, position));
  Ok(ItfTrace { source, states: states.collect::<Result<_, _>>()? })
}

fn parse_document(text: &str) -> Result<(Option<String>, Vec<Json>), ItfError> {
  let mut json = parse_json(text).map_err(|e| ItfError(format!("trace is not valid JSON: {e}")))?;
  let Json::Object(top) = &mut json else {
    return err("an ITF trace must be a JSON object");
  };
  let source = match top.get("#meta") {
    | None => None,
    | Some(Json::Object(meta)) => {
      for (key, expected) in [("format", "ITF"), ("status", "ok")] {
        if let Some(actual) = meta.get(key).filter(|actual| *actual != expected) {
          return err(format!("trace {key} is not {expected:?}: {actual}"));
        }
      }
      meta.get("source").and_then(Json::as_str).map(str::to_string)
    },
    | Some(_) => return err("the #meta of the trace is not a JSON object"),
  };
  match top.remove("states") {
    | Some(Json::Array(states)) => Ok((source, states)),
    | _ => err("an ITF trace must have a \"states\" array"),
  }
}

/// The action of state 0 must be `init` (`spec/itf.md` §2).
pub(super) fn check_initial_action(action: &str) -> Result<(), String> {
  if action == "init" {
    Ok(())
  } else {
    Err(format!("initial state action must be \"init\", got {action:?}"))
  }
}

fn decode_state(json: &Json, position: usize) -> Result<ItfState, TraceError> {
  let unreadable = |action: Option<&String>, reason: String| TraceError::State {
    step_index: position,
    action: action.cloned(),
    reason: ItfError(reason),
  };
  let Json::Object(fields) = json else {
    return Err(unreadable(None, "the state is not a JSON object".to_string()));
  };
  let index =
    fields.get("#meta").and_then(|m| m.get("index")).and_then(|i| i.as_u64()).map(|i| i as usize).unwrap_or(position);
  let action = match fields.get("mbt::actionTaken") {
    | Some(Json::String(action)) if !action.is_empty() => action,
    | _ => {
      let reason = "the state has no usable mbt::actionTaken; quint test traces carry no mbt:: metadata and cannot be \
                    replayed in run mode";
      return Err(unreadable(None, reason.to_string()));
    },
  };
  let unreadable = |reason: String| unreadable(Some(action), reason);
  if position == 0 {
    check_initial_action(action).map_err(unreadable)?;
  }
  let picks = match fields.get("mbt::nondetPicks") {
    | Some(Json::Object(picks)) => decode_picks(picks).map_err(|e| unreadable(format!("mbt::nondetPicks: {}", e.0)))?,
    | Some(_) => return Err(unreadable("mbt::nondetPicks must be an object".to_string())),
    | None => return Err(unreadable("the state has no mbt::nondetPicks".to_string())),
  };
  let mut variables = fields.clone();
  variables.retain(|key, _| key != "#meta" && !key.starts_with("mbt::"));
  let state = decode_fields(&variables).map_err(|e| unreadable(e.0))?;
  Ok(ItfState { index, action: action.clone(), picks, state })
}
