//! Versioned SDK command admission and translation to the durable Dispatcher protocol.
use aether_node::contracts::CommandWire;
use aether_node_profile::NodeTypeRegistry;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(super) struct DispatcherGrant {
  pub dispatcher: String,
  pub receipt: String,
  pub wire: CommandWire,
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
    if registry
      .validate_data_payload(grant.wire.command(), &emitted["dispatcher_intent"])
      .is_err()
    {
      return Err("invalid_command_payload");
    }
  }
  Ok(())
}

pub(super) fn command_receipt(wire: CommandWire, command: &Value, admission: &Value) -> Value {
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
  json!({(wire.id_field()):command["command_id"],"ok":admission["ok"]==true,"outcome":outcome,"dispatcher":command["dispatcher"],"error":admission.get("error").cloned().unwrap_or(Value::Null)})
}

/// Keep the exact caller identity for deduplication in the existing journal.
pub(super) fn owner_command(
  wire: CommandWire,
  intent: &Value,
  operation: &str,
  run_id: &str,
  revision: &str,
) -> Value {
  let mut command = intent.clone();
  if let Some(object) = command.as_object_mut() {
    if let Some(id) = object.remove(wire.id_field()) {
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
  fn event_and_legacy_envelopes_reserve_the_same_command_identity() {
    let dispatcher = "eos/dispatcher/parts/control";
    let source = "eos/dispatcher/parts/control";
    let id = "id1_0123456789abcdef0123456789abcdef_1";
    let registry = NodeTypeRegistry::builtin();
    let mut normalized = Vec::new();
    for wire in [CommandWire::Legacy, CommandWire::Event] {
      let grants = BTreeMap::from([(
        source.into(),
        DispatcherGrant {
          dispatcher: dispatcher.into(),
          receipt: "receipt".into(),
          wire,
        },
      )]);
      let intent = json!({"op":"stop",(wire.id_field()):id,"dispatcher":dispatcher});
      let envelope = json!({"node":source,"receipt_port":"receipt","dispatcher_intent":intent});
      assert_eq!(
        validate_sdk_dispatcher_batch(std::slice::from_ref(&envelope), &grants, &registry),
        Ok(())
      );
      let mut mixed = envelope;
      mixed["dispatcher_intent"]["command_id"] = json!(id);
      mixed["dispatcher_intent"]["event_id"] = json!(id);
      assert_eq!(
        validate_sdk_dispatcher_batch(&[mixed], &grants, &registry),
        Err("invalid_command_payload")
      );
      let command = owner_command(wire, &intent, "stop_dispatcher", "run_1", &"a".repeat(64));
      for (ok, outcome) in [
        (true, "stopped"),
        (false, "stop_uncertain"),
        (true, "completed"),
        (false, "rejected"),
        (false, "unknown"),
      ] {
        let receipt = command_receipt(wire, &command, &json!({"ok":ok,"outcome":outcome}));
        assert_eq!(receipt[wire.id_field()], id);
        assert_eq!(receipt["outcome"], outcome);
        assert!(registry
          .validate_data_payload(wire.receipt(), &receipt)
          .is_ok());
      }
      normalized.push(command);
    }
    assert_eq!(normalized[0], normalized[1]);
  }
}
