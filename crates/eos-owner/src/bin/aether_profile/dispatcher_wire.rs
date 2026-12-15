//! Versioned SDK command admission and translation to the durable Dispatcher protocol.
use eos_builtin_nodes::contracts::{COMMAND_TYPE, STEP_TYPE};
use eos_profile::NodeTypeRegistry;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(super) struct DispatcherGrant {
  pub dispatcher: String,
  pub receipt: String,
}

/// Validate the complete capability batch before admitting any effect. This
/// single-intent lane has no replay queue and never reports queued as completed.
pub(super) fn validate_sdk_dispatcher_batch(
  outputs: &[Value],
  grants: &BTreeMap<String, DispatcherGrant>,
  registry: &NodeTypeRegistry,
) -> Result<(), &'static str> {
  let intents: Vec<_> = outputs
    .iter()
    .filter(|output| output.get("dispatcher_intent").is_some())
    .collect();
  if intents.len() > 1 {
    return Err("sdk_dispatcher_batch_limit");
  }
  for emitted in intents {
    let source = emitted["node"]
      .as_str()
      .ok_or("sdk_dispatcher_source_invalid")?;
    let Some(grant) = grants.get(source) else {
      return Err("sdk_dispatcher_capability_required");
    };
    if emitted["receipt_port"] != grant.receipt
      || emitted["dispatcher_intent"]["dispatcher"] != grant.dispatcher
    {
      return Err("sdk_dispatcher_grant_mismatch");
    }
    let intent = &emitted["dispatcher_intent"];
    let datatype = if intent["protocol"] == "robot_step/1" {
      STEP_TYPE
    } else {
      COMMAND_TYPE
    };
    if registry.validate_data_payload(datatype, intent).is_err() {
      return Err("invalid_command_payload");
    }
  }
  Ok(())
}

pub(super) fn command_receipt(identity_field: &str, command: &Value, admission: &Value) -> Value {
  let outcome = admission["outcome"]
    .as_str()
    .unwrap_or(if command["op"] == "stop_dispatcher" {
      if admission["ok"] == true {
        "stopped"
      } else {
        "stop_uncertain"
      }
    } else {
      "rejected"
    });
  let outcome = if [
    "completed",
    "rejected",
    "unknown",
    "stopped",
    "stop_uncertain",
  ]
  .contains(&outcome)
  {
    outcome
  } else {
    "unknown"
  };
  json!({(identity_field):command["command_id"],"ok":admission["ok"]==true,"outcome":outcome,"dispatcher":command["dispatcher"],"error":admission.get("error").cloned().unwrap_or(Value::Null)})
}

/// Keep the exact caller identity for deduplication in the existing journal.
pub(super) fn owner_command(
  intent: &Value,
  operation: &str,
  run_id: &str,
  revision: &str,
) -> Value {
  let mut command = intent.clone();
  if let Some(object) = command.as_object_mut() {
    if let Some(id) = object.remove("event_id") {
      object.insert("command_id".into(), id);
    }
  }
  command["schema_version"] = json!(1);
  command["core"] = json!("eos");
  command["op"] = json!(operation);
  command["run_id"] = json!(run_id);
  command["revision"] = json!(revision);
  command
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn base_twist_hold_accepts_omitted_and_explicit_leases() {
    let registry = NodeTypeRegistry::builtin();
    let mut payload = json!({
      "frame_id":"base_link","vx_m_s":0.0,"vy_m_s":0.0,"yaw_rate_rad_s":0.0
    });
    let kind = "base_twist_hold_command@v0.2";
    assert!(registry.validate_data_payload(kind, &payload).is_ok());
    assert!(registry
      .validate_data_payload("base_twist_command@v0.2", &payload)
      .is_err());
    payload["lease_ms"] = json!(100);
    assert!(registry.validate_data_payload(kind, &payload).is_ok());
    payload["lease_ms"] = json!(null);
    assert!(registry.validate_data_payload(kind, &payload).is_err());
  }

  #[test]
  fn graph_events_retain_durable_identity_and_private_debug_receipts() {
    let dispatcher = "eos/dispatcher/parts/control";
    let id = "id1_0123456789abcdef0123456789abcdef_1";
    let registry = NodeTypeRegistry::builtin();
    let grants = BTreeMap::from([(
      dispatcher.into(),
      DispatcherGrant {
        dispatcher: dispatcher.into(),
        receipt: "receipt".into(),
      },
    )]);
    let intent = json!({"op":"stop","event_id":id,"dispatcher":dispatcher});
    let envelope = json!({"node":dispatcher,"receipt_port":"receipt","dispatcher_intent":intent});
    assert_eq!(
      validate_sdk_dispatcher_batch(std::slice::from_ref(&envelope), &grants, &registry),
      Ok(())
    );
    let mut mixed = envelope.clone();
    mixed["dispatcher_intent"]["command_id"] = json!(id);
    assert_eq!(
      validate_sdk_dispatcher_batch(&[mixed], &grants, &registry),
      Err("invalid_command_payload")
    );
    assert_eq!(
      validate_sdk_dispatcher_batch(&[envelope.clone(), envelope], &grants, &registry),
      Err("sdk_dispatcher_batch_limit")
    );
    let command = owner_command(&intent, "stop_dispatcher", "r-test", "revision");
    assert_eq!(command["command_id"], id);
    assert!(command.get("event_id").is_none());
    let admission = json!({"ok":true,"outcome":"stopped"});
    let graph = command_receipt("event_id", &command, &admission);
    assert_eq!(graph["event_id"], id);
    assert!(graph.get("command_id").is_none());
    let debug = command_receipt("command_id", &command, &admission);
    assert_eq!(debug["command_id"], id);
    assert!(debug.get("event_id").is_none());
  }
}
