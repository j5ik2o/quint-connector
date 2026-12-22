//! The messages of `spec/sidecar-protocol.md` §3.

use crate::domain::{
  itf::{decode_fields, encode_fields, ItfError},
  json::parse_json,
  replay::{Config, Step},
  value::QuintValue,
};
use serde_json::{json, Map, Value as Json};
use std::collections::BTreeMap;

pub const PROTOCOL_VERSION: u64 = 1;

type Fields = Map<String, Json>;

pub fn hello() -> Json {
  json!({"op": "hello", "protocol_version": PROTOCOL_VERSION})
}

pub fn init(trace_index: usize, picks: &BTreeMap<String, QuintValue>) -> Result<Json, ItfError> {
  Ok(json!({"op": "init", "trace_index": trace_index, "picks": encode_fields(picks)?}))
}

pub fn step(trace_index: usize, step: &Step) -> Result<Json, ItfError> {
  Ok(json!({
    "op": "step",
    "trace_index": trace_index,
    "step_index": step.index,
    "action": step.action,
    "picks": encode_fields(&step.picks)?,
  }))
}

pub fn shutdown() -> Json {
  json!({"op": "shutdown"})
}

/// Decode one reply line. `decode` gets the fields of a successful reply
/// without `ok`. The outer error is a malformed reply, and the inner error
/// is the reason in an `{"ok": false}` reply.
pub fn decode_reply<T>(
  line: &[u8],
  decode: impl FnOnce(Fields) -> Result<T, String>,
) -> Result<Result<T, String>, String> {
  let decoded = || {
    let text = std::str::from_utf8(line).map_err(|e| e.to_string())?;
    let Json::Object(mut fields) = parse_json(text)? else {
      return Err("not a JSON object".to_string());
    };
    match take(&mut fields, "ok")? {
      | Json::Bool(true) => decode(fields).map(Ok),
      | Json::Bool(false) => {
        let reason = string(take(&mut fields, "error")?, "error")?;
        no_more(&fields)?;
        Ok(Err(reason))
      },
      | _ => Err("\"ok\" is not a boolean".to_string()),
    }
  };
  decoded().map_err(|reason| format!("malformed reply: {reason}; the driver wrote {}", excerpt(line)))
}

pub enum Hello {
  Accepted(Config),
  OtherVersion(Json),
}

pub fn decode_hello(mut fields: Fields) -> Result<Hello, String> {
  // Checked before the other keys, which another version can change.
  let version = take(&mut fields, "protocol_version")?;
  if !(version.is_u64() || version.is_i64()) {
    return Err("\"protocol_version\" is not an integer".to_string());
  }
  if version != json!(PROTOCOL_VERSION) {
    return Ok(Hello::OtherVersion(version));
  }
  let compare_fields = strings(take(&mut fields, "compare_fields")?, "compare_fields")?;
  let known_actions = strings(take(&mut fields, "known_actions")?, "known_actions")?;
  no_more(&fields)?;
  Ok(Hello::Accepted(Config { compare_fields, known_actions: known_actions.into_iter().collect() }))
}

pub fn decode_state(mut fields: Fields) -> Result<BTreeMap<String, QuintValue>, String> {
  let Json::Object(state) = take(&mut fields, "state")? else {
    return Err("\"state\" is not an object".to_string());
  };
  no_more(&fields)?;
  decode_fields(&state).map_err(|e| format!("\"state\" does not decode: {}", e.0))
}

pub fn decode_shutdown(fields: Fields) -> Result<(), String> {
  no_more(&fields)
}

fn take(fields: &mut Fields, key: &str) -> Result<Json, String> {
  fields.remove(key).ok_or_else(|| format!("missing key {key:?}"))
}

fn no_more(fields: &Fields) -> Result<(), String> {
  match fields.keys().next() {
    | Some(key) => Err(format!("unknown key {key:?}")),
    | None => Ok(()),
  }
}

fn string(value: Json, key: &str) -> Result<String, String> {
  match value {
    | Json::String(text) => Ok(text),
    | _ => Err(format!("{key:?} is not a string")),
  }
}

/// Decode a list of names. A repeated name is an error, because it is
/// probably a typing error for a field or an action that is then missing.
fn strings(value: Json, key: &str) -> Result<Vec<String>, String> {
  let Json::Array(items) = value else {
    return Err(format!("{key:?} is not an array"));
  };
  let mut names = Vec::with_capacity(items.len());
  for item in items {
    let name = string(item, key).map_err(|_| format!("{key:?} holds a non-string"))?;
    if names.contains(&name) {
      return Err(format!("{key:?} holds {name:?} twice"));
    }
    names.push(name);
  }
  Ok(names)
}

fn excerpt(line: &[u8]) -> String {
  const LIMIT: usize = 200;
  let text = String::from_utf8_lossy(line);
  match text.char_indices().nth(LIMIT) {
    | Some((end, _)) => format!("{:?}... ({} bytes)", &text[..end], line.len()),
    | None => format!("{text:?}"),
  }
}
