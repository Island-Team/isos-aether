include!(concat!(env!("OUT_DIR"), "/hardware_modules.rs"));

use serde_json::{json, Value};

/// Convert an already admitted hardware command into its adapter representation.
/// This helper grants no Dispatcher admission or permission to write hardware.
pub fn translate_external_command(
  node_type: &str,
  port: &str,
  payload: &Value,
) -> Result<Value, &'static str> {
  let get = |key: &str| payload[key].as_f64().ok_or("missing numeric command field");
  let translated = match (node_type, port) {
    ("eos.hardware.mock.arm@v0.2", "command") => payload.clone(),
    ("eos.hardware.base.device@v0.2", "command") => {
      json!({"linear_x_m_s":get("vx_m_s")?,"linear_y_m_s":get("vy_m_s")?,"angular_z_rad_s":get("yaw_rate_rad_s")?,"valid_for_ms":payload["lease_ms"]})
    }
    ("eos.hardware.manipulator.device@v0.2", "command") => {
      json!({"joint_positions_rad":payload["position_rad"]})
    }
    ("eos.hardware.gripper.binary@v0.2", "command") => json!({"close":payload["action"]=="close"}),
    ("eos.hardware.base.normalized_axes@v0.2", "command") => {
      let axes = payload["axes"].as_object().ok_or("axes missing")?;
      if axes.len() != 3
        || axes
          .keys()
          .any(|key| !matches!(key.as_str(), "x" | "y" | "yaw"))
      {
        return Err("unknown base axis");
      }
      payload.clone()
    }
    ("eos.hardware.manipulator.normalized_cartesian@v0.2", "command") => {
      let axes = payload["axes"].as_object().ok_or("axes missing")?;
      if axes.len() != 6
        || axes.keys().any(|key| {
          !matches!(
            key.as_str(),
            "dx" | "dy" | "dz" | "droll" | "dpitch" | "dyaw"
          )
        })
      {
        return Err("unknown arm axis");
      }
      payload.clone()
    }
    ("eos.hardware.manipulator.normalized_cartesian@v0.2", "mode") => {
      let mode = payload["mode"].as_str().ok_or("mode missing")?;
      json!({"mode":match mode {"0"=>0,"1"=>1,_=>return Err("unknown control mode")}})
    }
    ("eos.hardware.torso.normalized_axes@v0.2", "command") => {
      let axes = payload["axes"].as_object().ok_or("axes missing")?;
      if axes.len() != 1 || axes.keys().any(|key| key != "lift") {
        return Err("unknown torso axis");
      }
      payload.clone()
    }
    ("eos.hardware.gimbal.normalized_axes@v0.2", "command") => {
      let axes = payload["axes"].as_object().ok_or("axes missing")?;
      if axes.len() != 2
        || axes
          .keys()
          .any(|key| !matches!(key.as_str(), "pan" | "tilt"))
      {
        return Err("unknown gimbal axis");
      }
      payload.clone()
    }
    _ => return Err("undeclared external command port"),
  };
  Ok(translated)
}
