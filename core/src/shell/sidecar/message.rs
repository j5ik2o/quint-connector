//! The messages of `spec/sidecar-protocol.md` §3.

use crate::domain::{
  itf::{decode_fields, encode_fields, ItfError},
  json::parse_json,
  replay::{Config, Step},
  value::QuintValue,
};
use serde::de::IgnoredAny;
use serde_json::{json, Deserializer, Map, Value as Json};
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

/// Decode one reply line. `decode` gets the text of a successful reply, and its
/// fields without `ok`. The outer error is a malformed reply, and the inner error
/// is the reason in an `{"ok": false}` reply.
pub fn decode_reply<T>(
  line: &[u8],
  decode: impl FnOnce(&str, Fields) -> Result<T, String>,
) -> Result<Result<T, String>, String> {
  let decoded = || {
    let text = std::str::from_utf8(line).map_err(|e| e.to_string())?;
    let Json::Object(mut fields) = parse_json(text)? else {
      return Err("not a JSON object".to_string());
    };
    match take(&mut fields, "ok")? {
      | Json::Bool(true) => decode(text, fields).map(Ok),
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
  /// The integer as the driver wrote it. It can have more than 64 bits.
  OtherVersion(String),
}

pub fn decode_hello(text: &str, mut fields: Fields) -> Result<Hello, String> {
  // Checked before the other keys, which another version can change.
  take(&mut fields, "protocol_version")?;
  // `serde_json` reads an integer of more than 64 bits as a float. Only the
  // text tells it from a number with a fraction or an exponent.
  let version = text_of(text, "protocol_version").unwrap_or_default();
  let digits = version.strip_prefix('-').unwrap_or(version);
  if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
    return Err("\"protocol_version\" is not an integer".to_string());
  }
  if version != PROTOCOL_VERSION.to_string() {
    return Ok(Hello::OtherVersion(version.to_string()));
  }
  let compare_fields = strings(take(&mut fields, "compare_fields")?, "compare_fields")?;
  let known_actions = strings(take(&mut fields, "known_actions")?, "known_actions")?;
  no_more(&fields)?;
  Config::from_names(compare_fields, known_actions).map(Hello::Accepted)
}

pub fn decode_state(_text: &str, mut fields: Fields) -> Result<BTreeMap<String, QuintValue>, String> {
  let Json::Object(state) = take(&mut fields, "state")? else {
    return Err("\"state\" is not an object".to_string());
  };
  no_more(&fields)?;
  decode_fields(&state).map_err(|e| format!("\"state\" does not decode: {}", e.0))
}

pub fn decode_shutdown(_text: &str, fields: Fields) -> Result<(), String> {
  no_more(&fields)
}

/// The text of the value of `key` in `object`, a valid JSON object.
fn text_of<'a>(object: &'a str, key: &str) -> Option<&'a str> {
  let mut rest = object.trim_start().strip_prefix('{')?;
  loop {
    let mut names = Deserializer::from_str(rest).into_iter::<String>();
    let name = names.next()?.ok()?;
    let value = rest[names.byte_offset()..].trim_start().strip_prefix(':')?.trim_start();
    let mut values = Deserializer::from_str(value).into_iter::<IgnoredAny>();
    values.next()?.ok()?;
    let (text, tail) = value.split_at(values.byte_offset());
    if name == key {
      return Some(text);
    }
    rest = tail.trim_start().strip_prefix(',')?;
  }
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

fn strings(value: Json, key: &str) -> Result<Vec<String>, String> {
  let Json::Array(items) = value else {
    return Err(format!("{key:?} is not an array"));
  };
  items.into_iter().map(|item| string(item, key).map_err(|_| format!("{key:?} holds a non-string"))).collect()
}

fn excerpt(line: &[u8]) -> String {
  const LIMIT: usize = 200;
  let text = String::from_utf8_lossy(line);
  match text.char_indices().nth(LIMIT) {
    | Some((end, _)) => format!("{:?}... ({} bytes)", &text[..end], line.len()),
    | None => format!("{text:?}"),
  }
}
