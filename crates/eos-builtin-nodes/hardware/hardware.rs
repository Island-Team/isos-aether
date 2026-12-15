pub mod camera_frame;

include!(concat!(env!("OUT_DIR"), "/hardware_modules.rs"));

use serde_json::{json, Value};
use std::borrow::Cow;

/// Convert an already admitted hardware command into its adapter representation.
/// This helper grants no Dispatcher admission or permission to write hardware.
pub fn translate_external_command(
  node_type: &str,
  port: &str,
  payload: &Value,
) -> Result<Value, &'static str> {
  command_for_adapter(node_type, port, payload, false).map(Cow::into_owned)
}

/// Validate the selected device's axes and adapt only legacy wire formats.
pub fn command_for_adapter<'a>(
  node_type: &str,
  port: &str,
  payload: &'a Value,
  standard: bool,
) -> Result<Cow<'a, Value>, &'static str> {
  let borrowed = Cow::Borrowed(payload);
  let translated = match (node_type, port) {
    ("eos.hardware.mock.arm@v0.2", "command")
    | ("eos.hardware.manipulator.device@v0.2", "pose")
    | ("eos.hardware.base.normalized_axes@v0.2", "twist") => borrowed,
    ("eos.hardware.base.device@v0.2", "command") => {
      let get = |key: &str| payload[key].as_f64().ok_or("missing numeric command field");
      let (x, y, yaw) = (get("vx_m_s")?, get("vy_m_s")?, get("yaw_rate_rad_s")?);
      if standard {
        borrowed
      } else {
        Cow::Owned(json!({"linear_x_m_s":x,"linear_y_m_s":y,"angular_z_rad_s":yaw,"valid_for_ms":payload["lease_ms"]}))
      }
    }
    ("eos.hardware.manipulator.device@v0.2", "command") => {
      if standard {
        borrowed
      } else {
        Cow::Owned(json!({"joint_positions_rad":payload["position_rad"]}))
      }
    }
    ("eos.hardware.gripper.binary@v0.2", "command") => {
      if standard {
        borrowed
      } else {
        Cow::Owned(json!({"close":payload["action"]=="close"}))
      }
    }
    ("eos.hardware.base.motion@v0.2", "command") => {
      if let Some(posture) = payload.get("posture") {
        if posture != "stand" || payload.as_object().is_none_or(|value| value.len() != 1) {
          return Err("unsupported base posture");
        }
      } else {
        validate_axes(payload, &["x", "y", "yaw"], "unknown base axis")?;
      }
      borrowed
    }
    ("eos.hardware.base.normalized_axes@v0.2", "command") => {
      validate_axes(payload, &["x", "y", "yaw"], "unknown base axis")?;
      borrowed
    }
    ("eos.hardware.manipulator.normalized_cartesian@v0.2", "command") => {
      validate_axes(
        payload,
        &["dx", "dy", "dz", "droll", "dpitch", "dyaw"],
        "unknown arm axis",
      )?;
      borrowed
    }
    ("eos.hardware.manipulator.normalized_cartesian@v0.2", "mode") => {
      let mode = match payload["mode"].as_str().ok_or("mode missing")? {
        "0" => 0,
        "1" => 1,
        _ => return Err("unknown control mode"),
      };
      if standard {
        borrowed
      } else {
        Cow::Owned(json!({"mode":mode}))
      }
    }
    ("eos.hardware.torso.normalized_axes@v0.2", "command") => {
      validate_axes(payload, &["lift"], "unknown torso axis")?;
      borrowed
    }
    ("eos.hardware.gimbal.normalized_axes@v0.2", "command") => {
      validate_axes(payload, &["pan", "tilt"], "unknown gimbal axis")?;
      borrowed
    }
    _ => return Err("undeclared external command port"),
  };
  Ok(translated)
}

fn validate_axes(
  payload: &Value,
  expected: &[&str],
  mismatch: &'static str,
) -> Result<(), &'static str> {
  let axes = payload["axes"].as_object().ok_or("axes missing")?;
  if axes.len() != expected.len() || expected.iter().any(|axis| !axes.contains_key(*axis)) {
    return Err(mismatch);
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn base_motion_keeps_posture_exclusive_and_axes_exact() {
    let map = |value: &Value| translate_external_command("eos.hardware.base.motion@v0.2", "command", value);
    assert_eq!(map(&json!({"posture":"stand"})).unwrap(), json!({"posture":"stand"}));
    assert!(map(&json!({"posture":"lie"})).is_err());
    assert!(map(&json!({"posture":"stand","axes":{}})).is_err());
    assert!(map(&json!({"axes":{"x":0,"y":0,"yaw":0},"lease_ms":50})).is_ok());
    assert!(map(&json!({"axes":{"x":0,"yaw":0},"lease_ms":50})).is_err());
  }
}
