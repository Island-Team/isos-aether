//! Strict, bounded JSON metadata for EOS physical scene sources.
use serde_json::Value;

use crate::{NodeTypeRegistry, ProfileError};

const IDS: &[&str] = &[
  "depth_frame_ref@v0.2",
  "segmentation_mask_ref@v0.2",
  "point_cloud_ref@v0.2",
  "physical_detection@v0.2",
  "imu_sample@v0.2",
  "force_torque_sample@v0.2",
  "tactile_sample@v0.2",
  "contact_event@v0.2",
  "audio_chunk_ref@v0.2",
];

const MAX_AGE_NS: u64 = 1_000_000_000;

pub(crate) fn is_scene_type(id: &str) -> bool {
  IDS.contains(&id)
}

/// Validate one physical sample against its exact descriptor and caller's run-local clock/frame.
pub fn validate_scene_payload(
  registry: &NodeTypeRegistry,
  id: &str,
  payload: &Value,
  now_ns: u64,
  frame_id: &str,
  calibration_id: &str,
) -> Result<(), ProfileError> {
  if !is_scene_type(id) {
    return Err(ProfileError("unknown EOS scene type".into()));
  }
  registry.validate_data_payload(id, payload)?;
  let time = payload["sample"]["source_time_ns"]
    .as_u64()
    .ok_or_else(|| ProfileError("scene source time missing".into()))?;
  if time > now_ns || now_ns - time > MAX_AGE_NS {
    return Err(ProfileError("scene sample stale or future".into()));
  }
  if payload["sample"]["frame_id"] != frame_id {
    return Err(ProfileError("scene frame mismatch".into()));
  }
  if payload["calibration_id"] != calibration_id {
    return Err(ProfileError("scene calibration mismatch".into()));
  }
  let exact_bytes = match id {
    "depth_frame_ref@v0.2" => {
      Some(payload["width_px"].as_u64().unwrap() * payload["height_px"].as_u64().unwrap() * 2)
    }
    "segmentation_mask_ref@v0.2" => {
      Some(payload["width_px"].as_u64().unwrap() * payload["height_px"].as_u64().unwrap())
    }
    "point_cloud_ref@v0.2" => Some(payload["point_count"].as_u64().unwrap() * 12),
    _ => None,
  };
  if exact_bytes.is_some_and(|bytes| payload["byte_length"].as_u64() != Some(bytes)) {
    return Err(ProfileError("scene artifact byte length mismatch".into()));
  }
  Ok(())
}
