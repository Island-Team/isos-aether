//! Reusable validation for EOS camera frames admitted to a graph camera transfer.
use crate::NodeTypeRegistry;
use serde_json::Value;

pub fn validate_frame(frame: &Value, registry: &NodeTypeRegistry) -> Result<(), String> {
  let limit = registry
    .data_type("image_frame@v0.2")
    .ok_or("image type missing")?
    .max_payload_bytes;
  validate_frame_with_limit(frame, registry, limit)
}

/// Preserve byte/codec validation while applying the finite owner-admitted image limit.
pub fn validate_frame_with_limit(
  frame: &Value,
  registry: &NodeTypeRegistry,
  admitted_limit: u64,
) -> Result<(), String> {
  registry
    .validate_data_payload_with_limit("image_frame@v0.2", frame, admitted_limit)
    .map_err(|error| error.to_string())?;
  eos_builtin_nodes::interface::egress::standard_vision_flow::validate_frame_encoding(frame)
}

#[cfg(test)]
mod tests {
  use super::*;
  use base64::{engine::general_purpose::STANDARD, Engine};
  use serde_json::json;

  #[test]
  fn admits_large_rgb_frame_within_registered_payload_budget() {
    let registry = NodeTypeRegistry::builtin();
    let raw = vec![0u8; 2560 * 1600 * 3];
    let frame = json!({"sample":{"source_time_ns":1,"clock":"simulation","sequence":1,
      "frame_id":"robocasa-camera"},"width_px":2560,"height_px":1600,
      "encoding":"rgb8","data":STANDARD.encode(&raw)});
    assert!(validate_frame(&frame, &registry).is_ok());
    let mut invalid = frame;
    invalid["width_px"] = json!(2561);
    assert!(validate_frame(&invalid, &registry).is_err());
  }

  #[test]
  fn configured_image_bound_keeps_codec_checks_without_an_arbitrary_dimension_ceiling() {
    let registry = NodeTypeRegistry::builtin();
    let mut frame = json!({"sample":{"source_time_ns":1,"clock":"simulation","sequence":1,"frame_id":"wide"},"width_px":10000,"height_px":1,"encoding":"rgb8","data":STANDARD.encode(vec![0;30000])});
    assert!(validate_frame_with_limit(&frame, &registry, 65536).is_ok());
    assert!(validate_frame_with_limit(&frame, &registry, 1024).is_err());
    frame["height_px"] = json!(u64::MAX);
    assert!(validate_frame_with_limit(&frame, &registry, 65536).is_err());
  }

  #[test]
  fn checks_camera_bytes_and_dimensions() {
    let registry = NodeTypeRegistry::builtin();
    let mut frame = json!({"sample":{"source_time_ns":1,"clock":"simulation","sequence":1,
      "frame_id":"cam-1"},"width_px":2,"height_px":1,"encoding":"rgb8",
      "data":STANDARD.encode([1,2,3,4,5,6])});
    assert!(validate_frame(&frame, &registry).is_ok());
    frame["width_px"] = json!(3);
    assert!(validate_frame(&frame, &registry).is_err());
    frame["width_px"] = json!(2);
    frame["data"] = json!("not base64");
    assert!(validate_frame(&frame, &registry).is_err());
    frame["encoding"] = json!("jpeg");
    frame["data"] =
      json!(STANDARD.encode([0xff, 0xd8, 0xff, 0xc0, 0, 7, 8, 0, 1, 0, 2, 0xff, 0xd9]));
    assert!(validate_frame(&frame, &registry).is_ok());
    frame["height_px"] = json!(2);
    assert!(validate_frame(&frame, &registry).is_err());
  }
}
