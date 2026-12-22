//! The report of a run (`spec/sidecar-protocol.md` §5.2).

use quint_connector_core::domain::itf::{encode_value, ItfError};
use quint_connector_core::{MissingFrom, Position, ReplayError, ReplayOutcome};
use serde_json::{json, Map, Value as Json};

pub fn pass(outcomes: &[ReplayOutcome], seed: Option<&str>) -> Json {
  let traces: Vec<Json> =
    outcomes.iter().map(|o| json!({"trace_index": o.trace_index, "steps_checked": o.steps_checked})).collect();
  with_seed(json!({"outcome": "pass", "traces": traces}), seed)
}

pub fn fail(error: &ReplayError, seed: Option<&str>) -> Result<Json, ItfError> {
  Ok(with_seed(json!({"outcome": "fail", "failure": failure(error)?}), seed))
}

fn with_seed(mut report: Json, seed: Option<&str>) -> Json {
  if let Some(seed) = seed {
    report["seed"] = json!(seed);
  }
  report
}

/// The fields of `spec/replay-protocol.md` §4. A field that does not apply
/// is absent.
fn failure(error: &ReplayError) -> Result<Json, ItfError> {
  Ok(match error {
    | ReplayError::EmptyTrace { trace_index } => json!({"kind": "EmptyTrace", "trace_index": trace_index}),
    | ReplayError::InvalidConfig(reason) => json!({"kind": "InvalidConfig", "reason": reason}),
    | ReplayError::UnreadableStep { trace_index, step_index, action, reason } => {
      let mut fields = Map::from_iter([
        ("kind".to_string(), json!("UnreadableStep")),
        ("trace_index".to_string(), json!(trace_index)),
        ("step_index".to_string(), json!(step_index)),
        ("reason".to_string(), json!(reason)),
      ]);
      if let Some(action) = action {
        fields.insert("action".to_string(), json!(action));
      }
      Json::Object(fields)
    },
    | ReplayError::UnknownAction { trace_index, step_index, action } => json!({
      "kind": "UnknownAction",
      "trace_index": trace_index,
      "step_index": step_index,
      "action": action,
    }),
    | ReplayError::DriverError { position: None, reason } => json!({"kind": "DriverError", "reason": reason}),
    | ReplayError::DriverError { position: Some(Position { trace_index, step_index, action }), reason } => json!({
      "kind": "DriverError",
      "trace_index": trace_index,
      "step_index": step_index,
      "action": action,
      "reason": reason,
    }),
    | ReplayError::MissingField { trace_index, step_index, action, field, missing_from } => json!({
      "kind": "MissingField",
      "trace_index": trace_index,
      "step_index": step_index,
      "action": action,
      "field": field,
      "missing_from": match missing_from {
        | MissingFrom::Specification => "Specification",
        | MissingFrom::Implementation => "Implementation",
        | MissingFrom::Both => "Both",
      },
    }),
    | ReplayError::Divergence(d) => json!({
      "kind": "Divergence",
      "trace_index": d.trace_index,
      "step_index": d.step_index,
      "action": d.action,
      "field": d.field,
      "expected": encode_value(&d.expected)?,
      "actual": encode_value(&d.actual)?,
    }),
  })
}
