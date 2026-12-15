//! Virtual camera service admission; never accepts actuator operations.
use super::*;

pub(super) struct Session {
  id: String,
  sequence: u64,
  expires: Instant,
  updated: Instant,
  request: Value,
  reply: Value,
}

impl Session {
  fn admit(
    &self,
    id: &str,
    sequence: u64,
    request: &Value,
    now: Instant,
  ) -> Result<Option<Value>, &'static str> {
    if now >= self.expires {
      return Err("camera_session_expired");
    }
    if self.id != id {
      return Err("camera_busy");
    }
    if sequence == self.sequence && *request == self.request {
      return Ok(Some(self.reply.clone()));
    }
    if sequence <= self.sequence {
      return Err("camera_sequence_stale");
    }
    if request["operation"] == "pose"
      && now.saturating_duration_since(self.updated) < Duration::from_secs_f64(1.0 / 30.0)
    {
      return Err("camera_rate_limited");
    }
    Ok(None)
  }
}

fn exchange(
  handoff: &Value,
  node: &eos_profile::NodeProfile,
  request: &Value,
) -> Result<Value, String> {
  let socket = handoff["socket_path"]
    .as_str()
    .ok_or("camera_service_missing")?;
  let device = node
    .adapter
    .settings
    .get("device_id")
    .and_then(|v| v.as_str())
    .ok_or("camera_device_missing")?;
  let mut body = request.clone();
  body["version"] = json!("2.0.0");
  body["id"] = json!("eos-camera-control");
  body["node"] = json!(device);
  body["generation_id"] = handoff["service_generation"].clone();
  if body["op"] == "health"
    && node.node_type == eos_profile::camera_control::CONTROL_TYPE
    && handoff["service_instance"] == "native"
  {
    body["camera_control_only"] = json!(true);
  }
  let bytes = serde_json::to_vec(&body).map_err(|e| e.to_string())?;
  let mut stream = UnixStream::connect(socket).map_err(|e| e.to_string())?;
  let deadline = Instant::now() + Duration::from_millis(500);
  let mut header = [0u8; 8];
  header[..4].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
  service_io_timeout(&stream, deadline)?;
  stream.write_all(&header).map_err(|e| e.to_string())?;
  stream.write_all(&bytes).map_err(|e| e.to_string())?;
  service_io_timeout(&stream, deadline)?;
  stream.read_exact(&mut header).map_err(|e| e.to_string())?;
  let count = u32::from_le_bytes(header[..4].try_into().unwrap()) as usize;
  if !(1..=16384).contains(&count) || header[4..] != [0; 4] {
    return Err("camera_reply_invalid".into());
  }
  let mut bytes = vec![0; count];
  service_io_timeout(&stream, deadline)?;
  stream.read_exact(&mut bytes).map_err(|e| e.to_string())?;
  let reply: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
  if reply["version"] != "2.0.0"
    || reply["accepted"] != true
    || reply["ok"] != true
    || reply["generation_id"] != handoff["service_generation"]
    || reply["id"] != "eos-camera-control"
  {
    return Err("camera_service_rejected".into());
  }
  Ok(reply)
}

fn valid_pose(request: &Value) -> bool {
  request["position"].as_array().is_some_and(|values| {
    values.len() == 3
      && values.iter().all(|v| {
        v.as_f64()
          .is_some_and(|x| x.is_finite() && x.abs() <= 1000.0)
      })
  }) && request["yaw_deg"]
    .as_f64()
    .is_some_and(|x| x.is_finite() && x.abs() <= 360.0)
    && request["pitch_deg"]
      .as_f64()
      .is_some_and(|x| x.is_finite() && x.abs() <= 89.0)
}

