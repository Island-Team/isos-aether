//! eos.interface.egress.standard_vision_flow@v0.2 declaration.

/// Authoritative graph declaration consumed by the compiled registry.
pub fn declaration() -> serde_json::Value {
  serde_json::json!({
    "bridge": {
      "adapter": "unix_socket",
      "inputs": [],
      "outputs": [
        "frame"
      ]
    },
    "capabilities": [
      "bridge"
    ],
    "core": "eos",
    "description": "Transfers standard image frames from an EOS camera or Vision Pool to Workbench",
    "group": "egress",
    "id": "eos.interface.egress.standard_vision_flow@v0.2",
    "inputs": [
      {
        "cardinality": "one",
        "contract": {
          "id": "image_frame@v0.2",
          "owner": "eos",
          "version": "0.2"
        },
        "data_class": "image",
        "data_type": "image_frame@v0.2",
        "delivery_mode": "event",
        "description": "Standard Vision image frame",
        "name": "frame",
        "required": true,
        "transport": "in_process"
      }
    ],
    "kind": "software",
    "layer": "interface",
    "lifecycle": "internal",
    "outputs": [
      {
        "cardinality": "one",
        "contract": {
          "id": "camera-flow-to-isos",
          "owner": "eos",
          "version": "1"
        },
        "data_class": "image",
        "data_type": "image_frame@v0.2",
        "delivery_mode": "stream",
        "description": "Standard Vision image frame",
        "name": "frame",
        "required": true,
        "transport": "unix_socket"
      }
    ],
    "safety_adapter_type": null,
    "settings": []
  })
}

use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::Value;

/// Check bytes and dimensions after the caller admits the payload schema and byte bound.
pub fn validate_frame_encoding(frame: &Value) -> Result<(), String> {
  let width = frame["width_px"].as_u64().ok_or("missing width")?;
  let height = frame["height_px"].as_u64().ok_or("missing height")?;
  let raw = STANDARD
    .decode(frame["data"].as_str().ok_or("missing data")?)
    .map_err(|_| "invalid frame base64")?;
  if raw.is_empty() {
    return Err("frame bytes are empty".into());
  }
  match frame["encoding"].as_str() {
    Some("rgb8") => {
      let expected = width.checked_mul(height).and_then(|n| n.checked_mul(3));
      if expected != Some(raw.len() as u64) {
        return Err("RGB frame dimensions mismatch".into());
      }
    }
    Some("jpeg") => {
      if raw.len() < 4 || !raw.starts_with(&[0xff, 0xd8]) || !raw.ends_with(&[0xff, 0xd9]) {
        return Err("invalid JPEG markers".into());
      }
      if jpeg_dimensions(&raw) != Some((width, height)) {
        return Err("JPEG dimensions mismatch".into());
      }
    }
    _ => return Err("unsupported frame encoding".into()),
  }
  Ok(())
}

fn jpeg_dimensions(bytes: &[u8]) -> Option<(u64, u64)> {
  let mut at = 2;
  while at + 4 <= bytes.len() {
    if bytes[at] != 0xff {
      return None;
    }
    while at < bytes.len() && bytes[at] == 0xff {
      at += 1;
    }
    let marker = *bytes.get(at)?;
    at += 1;
    if marker == 0xd9 || marker == 0xda {
      return None;
    }
    if matches!(marker, 0x01 | 0xd0..=0xd7) {
      continue;
    }
    let length = u16::from_be_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]) as usize;
    if length < 2 || at.checked_add(length)? > bytes.len() {
      return None;
    }
    if matches!(marker, 0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf) {
      if length < 7 {
        return None;
      }
      return Some((
        u16::from_be_bytes([bytes[at + 5], bytes[at + 6]]) as u64,
        u16::from_be_bytes([bytes[at + 3], bytes[at + 4]]) as u64,
      ));
    }
    at += length;
  }
  None
}

pub const HOST: crate::runtime::Binding = crate::runtime::Binding {
  host: crate::runtime::Host::Bridge,
  mock_workspace: false,
  observation_output: None,
  command_output: None,
  dispatcher_part: false,
};
