//! ITF decoding (Functional Core, pure).
//!
//! Implements the decoding rules in `spec/itf.md`. Decoding is total
//! and fail-closed: any JSON value that does not match a rule is an
//! error, and the trace is unreadable. Nothing is coerced, truncated,
//! or silently dropped.

use super::value::QuintValue;
use num_bigint::BigInt;
use serde_json::Value as Json;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;

/// An ITF decoding error. The message always says what was wrong and
/// where, so a failure can be diagnosed without guessing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItfError(pub String);

impl fmt::Display for ItfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ITF decoding error: {}", self.0)
    }
}

impl std::error::Error for ItfError {}

fn err<T>(msg: impl Into<String>) -> Result<T, ItfError> {
    Err(ItfError(msg.into()))
}

/// Decode one JSON value into a canonical Quint value, following
/// `spec/itf.md` §3.
pub fn decode_value(json: &Json) -> Result<QuintValue, ItfError> {
    match json {
        Json::Bool(b) => Ok(QuintValue::Bool(*b)),
        Json::String(s) => Ok(QuintValue::Str(s.clone())),
        // A JSON number is NEVER a Quint integer (spec/itf.md §3.1).
        Json::Number(_) => {
            err("JSON numbers are not Quint values; integers must use {\"#bigint\": \"...\"}")
        }
        Json::Null => err("JSON null is not a Quint value"),
        Json::Array(items) => {
            // A bare JSON array is not a Quint value either: tuples,
            // sets, and maps are all tagged objects in ITF.
            let _ = items;
            err("a bare JSON array is not a Quint value; use {\"#tup\": [...]}, {\"#set\": [...]}, or {\"#map\": [...]}")
        }
        Json::Object(fields) => decode_object(fields),
    }
}

fn decode_object(fields: &serde_json::Map<String, Json>) -> Result<QuintValue, ItfError> {
    // Tagged forms first.
    if let Some(tagged) = fields.get("#bigint") {
        if fields.len() != 1 {
            return err("a #bigint object must have exactly one key");
        }
        let text = match tagged {
            Json::String(s) => s,
            _ => return err("#bigint value must be a string"),
        };
        let n = BigInt::from_str(text)
            .map_err(|_| ItfError(format!("#bigint value is not a decimal integer: {text:?}")))?;
        return Ok(QuintValue::Int(n));
    }
    if let Some(items) = fields.get("#tup") {
        if fields.len() != 1 {
            return err("a #tup object must have exactly one key");
        }
        let items = match items {
            Json::Array(items) => items,
            _ => return err("#tup value must be an array"),
        };
        let mut decoded = Vec::with_capacity(items.len());
        for item in items {
            decoded.push(decode_value(item)?);
        }
        return Ok(QuintValue::Tup(decoded));
    }
    if let Some(items) = fields.get("#set") {
        if fields.len() != 1 {
            return err("a #set object must have exactly one key");
        }
        let items = match items {
            Json::Array(items) => items,
            _ => return err("#set value must be an array"),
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
        let pairs = match pairs {
            Json::Array(pairs) => pairs,
            _ => return err("#map value must be an array of pairs"),
        };
        let mut map = BTreeMap::new();
        for pair in pairs {
            let pair = match pair {
                Json::Array(pair) if pair.len() == 2 => pair,
                _ => return err("a #map entry must be a two-element array"),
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
            fields
                .keys()
                .filter(|k| k.starts_with('#'))
                .collect::<Vec<_>>()
        ));
    }
    // Sum type: exactly {tag, value}.
    if fields.contains_key("tag") {
        if fields.len() != 2 || !fields.contains_key("value") {
            return err("a sum-type value must have exactly the keys \"tag\" and \"value\"");
        }
        let tag = match &fields["tag"] {
            Json::String(s) => s.clone(),
            _ => return err("a sum-type tag must be a string"),
        };
        let value = decode_value(&fields["value"])?;
        return Ok(QuintValue::Variant {
            tag,
            value: Box::new(value),
        });
    }
    // Otherwise: a record.
    let mut record = BTreeMap::new();
    for (key, value) in fields {
        record.insert(key.clone(), decode_value(value)?);
    }
    Ok(QuintValue::Record(record))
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
/// Fail-closed: a document that is not valid JSON, has a non-`"ok"`
/// status, has zero states, or has a state without `mbt::actionTaken`
/// is unreadable.
pub fn parse_trace(text: &str) -> Result<ItfTrace, ItfError> {
    let json: Json = serde_json::from_str(text)
        .map_err(|e| ItfError(format!("trace is not valid JSON: {e}")))?;
    let top = match &json {
        Json::Object(top) => top,
        _ => return err("an ITF trace must be a JSON object"),
    };
    let source = top
        .get("#meta")
        .and_then(|m| m.get("source"))
        .and_then(|s| s.as_str())
        .map(|s| s.to_string());
    if let Some(meta) = top.get("#meta") {
        if let Some(status) = meta.get("status") {
            if status.as_str() != Some("ok") {
                return err(format!(
                    "trace status is not \"ok\": {}",
                    status.to_string()
                ));
            }
        }
    }
    let states_json = match top.get("states") {
        Some(Json::Array(states)) => states,
        _ => return err("an ITF trace must have a \"states\" array"),
    };
    if states_json.is_empty() {
        return err("an ITF trace with zero states is unreadable");
    }
    let mut states = Vec::with_capacity(states_json.len());
    for (position, state_json) in states_json.iter().enumerate() {
        states.push(decode_state(state_json, position)?);
    }
    Ok(ItfTrace { source, states })
}

fn decode_state(json: &Json, position: usize) -> Result<ItfState, ItfError> {
    let fields = match json {
        Json::Object(fields) => fields,
        _ => return err(format!("state {position} is not a JSON object")),
    };
    let index = fields
        .get("#meta")
        .and_then(|m| m.get("index"))
        .and_then(|i| i.as_u64())
        .map(|i| i as usize)
        .unwrap_or(position);
    let action = match fields.get("mbt::actionTaken") {
        Some(Json::String(s)) if !s.is_empty() => s.clone(),
        _ => {
            return err(format!(
                "state {position} has no usable mbt::actionTaken; quint test traces carry no mbt:: metadata and cannot be replayed in run mode"
            ))
        }
    };
    let mut picks = BTreeMap::new();
    match fields.get("mbt::nondetPicks") {
        None => {}
        Some(Json::Object(pick_fields)) => {
            for (name, value) in pick_fields {
                picks.insert(name.clone(), decode_value(value)?);
            }
        }
        Some(_) => {
            return err(format!(
                "state {position}: mbt::nondetPicks must be an object"
            ))
        }
    }
    let mut state = BTreeMap::new();
    for (key, value) in fields {
        if key == "#meta" || key.starts_with("mbt::") {
            continue;
        }
        state.insert(key.clone(), decode_value(value)?);
    }
    Ok(ItfState {
        index,
        action,
        picks,
        state,
    })
}