pub(super) fn control(state: &mut State, request: &Value, live: bool) -> Value {
  let fail = |error| json!({"schema_version":1,"core":"eos","ok":false,"error":error});
  let transfer = request["transfer_path"].as_str().unwrap_or("");
  let source = request["source_path"].as_str().unwrap_or("");
  if !live || state.stopping {
    return fail("camera_route_unavailable");
  }
  if !state.camera_controls.iter().any(|binding| {
    binding.source_path == source
      && transfer == binding.ingress_path
      && request["control_source_path"] == binding.control_source_path
      && request["ingress_path"] == binding.ingress_path
  }) {
    return fail("camera_route_unavailable");
  }
  let Some((handoff, node)) = state.service_endpoints.iter().find(|(_, node)| {
    node.path() == source && node.node_type == eos_profile::camera_control::CONTROL_TYPE
  }) else {
    return fail("camera_not_controllable");
  };
  let op = request["operation"].as_str().unwrap_or("");
  state
    .camera_sessions
    .retain(|_, session| session.expires > Instant::now());
  if op == "describe" || !state.camera_sessions.contains_key(source) {
    let health = match exchange(handoff, node, &json!({"op":"health"})) {
      Ok(v) => v,
      Err(_) => return fail("camera_service_unavailable"),
    };
    if !health["features"]
      .as_array()
      .is_some_and(|v| v.iter().any(|v| v == "virtual-camera-control-v1"))
    {
      return fail("camera_not_controllable");
    }
  }
  if op == "describe" {
    return json!({"ok":true,"control":{"mode":"free_fly","position_limit":1000,"pitch_limit_deg":89,"max_rate_hz":30,"lease_ms":3000,"default_speed":2,"max_speed":10}});
  }
  state
    .camera_sessions
    .retain(|_, session| session.expires > Instant::now());
  let id = request["session_id"].as_str().unwrap_or("");
  let Some(sequence) = request["sequence"].as_u64() else {
    return fail("camera_sequence_invalid");
  };
  if id.is_empty()
    || id.len() > 128
    || !id
      .bytes()
      .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
  {
    return fail("camera_session_invalid");
  }
  state
    .camera_sessions
    .retain(|_, s| s.expires > Instant::now());
  if let Some(session) = state.camera_sessions.get(source) {
    match session.admit(id, sequence, request, Instant::now()) {
      Ok(Some(reply)) => return reply,
      Ok(None) => {}
      Err(error) => return fail(error),
    }
  } else if op != "acquire" {
    return fail("camera_session_expired");
  }
  if !matches!(op, "acquire" | "pose" | "release") || (op == "pose" && !valid_pose(request)) {
    return fail("camera_pose_invalid");
  }
  let mut body = json!({"operation":op,"session_id":id,"sequence":sequence});
  for key in ["position", "yaw_deg", "pitch_deg"] {
    if let Some(v) = request.get(key) {
      body[key] = v.clone();
    }
  }
  let mut body = match eos_profile::camera_control::validate_payload(&body) {
    Ok(payload) => payload,
    Err(_) => return fail("camera_payload_invalid"),
  };
  body["op"] = json!("camera_control");
  let mut reply = match exchange(handoff, node, &body) {
    Ok(v) => v,
    Err(_) => return fail("camera_service_rejected"),
  };
  if !valid_pose(&reply) {
    return fail("camera_reply_invalid");
  }
  reply["session_id"] = json!(id);
  reply["sequence"] = json!(sequence);
  reply["lease_ms"] = json!(3000);
  reply["max_rate_hz"] = json!(30);
  if op == "release" {
    state.camera_sessions.remove(source);
  } else {
    state.camera_sessions.insert(
      source.into(),
      Session {
        id: id.into(),
        sequence,
        expires: Instant::now() + Duration::from_secs(3),
        updated: Instant::now(),
        request: request.clone(),
        reply: reply.clone(),
      },
    );
  }
  reply
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn missing_foreign_or_stopped_routes_fail_closed() {
    let mut state = State::default();
    let request = json!({"transfer_path":"eos/hardware/camera/controller","source_path":"eos/hardware/camera/controller","operation":"acquire","session_id":"tab","sequence":0});
    assert_eq!(
      control(&mut state, &request, true)["error"],
      "camera_route_unavailable"
    );
    state.vision_transfers.insert(
      "eos/hardware/camera/controller".into(),
      "eos/hardware/camera/controller".into(),
    );
    assert_eq!(
      control(&mut state, &request, true)["error"],
      "camera_route_unavailable"
    );
    state
      .camera_controls
      .push(eos_profile::camera_control::Binding {
        control_source_path: "isos/ui/monitor/camera_0".into(),
        ingress_path: "eos/hardware/camera/controller".into(),
        source_path: "eos/hardware/camera/controller".into(),
      });
    let mut request = request;
    request["control_source_path"] = json!("isos/ui/monitor/camera_0");
    request["ingress_path"] = json!("eos/hardware/camera/controller");
    assert_eq!(
      control(&mut state, &request, true)["error"],
      "camera_not_controllable"
    );
    // Even a retained route and a service endpoint cannot give a capture
    // node the separate controller's authority.
    let mut capture: eos_profile::NodeProfile = serde_json::from_value(json!({
      "id":"controller","node_type":"eos.hardware.camera.device@v0.2",
      "label":"Capture","observation":null,"movement":null
    }))
    .unwrap();
    capture.path = "eos/hardware/camera/controller".into();
    state.service_endpoints.push((json!({}), capture));
    assert_eq!(
      control(&mut state, &request, true)["error"],
      "camera_not_controllable"
    );
    state.stopping = true;
    assert_eq!(
      control(&mut state, &request, true)["error"],
      "camera_route_unavailable"
    );
    state.stopping = false;
    assert_eq!(
      control(&mut state, &request, false)["error"],
      "camera_route_unavailable"
    );
  }
  #[test]
  fn explicit_route_executes_carrier_service_and_stop_fences_it() {
    let kind = eos_profile::camera_control::CONTROL_TYPE;
    let ui = "isos/ui/monitor/camera_0";
    let path = "eos/hardware/camera/controller";
    let device = "robocasa/camera/free";
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("camera.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let service = std::thread::spawn(move || {
      let mut pose = json!({"position":[1,2,3],"yaw_deg":0,"pitch_deg":0});
      for _ in 0..4 {
        let (mut stream, _) = listener.accept().unwrap();
        let mut header = [0; 8];
        stream.read_exact(&mut header).unwrap();
        let mut bytes = vec![0; u32::from_le_bytes(header[..4].try_into().unwrap()) as usize];
        stream.read_exact(&mut bytes).unwrap();
        let req: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(req["node"], device);
        assert_eq!(req["generation_id"], "generation");
        if req["operation"] == "pose" {
          for k in ["position", "yaw_deg", "pitch_deg"] {
            pose[k] = req[k].clone();
          }
        }
        let mut reply = pose.clone();
        reply["ok"] = json!(true);
        reply["accepted"] = json!(true);
        reply["version"] = json!("2.0.0");
        reply["id"] = req["id"].clone();
        reply["generation_id"] = req["generation_id"].clone();
        reply["features"] = json!(["virtual-camera-control-v1"]);
        let bytes = serde_json::to_vec(&reply).unwrap();
        header[..4].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
        header[4..].fill(0);
        stream.write_all(&header).unwrap();
        stream.write_all(&bytes).unwrap();
      }
    });
    let mut node:eos_profile::NodeProfile=serde_json::from_value(json!({"id":"free","node_type":kind,"label":"Free","description":"test","observation":null,"movement":null,"adapter":{"type":"test","settings":{"device_id":device}}})).unwrap();
    node.path = path.into();
    let mut state = State::default();
    state
      .camera_controls
      .push(eos_profile::camera_control::Binding {
        control_source_path: ui.into(),
        ingress_path: path.into(),
        source_path: node.path.clone(),
      });
    state.service_endpoints.push((
      json!({"socket_path":socket,"service_generation":"generation"}),
      node,
    ));
    let mut request = json!({"control_source_path":ui,"ingress_path":path,"transfer_path":path,"source_path":path,"operation":"acquire","session_id":"tab","sequence":0});
    assert_eq!(
      control(&mut state, &request, true)["position"],
      json!([1, 2, 3])
    );
    let mut foreign = request.clone();
    foreign["ingress_path"] = json!("eos/hardware/camera/other");
    assert_eq!(
      control(&mut state, &foreign, true)["error"],
      "camera_route_unavailable"
    );
    std::thread::sleep(Duration::from_millis(34));
    request["operation"] = json!("pose");
    request["sequence"] = json!(1);
    request["position"] = json!([4, 5, 6]);
    request["yaw_deg"] = json!(20);
    request["pitch_deg"] = json!(10);
    let accepted = control(&mut state, &request, true);
    assert_eq!(accepted["position"], json!([4, 5, 6]));
    assert_eq!(control(&mut state, &request, true), accepted);
    state.stopping = true;
    assert_eq!(
      control(&mut state, &request, true)["error"],
      "camera_route_unavailable"
    );
    state.stopping = false;
    request["operation"] = json!("release");
    request["sequence"] = json!(2);
    assert_eq!(control(&mut state, &request, true)["ok"], true);
    service.join().unwrap();
    state.camera_controls.clear();
    assert_eq!(
      control(&mut state, &request, true)["error"],
      "camera_route_unavailable"
    );
  }
  #[test]
  fn lease_sequence_rate_and_idempotency() {
    let now = Instant::now();
    let request = json!({"operation":"pose","sequence":5});
    let session = Session {
      id: "tab".into(),
      sequence: 5,
      expires: now + Duration::from_secs(3),
      updated: now,
      request: request.clone(),
      reply: json!({"ok":true}),
    };
    assert_eq!(
      session.admit("tab", 5, &request, now).unwrap(),
      Some(json!({"ok":true}))
    );
    assert_eq!(
      session.admit("other", 6, &request, now).unwrap_err(),
      "camera_busy"
    );
    assert_eq!(
      session.admit("tab", 4, &request, now).unwrap_err(),
      "camera_sequence_stale"
    );
    assert_eq!(
      session
        .admit("tab", 5, &json!({"operation":"release"}), now)
        .unwrap_err(),
      "camera_sequence_stale"
    );
    assert_eq!(
      session.admit("tab", 6, &request, now).unwrap_err(),
      "camera_rate_limited"
    );
    assert!(session
      .admit("tab", 6, &request, now + Duration::from_millis(34))
      .unwrap()
      .is_none());
    assert_eq!(
      session
        .admit("tab", 6, &request, now + Duration::from_secs(3))
        .unwrap_err(),
      "camera_session_expired"
    );
    assert!(session
      .admit("tab", 6, &json!({"operation":"release"}), now)
      .unwrap()
      .is_none());
  }
  #[test]
  fn pose_bounds() {
    let mut p = json!({"position":[0,1,2],"yaw_deg":30,"pitch_deg":89});
    assert!(valid_pose(&p));
    p["position"] = json!([0, 10001, 2]);
    assert!(!valid_pose(&p));
    p["position"] = json!([0, 1, 2]);
    p["pitch_deg"] = json!(90);
    assert!(!valid_pose(&p));
  }
}
