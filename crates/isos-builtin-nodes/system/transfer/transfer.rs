//! Registered editor projections for a pair of cross-plane passage pins.

use isos_node_interface::{CompiledNode, Result};
use serde_json::json;

include!(concat!(env!("OUT_DIR"), "/system_transfer_modules.rs"));

/// The editor specializes the projected port from the exact bound wire declaration.
fn pin(id: &str, direction: &str, description: &str) -> Result<CompiledNode> {
  CompiledNode::declaration(json!({
    "id": id,
    "core": "isos",
    "layer": "system",
    "group": "transfer",
    "kind": "software",
    "lifecycle": "internal",
    "description": description,
    "capabilities": [],
    "settings": [],
    "inputs": [],
    "outputs": [],
    "implementation": {"kind": "built_in", "interface": crate::CANVAS_PROJECTION_INTERFACE, "version": "1"},
    "extensions": [{
      "id": "isos.ui.component",
      "version": "1",
      "kind": "presentation",
      "required": false,
      "config": {"component": "passage", "direction": direction}
    }]
  }))
}
