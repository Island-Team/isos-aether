//! Graph command admission node backed by the owner Dispatcher.
use super::{Control, ControlIdentity};
use eos_node_interface::{CompiledNode, Result};
use serde_json::Value;

pub const TYPE_ID: &str = "eos.dispatcher.parts.control_event@v0.2";
impl ControlIdentity for Control<false> {
  const TYPE_ID: &'static str = TYPE_ID;
}
pub fn compiled() -> Result<CompiledNode> {
  CompiledNode::compile::<Control<false>>()
}
pub fn declaration() -> Value {
  compiled().expect("parts Dispatcher").metadata().clone()
}
pub const HOST: crate::runtime::Binding = crate::runtime::Binding::new(crate::runtime::Host::Dispatcher);

#[cfg(test)]
mod tests {
  use super::*;
  use eos_node_interface::Runtime;
  use serde_json::json;
  use std::sync::{Arc, Mutex};
  fn settings() -> Value {
    json!({"parts":[{"port":"torso","hardware_node":"eos/hardware/robot/torso","hardware_input":"command"}]})
  }
  fn request() -> Value {
    json!({"op":"command","event_id":"move-1","dispatcher":"eos/dispatcher/parts/control","part_port":"torso","node":"eos/hardware/robot/torso","port":"command","payload":{"axes":{"lift":0.1},"lease_ms":50}})
  }
  #[test]
  fn envelope_request_is_optional_and_uses_the_canonical_event_carrier() {
    let definition = compiled().unwrap();
    let input = definition
      .inputs()
      .find(|port| port.name == "request")
      .unwrap();
    assert!(!input.options.required);
    assert_eq!(input.options.transport, "in_process");
    assert_eq!(input.options.data_class, "event");
    assert_eq!(input.datatype.id, "robot_command@v0.2");
    let receipt = definition
      .outputs()
      .find(|port| port.name == "receipt")
      .unwrap();
    assert_eq!(receipt.options.transport, "unix_socket");
    assert_eq!(receipt.datatype.id, "command_receipt@v0.2");
  }
  #[test]
  fn dispatcher_admits_only_graph_requests_for_its_own_selected_parts() {
    let definition = compiled().unwrap();
    assert_eq!(definition.dispatcher_receipt(), Some("receipt"));
    let intents = Arc::new(Mutex::new(Vec::new()));
    let observed = intents.clone();
    let runtime = Runtime::new(
      &definition,
      eos_node_interface::Router::new(1),
      "eos/dispatcher/parts/control",
    )
    .unwrap()
    .with_dispatcher(Arc::new(move |intent, receipt| {
      observed.lock().unwrap().push((intent, receipt.to_owned()));
      Ok(())
    }))
    .unwrap();
    let cancelled = runtime.clone();
    let mut host = definition.instantiate(settings(), runtime).unwrap();
    host.start().unwrap();
    host.input("request", request()).unwrap();
    assert_eq!(intents.lock().unwrap().len(), 1);
    assert_eq!(intents.lock().unwrap()[0].1, "receipt");
    host
      .input(
        "request",
        json!({"op":"stop","event_id":"stop-1","dispatcher":"eos/dispatcher/parts/control"}),
      )
      .unwrap();
    assert_eq!(intents.lock().unwrap()[1].0["op"], "stop");
    host.stop().unwrap();
    assert!(cancelled.dispatch(request()).is_err());
    assert!(host.input("request", request()).is_err());
    for field in ["dispatcher", "part_port", "node", "port", "extra"] {
      let runtime = Runtime::new(
        &definition,
        eos_node_interface::Router::new(1),
        "eos/dispatcher/parts/control",
      )
      .unwrap()
      .with_dispatcher(Arc::new(|_, _| {
        panic!("mismatched request reached admission")
      }))
      .unwrap();
      let mut host = definition.instantiate(settings(), runtime).unwrap();
      host.start().unwrap();
      let mut bad = request();
      bad[field] = json!("other");
      assert!(
        host.input("request", bad).is_err(),
        "accepted mismatched {field}"
      );
    }
  }
  #[test]
  fn reserved_and_duplicate_part_bindings_are_rejected() {
    let definition = compiled().unwrap();
    for name in ["request", "receipt", ""] {
      let mut config = settings();
      config["parts"][0]["port"] = json!(name);
      let runtime = Runtime::new(
        &definition,
        eos_node_interface::Router::new(1),
        "eos/dispatcher/parts/control",
      )
      .unwrap();
      assert!(definition.instantiate(config, runtime).is_err());
    }
    let mut config = settings();
    let part = config["parts"][0].clone();
    config["parts"].as_array_mut().unwrap().push(part);
    let runtime = Runtime::new(
      &definition,
      eos_node_interface::Router::new(1),
      "eos/dispatcher/parts/control",
    )
    .unwrap();
    assert!(definition.instantiate(config, runtime).is_err());
  }
}
