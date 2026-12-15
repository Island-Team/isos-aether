//! Graph-bound Vision projection. EOS produces and validates each frame.
use super::*;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use futures_util::StreamExt;
use std::{io::Read, os::unix::fs::MetadataExt, path::Path};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use crate::domain::graph::{edge_admission, multi_eos, vision_bindings};

use crate::runtime::logs::node::{NodeLog, PortObservation};

const MAX_HEADER_BYTES: usize = 4096;

fn admitted_frame_limit(ticket: &Value) -> Option<usize> {
  let encoded = usize::try_from(ticket["max_payload_bytes"].as_u64()?).ok()?;
  if encoded == 0 || encoded > isize::MAX as usize {
    return None;
  }
  // Match the producer's base64-to-binary frame bound without inventing a media ceiling.
  let bytes = (encoded / 4).checked_mul(3)?.min(u32::MAX as usize);
  (bytes >= 3).then_some(bytes)
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct GraphFileStamp {
  device: u64,
  inode: u64,
  bytes: u64,
  modified: (i64, i64),
  changed: (i64, i64),
}

impl GraphFileStamp {
  fn from_metadata(metadata: &std::fs::Metadata) -> Self {
    Self {
      device: metadata.dev(),
      inode: metadata.ino(),
      bytes: metadata.len(),
      modified: (metadata.mtime(), metadata.mtime_nsec()),
      changed: (metadata.ctime(), metadata.ctime_nsec()),
    }
  }
}

fn verified_graph_file(
  path: &Path,
  revision: &str,
  previous: Option<GraphFileStamp>,
) -> Option<GraphFileStamp> {
  use crate::domain::graph::graph_contract::{MAX_GRAPH_BYTES, revision as graph_revision};
  let metadata = std::fs::metadata(path).ok()?;
  if !metadata.is_file() || metadata.len() > MAX_GRAPH_BYTES as u64 {
    return None;
  }
  let stamp = GraphFileStamp::from_metadata(&metadata);
  if previous == Some(stamp) {
    return Some(stamp);
  }
  // Hash the opened file and verify its stamp before trusting the cached digest.
  let file = std::fs::File::open(path).ok()?;
  let opened = GraphFileStamp::from_metadata(&file.metadata().ok()?);
  if opened != stamp {
    return None;
  }
  let mut bytes = Vec::new();
  (&file)
    .take(MAX_GRAPH_BYTES as u64 + 1)
    .read_to_end(&mut bytes)
    .ok()?;
  (bytes.len() <= MAX_GRAPH_BYTES
    && GraphFileStamp::from_metadata(&file.metadata().ok()?) == opened
    && GraphFileStamp::from_metadata(&std::fs::metadata(path).ok()?) == opened
    && graph_revision(&bytes) == revision)
    .then_some(opened)
}

fn graph_bindings(graph: &Value, catalog: &Value) -> Result<Vec<vision_bindings::Binding>, String> {
  let edges = if graph["version"] == multi_eos::MULTI_VERSION {
    multi_eos::admit_multi_edges(graph, catalog).map_err(|error| error.message)
  } else {
    edge_admission::admit(graph, catalog).map_err(|error| error.message)
  }?;
  vision_bindings::bindings(graph, catalog, &edges)
}

pub(super) fn active_identity(status: &Value) -> bool {
  (status["state"] == "running"
    || (status["state"] == "degraded" && status["data_admission_open"] == true))
    && status["run_id_state"] == "known"
    && status["run_id"].as_str().is_some_and(|id| !id.is_empty())
    && status["active_revision"]
      .as_str()
      .is_some_and(|revision| !revision.is_empty())
}

async fn active(
  app: &App,
) -> Result<(String, String, Vec<vision_bindings::Binding>), (StatusCode, Json<Value>)> {
  let paths = app.paths.clone();
  let deployment = app.deployment.clone();
  let status = tokio::task::spawn_blocking(move || {
    crate::runtime::manager::manager_status_for_http(&paths, &deployment)
  })
  .await
  .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?
  .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if !active_identity(&status) {
    return Err(fail(
      StatusCode::SERVICE_UNAVAILABLE,
      "vision_run_unavailable",
      "Vision run is unavailable",
      Value::Null,
    ));
  }
  let run_id = status["run_id"]
    .as_str()
    .ok_or_else(|| err(StatusCode::SERVICE_UNAVAILABLE, "Active run is unavailable"))?
    .to_owned();
  let revision = status["active_revision"]
    .as_str()
    .ok_or_else(|| {
      err(
        StatusCode::SERVICE_UNAVAILABLE,
        "Active revision is unavailable",
      )
    })?
    .to_owned();
  let graph =
    crate::domain::graph::graph_contract::read(&app.paths.node_graph_path(&app.deployment))
      .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if graph.revision != revision {
    return Err(fail(
      StatusCode::CONFLICT,
      "run_fence_stale",
      "Active graph revision is stale",
      Value::Null,
    ));
  }
  let catalog = crate::runtime::process::catalog_for_graph(&app.paths, &graph.value)
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  let bindings = graph_bindings(&graph.value, &catalog).map_err(|_| {
    err(
      StatusCode::SERVICE_UNAVAILABLE,
      "Vision graph route is unavailable",
    )
  })?;
  Ok((run_id, revision, bindings))
}

pub(crate) async fn bindings(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult {
  authorized(&app, &headers)?;
  let (run_id, revision, bindings) = active(&app).await?;
  let mut projected = Vec::new();
  for binding in bindings {
    let mut value = serde_json::to_value(&binding).unwrap_or(Value::Null);
    if let Some(route) = vision_bindings::control_owner_route(&binding) {
      let paths = app.paths.clone();
      let deployment = app.deployment.clone();
      let request = json!({"schema_version":1,"core":"eos","op":"camera_control","run_id":run_id,"revision":revision,
        "transfer_path":route.transfer_path,"source_path":route.source_path,"control_source_path":route.control_source_path,"ingress_path":route.ingress_path,"operation":"describe"});
      if let Ok(Ok(reply)) = tokio::task::spawn_blocking(move || {
        crate::runtime::owners::owner_services::setup_active(
          &paths,
          &deployment,
          &route.service,
          &request,
        )
      })
      .await
        && reply["ok"] == true
        && reply["control"].is_object()
      {
        let mut control = reply["control"].clone();
        control["control_node"] = json!(binding.control_node);
        control["ingress_path"] = json!(binding.ingress_path);
        value["control"] = control;
      }
    }
    projected.push(value);
  }
  ok(json!({"run_id":run_id,"revision":revision,"bindings":projected}))
}

type CameraLeaseKey = (std::path::PathBuf, String);
type CameraLeases =
  std::collections::BTreeMap<CameraLeaseKey, (std::time::Instant, vision_bindings::Binding)>;
fn camera_leases() -> &'static std::sync::Mutex<CameraLeases> {
  static LEASES: std::sync::OnceLock<std::sync::Mutex<CameraLeases>> = std::sync::OnceLock::new();
  LEASES.get_or_init(Default::default)
}

/// Resolve browser camera intent through the exact admitted monitor binding.
pub(crate) async fn control(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Json(body): Json<Value>,
) -> ApiResult {
  authorized(&app, &headers)?;
  if body.to_string().len() > 4096 {
    return Err(err(StatusCode::BAD_REQUEST, "Camera request exceeds limit"));
  }
  let id = body["session_id"].as_str().unwrap_or("");
  if id.is_empty()
    || id.len() > 128
    || !id
      .bytes()
      .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    || body["sequence"].as_u64().is_none()
  {
    return Err(err(StatusCode::BAD_REQUEST, "Camera session invalid"));
  }
  let key = (
    app.paths.node_graph_path(&app.deployment),
    serde_json::to_string(&json!([
      body["run_id"],
      body["revision"],
      body["ui_path"],
      body["control_node"],
      body["source_path"],
      id
    ]))
    .unwrap_or_default(),
  );
  let run_id = body["run_id"].as_str().unwrap_or("").to_owned();
  let revision = body["revision"].as_str().unwrap_or("").to_owned();
  let binding = if body["operation"] == "acquire" {
    let (active_run, active_revision, bindings) = active(&app).await?;
    if run_id != active_run || revision != active_revision {
      return Err(err(StatusCode::CONFLICT, "Camera run is stale"));
    }
    bindings
      .into_iter()
      .find(|b| {
        body["ui_path"] == b.monitor_path
          && body["source_path"] == b.source_path
          && b
            .control_node
            .as_deref()
            .is_some_and(|node| body["control_node"] == node)
      })
      .ok_or_else(|| err(StatusCode::BAD_REQUEST, "Camera binding unavailable"))?
  } else {
    if !crate::runtime::manager::owner_deployment::data_admitted(
      &app.paths,
      &app.deployment,
      &run_id,
      &revision,
    )
    .map_err(|e| internal_err(StatusCode::SERVICE_UNAVAILABLE, &e))?
    {
      return Err(err(
        StatusCode::SERVICE_UNAVAILABLE,
        "Camera admission closed",
      ));
    }
    let graph = crate::domain::graph::graph_contract::read(&key.0)
      .map_err(|e| internal_err(StatusCode::SERVICE_UNAVAILABLE, &e))?;
    if graph.revision != revision {
      return Err(err(StatusCode::CONFLICT, "Camera graph changed"));
    }
    let mut leases = camera_leases()
      .lock()
      .map_err(|_| err(StatusCode::SERVICE_UNAVAILABLE, "Camera leases unavailable"))?;
    leases.retain(|_, (expires, _)| *expires > std::time::Instant::now());
    leases
      .get(&key)
      .map(|(_, binding)| binding.clone())
      .ok_or_else(|| err(StatusCode::CONFLICT, "Camera session expired"))?
  };
  let route = vision_bindings::control_owner_route(&binding).ok_or_else(|| {
    err(
      StatusCode::BAD_REQUEST,
      "Camera control graph route unavailable",
    )
  })?;
  let mut request = json!({"schema_version":1,"core":"eos","op":"camera_control","run_id":run_id,"revision":revision,
    "transfer_path":route.transfer_path,"source_path":route.source_path,"control_source_path":route.control_source_path,"ingress_path":route.ingress_path});
  for key in [
    "operation",
    "session_id",
    "sequence",
    "position",
    "yaw_deg",
    "pitch_deg",
  ] {
    if let Some(v) = body.get(key) {
      request[key] = v.clone();
    }
  }
  let paths = app.paths.clone();
  let deployment = app.deployment.clone();
  let control_node = binding.control_node.clone();
  let reply = tokio::task::spawn_blocking(move || {
    let reply = crate::runtime::owners::owner_services::setup_active(
      &paths,
      &deployment,
      &route.service,
      &request,
    );
    if let Some(node) = control_node
      && let Some(log) = NodeLog::open(&paths, &deployment, &run_id, &node)
    {
      let ready = reply.as_ref().is_ok_and(|reply| reply["ok"] == true);
      log.observe(
        "camera_control",
        ready,
        "EOS camera control is unavailable or rejected the request",
      );
      if ready {
        log.count_port(
          &paths,
          &deployment,
          request["revision"].as_str().unwrap_or_default(),
          "output",
          "control",
          None,
        );
      }
      if ready && matches!(request["operation"].as_str(), Some("acquire" | "release")) {
        log.record(
          "info",
          "camera_control_session_changed",
          "Camera control session changed",
          json!({"operation":request["operation"]}),
        );
      }
    }
    reply
  })
  .await
  .map_err(|e| internal_err(StatusCode::SERVICE_UNAVAILABLE, &e))?
  .map_err(|e| internal_err(StatusCode::SERVICE_UNAVAILABLE, &e))?;
  if reply["ok"] != true {
    return Err(fail(
      StatusCode::CONFLICT,
      "camera_control_rejected",
      "Camera control rejected",
      reply,
    ));
  }
  {
    let mut leases = camera_leases()
      .lock()
      .map_err(|_| err(StatusCode::SERVICE_UNAVAILABLE, "Camera leases unavailable"))?;
    leases.retain(|_, (expires, _)| *expires > std::time::Instant::now());
    if body["operation"] == "release" {
      leases.remove(&key);
    } else {
      if leases.len() >= 128 && !leases.contains_key(&key) {
        return Err(err(StatusCode::SERVICE_UNAVAILABLE, "Camera lease limit"));
      }
      leases.insert(
        key,
        (
          std::time::Instant::now() + std::time::Duration::from_secs(3),
          binding,
        ),
      );
    }
  }
  ok(reply)
}

pub(crate) async fn websocket(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  upgrade: WebSocketUpgrade,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
  authorized(&app, &headers)?;
  let (run_id, revision, bindings) = active(&app).await?;
  let graph_path = app.paths.node_graph_path(&app.deployment);
  let paths = app.paths.clone();
  let deployment = app.deployment.clone();
  Ok(upgrade.max_message_size(4096).on_upgrade(move |socket| {
    relay(
      socket, paths, deployment, run_id, revision, bindings, graph_path,
    )
  }))
}

async fn relay(
  mut socket: WebSocket,
  paths: crate::app::config::Paths,
  deployment: String,
  run_id: String,
  revision: String,
  bindings: Vec<vision_bindings::Binding>,
  graph_path: std::path::PathBuf,
) {
  let Ok(Some(Ok(Message::Text(text)))) =
    tokio::time::timeout(std::time::Duration::from_secs(5), socket.next()).await
  else {
    return;
  };
  let Ok(request) = serde_json::from_str::<Value>(&text) else {
    return;
  };
  let Some(binding) = subscribed_binding(&request, &run_id, &revision, &bindings) else {
    return;
  };
  let Some(owner_route) = vision_bindings::owner_route(binding) else {
    return;
  };
  let log = {
    let paths = paths.clone();
    let deployment = deployment.clone();
    let run_id = run_id.clone();
    let monitor_path = binding.monitor_path.clone();
    tokio::task::spawn_blocking(move || NodeLog::open(&paths, &deployment, &run_id, &monitor_path))
      .await
      .ok()
      .flatten()
  };
  let observe = |ready, failure| {
    if let Some(log) = log.clone() {
      tokio::task::spawn_blocking(move || log.observe("camera_monitor", ready, failure));
    }
  };
  let request = json!({"schema_version":1,"core":"eos","op":"vision_subscribe","run_id":run_id,
    "revision":revision,"transfer_path":owner_route.transfer_path,"source_path":owner_route.source_path});
  let request_paths = paths.clone();
  let request_deployment = deployment.clone();
  let service = owner_route.service.clone();
  let Ok(Ok(ticket)) = tokio::task::spawn_blocking(move || {
    crate::runtime::owners::owner_services::setup_active(
      &request_paths,
      &request_deployment,
      &service,
      &request,
    )
  })
  .await
  else {
    observe(false, "EOS vision subscription is unavailable");
    return;
  };
  if ticket["ok"] != true
    || ticket["run_id"] != run_id
    || ticket["revision"] != revision
    || ticket["transfer_path"] != owner_route.transfer_path
    || ticket["source_path"] != owner_route.source_path
  {
    observe(
      false,
      "EOS vision ticket rejected or returned a stale identity",
    );
    return;
  }
  let Some(max_frame_bytes) = admitted_frame_limit(&ticket) else {
    return;
  };
  let (Some(worker_socket), Some(token)) = (
    ticket["worker_socket"].as_str(),
    ticket["vision_token"].as_str(),
  ) else {
    return;
  };
  if token.len() != 64 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
    return;
  }
  let Ok(Ok(mut worker)) = tokio::time::timeout(
    std::time::Duration::from_secs(2),
    tokio::net::UnixStream::connect(worker_socket),
  )
  .await
  else {
    observe(false, "EOS camera data socket is unavailable");
    return;
  };
  let source_port = ticket["source_port"].as_str().unwrap_or("frame");
  if !matches!(source_port, "frame" | "data") {
    return;
  }
  let subscribe = json!({"op":"vision_subscribe","run_id":run_id,"revision":revision,
    "node":owner_route.source_path,"source_port":source_port,"vision_token":token});
  let sent = tokio::time::timeout(std::time::Duration::from_secs(2), async {
    worker.write_all(subscribe.to_string().as_bytes()).await?;
    worker.shutdown().await
  })
  .await;
  if !matches!(sent, Ok(Ok(()))) {
    observe(false, "EOS camera data subscription failed");
    return;
  }
  let mut last_sequence = None;
  let mut graph_stamp = None;
  let mut first_delivery = true;
  let idle_timeout = std::time::Duration::from_secs(30);
  loop {
    let frame = tokio::select! {
      incoming = socket.next() => { let _ = incoming; break; },
      frame = tokio::time::timeout(idle_timeout, read_vision_packet(&mut worker, max_frame_bytes)) => frame,
    };
    let Ok(Ok((header, payload))) = frame else {
      if crate::runtime::manager::owner_deployment::data_admitted(
        &paths,
        &deployment,
        &run_id,
        &revision,
      )
      .unwrap_or(false)
      {
        observe(false, "EOS camera data stream ended or timed out");
      }
      break;
    };
    let path = graph_path.clone();
    let expected_revision = revision.clone();
    let Ok(Some(stamp)) = tokio::task::spawn_blocking(move || {
      verified_graph_file(&path, &expected_revision, graph_stamp)
    })
    .await
    else {
      break;
    };
    graph_stamp = Some(stamp);
    if !header["encoding"]
      .as_str()
      .is_some_and(|encoding| binding.encoding.accepts(encoding))
    {
      observe(
        false,
        "EOS camera encoding does not match the monitor input",
      );
      let _ = socket
        .send(Message::Close(Some(CloseFrame {
          code: 1003,
          reason: "frame_encoding_mismatch".into(),
        })))
        .await;
      return;
    }
    let Some(outbound_header) = frame_header(&header, &run_id, &revision, binding, &owner_route)
    else {
      break;
    };
    let sequence = outbound_header["output_sequence"]
      .as_u64()
      .expect("validated sequence");
    if last_sequence.is_some_and(|previous| sequence <= previous) {
      break;
    }
    last_sequence = Some(sequence);
    let Ok(header_bytes) = serde_json::to_vec(&outbound_header) else {
      break;
    };
    if header_bytes.len() > MAX_HEADER_BYTES {
      break;
    }
    let mut outbound = Vec::with_capacity(4 + header_bytes.len() + payload.len());
    outbound.extend_from_slice(&(header_bytes.len() as u32).to_be_bytes());
    outbound.extend_from_slice(&header_bytes);
    outbound.extend_from_slice(&payload);
    if socket.send(Message::Binary(outbound.into())).await.is_err() {
      break;
    }
    if let Some(log) = &log {
      log.count_port(
        &paths,
        &deployment,
        &revision,
        "input",
        "frame",
        Some(PortObservation::Sequence(sequence)),
      );
    }
    if first_delivery {
      observe(true, "");
      first_delivery = false;
    }
  }
  let _ = socket.send(Message::Close(None)).await;
}

fn frame_header(
  header: &Value,
  run_id: &str,
  revision: &str,
  binding: &vision_bindings::Binding,
  route: &vision_bindings::OwnerRoute,
) -> Option<Value> {
  if header["run_id"] != run_id
    || header["revision"] != revision
    || header["source_path"] != route.source_path
    || !header["encoding"]
      .as_str()
      .is_some_and(|encoding| binding.encoding.accepts(encoding))
    || header["width_px"].as_u64().is_none_or(|value| value == 0)
    || header["height_px"].as_u64().is_none_or(|value| value == 0)
  {
    return None;
  }
  let sequence = header["output_sequence"].as_u64()?;
  Some(json!({"op":"frame","run_id":run_id,"revision":revision,
    "monitor_path":binding.monitor_path,"transfer_path":binding.transfer_path,
    "source_path":binding.source_path,"output_sequence":sequence,
    "sample":header["sample"],"width_px":header["width_px"],"height_px":header["height_px"],"encoding":header["encoding"]}))
}

fn subscribed_binding<'a>(
  request: &Value,
  run_id: &str,
  revision: &str,
  bindings: &'a [vision_bindings::Binding],
) -> Option<&'a vision_bindings::Binding> {
  if request["run_id"] != run_id || request["revision"] != revision {
    return None;
  }
  bindings
    .iter()
    .find(|binding| binding.frame_connected && request["monitor_path"] == binding.monitor_path)
}

async fn read_vision_packet(
  worker: &mut tokio::net::UnixStream,
  max_frame_bytes: usize,
) -> std::io::Result<(Value, Vec<u8>)> {
  let header_len = worker.read_u32().await? as usize;
  if header_len == 0 || header_len > MAX_HEADER_BYTES {
    return Err(std::io::Error::new(
      std::io::ErrorKind::InvalidData,
      "vision header too large",
    ));
  }
  let mut header = vec![0; header_len];
  worker.read_exact(&mut header).await?;
  let header: Value = serde_json::from_slice(&header)
    .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
  let frame_len = worker.read_u32().await? as usize;
  let matches_encoding = match header["encoding"].as_str() {
    Some("jpeg") => frame_len >= 4,
    Some("rgb8") => {
      header["width_px"]
        .as_u64()
        .zip(header["height_px"].as_u64())
        .filter(|(width, height)| *width > 0 && *height > 0)
        .and_then(|(width, height)| width.checked_mul(height))
        .and_then(|pixels| pixels.checked_mul(3))
        == Some(frame_len as u64)
    }
    _ => false,
  };
  if frame_len > max_frame_bytes || !matches_encoding {
    return Err(std::io::Error::new(
      std::io::ErrorKind::InvalidData,
      "invalid vision encoding or frame length",
    ));
  }
  let mut payload = vec![0; frame_len];
  worker.read_exact(&mut payload).await?;
  if header["encoding"] == "jpeg"
    && (!payload.starts_with(&[0xff, 0xd8]) || !payload.ends_with(&[0xff, 0xd9]))
  {
    return Err(std::io::Error::new(
      std::io::ErrorKind::InvalidData,
      "invalid JPEG",
    ));
  }
  Ok((header, payload))
}

#[cfg(test)]
fn accepted_frame(
  value: &Value,
  run_id: &str,
  revision: &str,
  binding: &vision_bindings::Binding,
) -> Option<Value> {
  let sample = &value["sample"];
  if value["ok"] != true
    || value["run_id"] != run_id
    || value["revision"] != revision
    || value["transfer_path"] != binding.transfer_path
    || value["source_path"] != binding.source_path
    || sample["node"] != binding.transfer_path
    || sample["output"]["port"] != "frame"
    || !sample["output"]["payload"].is_object()
  {
    return None;
  }
  Some(json!({"op":"frame","run_id":run_id,"revision":revision,
    "monitor_path":binding.monitor_path,"transfer_path":binding.transfer_path,
    "source_path":binding.source_path,"output_sequence":sample["sequence"],
    "frame":sample["output"]["payload"]}))
}

#[cfg(test)]
mod tests {
  use super::*;
  use axum::{
    body::Body,
    http::{Request, header},
  };
  use tower::ServiceExt;

  #[test]
  fn independent_vision_remains_admissible_during_consumer_degradation() {
    let mut status = json!({"state":"degraded","data_admission_open":true,"run_id_state":"known","run_id":"run","active_revision":"revision"});
    assert!(active_identity(&status));
    for state in ["stopping", "stopped", "starting"] {
      status["state"] = json!(state);
      assert!(!active_identity(&status));
    }
    status["state"] = json!("degraded");
    status["data_admission_open"] = json!(false);
    assert!(!active_identity(&status));
    status["data_admission_open"] = json!(true);
    status["run_id_state"] = json!("unknown");
    assert!(!active_identity(&status));
  }

  fn binding() -> vision_bindings::Binding {
    vision_bindings::Binding {
      monitor_path: "isos/ui/monitor/front".into(),
      frame_connected: true,
      transfer_path: "eos/hardware/camera/front".into(),
      source_path: "eos/hardware/camera/front".into(),
      label: "Front".into(),
      interval_ms: Some(200),
      single_frame: false,
      encoding: Default::default(),
      control_node: None,
      ingress_path: None,
    }
  }

  #[test]
  fn multi_eos_admission_and_frames_keep_authored_paths_outward() {
    let (saved, catalog) = vision_bindings::tests::multi_fixture();
    let graph = multi_eos::to_multi_internal(&saved).unwrap();
    let bindings = graph_bindings(&graph, &catalog).unwrap();
    assert_eq!(bindings.len(), 2);
    let binding = &bindings[1];
    let route = vision_bindings::owner_route(binding).unwrap();
    assert_eq!(route.service, "eos-secondary");
    let mut packet = json!({"run_id":"run-1", "revision":"rev-1", "source_path":route.source_path,
      "encoding":"jpeg", "width_px":1280, "height_px":720, "output_sequence":1,
      "sample":{"frame_id":"camera"}});
    let projected = frame_header(&packet, "run-1", "rev-1", binding, &route).unwrap();
    assert_eq!(projected["monitor_path"], "isos/ui/monitor/secondary");
    assert_eq!(
      projected["source_path"],
      "eos/secondary/hardware/camera/front"
    );
    assert_eq!(
      projected["transfer_path"],
      "eos/secondary/hardware/camera/front"
    );
    assert!(frame_header(&packet, "run-2", "rev-1", binding, &route).is_none());
    assert!(frame_header(&packet, "run-1", "rev-2", binding, &route).is_none());
    packet["source_path"] = json!(binding.source_path);
    assert!(frame_header(&packet, "run-1", "rev-1", binding, &route).is_none());
    packet["source_path"] = json!("eos/hardware/camera/other");
    assert!(frame_header(&packet, "run-1", "rev-1", binding, &route).is_none());
    let mut missing_route = catalog;
    missing_route["types"][0]["outputs"][0]["contract"]["version"] = json!("9");
    assert!(graph_bindings(&graph, &missing_route).is_err());
  }

  #[test]
  fn monitor_graph_rejects_conflicting_camera_encoding() {
    let (mut saved, catalog) = vision_bindings::tests::multi_fixture();
    saved["nodes"]["eos/primary/hardware/camera/front"]["settings"] =
      json!({"frame_encoding":"rgb8"});
    let monitor_path = "isos/ui/monitor/primary";
    saved["nodes"][monitor_path]["settings"] = json!({"encoding":"jpeg"});
    let graph = multi_eos::to_multi_internal(&saved).unwrap();
    assert!(
      graph_bindings(&graph, &catalog)
        .unwrap_err()
        .contains("does not match")
    );
    saved["nodes"][monitor_path]["settings"] = json!({"encoding":"rgb8"});
    let graph = multi_eos::to_multi_internal(&saved).unwrap();
    let bindings = graph_bindings(&graph, &catalog).unwrap();
    let binding = bindings
      .iter()
      .find(|binding| binding.monitor_path == monitor_path)
      .unwrap();
    assert!(binding.encoding.accepts("rgb8"));
    assert!(!binding.encoding.accepts("jpeg"));
  }

  #[test]
  fn subscription_requires_selected_monitor_and_active_fence() {
    let bindings = [binding()];
    let valid = json!({"monitor_path":"isos/ui/monitor/front","run_id":"run-1","revision":"rev-1"});
    assert!(subscribed_binding(&valid, "run-1", "rev-1", &bindings).is_some());
    let mut wrong = valid.clone();
    wrong["monitor_path"] = json!("isos/ui/monitor/other");
    assert!(subscribed_binding(&wrong, "run-1", "rev-1", &bindings).is_none());
    assert!(subscribed_binding(&valid, "run-2", "rev-1", &bindings).is_none());
    assert!(subscribed_binding(&valid, "run-1", "rev-2", &bindings).is_none());
  }

  #[test]
  fn owner_frame_requires_exact_binding_and_fence() {
    let bound = binding();
    let mut owner = json!({"ok":true,"run_id":"run-1","revision":"rev-1",
      "transfer_path":bound.transfer_path,"source_path":bound.source_path,"sample":{"node":bound.transfer_path,
      "sequence":1,"output":{"port":"frame","payload":{"data":"abc"}}}});
    let accepted = accepted_frame(&owner, "run-1", "rev-1", &bound).unwrap();
    assert_eq!(accepted["monitor_path"], "isos/ui/monitor/front");
    assert_eq!(accepted["output_sequence"], 1);
    owner["sample"]["node"] = json!("eos/hardware/camera/other");
    assert!(accepted_frame(&owner, "run-1", "rev-1", &bound).is_none());
    owner["sample"]["node"] = json!(bound.transfer_path);
    assert!(accepted_frame(&owner, "run-2", "rev-1", &bound).is_none());
    owner["source_path"] = json!("eos/hardware/camera/other");
    assert!(accepted_frame(&owner, "run-1", "rev-1", &bound).is_none());
    owner["source_path"] = json!(bound.source_path);
    owner["sample"]["output"]["port"] = json!("other");
    assert!(accepted_frame(&owner, "run-1", "rev-1", &bound).is_none());
    owner["sample"]["output"]["port"] = json!("frame");
    owner["sample"]["output"]["payload"] = Value::Null;
    assert!(accepted_frame(&owner, "run-1", "rev-1", &bound).is_none());
  }

  #[tokio::test]
  async fn binary_packet_reader_rejects_malformed_length_and_jpeg() {
    let (mut sender, mut receiver) = tokio::net::UnixStream::pair().unwrap();
    sender.write_all(&4097u32.to_be_bytes()).await.unwrap();
    assert_eq!(
      read_vision_packet(&mut receiver, 1024)
        .await
        .unwrap_err()
        .kind(),
      std::io::ErrorKind::InvalidData
    );
    let (mut sender, mut receiver) = tokio::net::UnixStream::pair().unwrap();
    sender.write_all(&19u32.to_be_bytes()).await.unwrap();
    sender.write_all(br#"{"encoding":"jpeg"}"#).await.unwrap();
    sender.write_all(&4u32.to_be_bytes()).await.unwrap();
    sender.write_all(b"nope").await.unwrap();
    assert_eq!(
      read_vision_packet(&mut receiver, 1024)
        .await
        .unwrap_err()
        .kind(),
      std::io::ErrorKind::InvalidData
    );
  }

  #[tokio::test]
  async fn reads_rgb8_bytes_without_transcoding_and_rejects_wrong_dimensions() {
    for (width, accepted) in [(2, true), (3, false)] {
      let (mut sender, mut receiver) = tokio::net::UnixStream::pair().unwrap();
      let header = serde_json::to_vec(&json!({
        "encoding":"rgb8","width_px":width,"height_px":1
      }))
      .unwrap();
      sender
        .write_all(&(header.len() as u32).to_be_bytes())
        .await
        .unwrap();
      sender.write_all(&header).await.unwrap();
      sender.write_all(&6u32.to_be_bytes()).await.unwrap();
      sender.write_all(&[0, 1, 2, 3, 4, 5]).await.unwrap();
      let result = read_vision_packet(&mut receiver, 1024).await;
      if accepted {
        let (header, rgb) = result.unwrap();
        assert_eq!(header["encoding"], "rgb8");
        assert_eq!(rgb, [0, 1, 2, 3, 4, 5]);
      } else {
        assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::InvalidData);
      }
    }
  }

  #[test]
  fn monitor_rejects_a_different_encoding() {
    use isos_builtin_nodes::ui::monitor::camera::Encoding;
    let mut binding = binding();
    binding.encoding = Encoding::Jpeg;
    let route = vision_bindings::owner_route(&binding).unwrap();
    let mut header = json!({"run_id":"run", "revision":"rev", "source_path":route.source_path,
      "encoding":"rgb8", "width_px":2, "height_px":1, "output_sequence":1});
    assert!(frame_header(&header, "run", "rev", &binding, &route).is_none());
    binding.encoding = Encoding::Any;
    assert_eq!(
      frame_header(&header, "run", "rev", &binding, &route).unwrap()["encoding"],
      "rgb8"
    );
    header["encoding"] = json!("jpeg");
    binding.encoding = Encoding::Rgb8;
    assert!(frame_header(&header, "run", "rev", &binding, &route).is_none());
  }

  #[test]
  fn graph_file_fence_rechecks_a_replaced_graph() {
    use crate::domain::graph::graph_contract::revision;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("graph.json");
    let replacement = directory.path().join("replacement.json");
    std::fs::write(&path, b"{\"example\":1}").unwrap();
    let active = revision(b"{\"example\":1}");
    let stamp = verified_graph_file(&path, &active, None).unwrap();
    assert!(verified_graph_file(&path, &active, Some(stamp)).is_some());
    std::fs::write(&replacement, b"{\"example\":2}").unwrap();
    std::fs::rename(&replacement, &path).unwrap();
    assert!(verified_graph_file(&path, &active, Some(stamp)).is_none());
  }

  #[test]
  fn subscription_ticket_requires_a_finite_admitted_image_bound() {
    assert_eq!(
      admitted_frame_limit(&json!({"max_payload_bytes":32*1024*1024})),
      Some(24 * 1024 * 1024)
    );
    for invalid in [
      Value::Null,
      json!(0),
      json!(3),
      json!(-1),
      json!(1.5),
      json!(u64::MAX),
    ] {
      assert!(admitted_frame_limit(&json!({"max_payload_bytes":invalid})).is_none());
    }
  }

  #[tokio::test]
  async fn binary_packet_reader_uses_the_admitted_bound_instead_of_a_fixed_media_cap() {
    let bound = admitted_frame_limit(&json!({"max_payload_bytes":32*1024*1024})).unwrap();
    let (mut sender, mut receiver) = tokio::net::UnixStream::pair().unwrap();
    let writer = tokio::spawn(async move {
      let mut jpeg = vec![0; 21 * 1024 * 1024];
      jpeg[..2].copy_from_slice(&[0xff, 0xd8]);
      let end = jpeg.len();
      jpeg[end - 2..].copy_from_slice(&[0xff, 0xd9]);
      sender.write_all(&19u32.to_be_bytes()).await.unwrap();
      sender.write_all(br#"{"encoding":"jpeg"}"#).await.unwrap();
      sender
        .write_all(&(jpeg.len() as u32).to_be_bytes())
        .await
        .unwrap();
      sender.write_all(&jpeg).await.unwrap();
    });
    assert_eq!(
      read_vision_packet(&mut receiver, bound)
        .await
        .unwrap()
        .1
        .len(),
      21 * 1024 * 1024
    );
    writer.await.unwrap();
    let (mut sender, mut receiver) = tokio::net::UnixStream::pair().unwrap();
    sender.write_all(&19u32.to_be_bytes()).await.unwrap();
    sender.write_all(br#"{"encoding":"jpeg"}"#).await.unwrap();
    sender
      .write_all(&((bound + 1) as u32).to_be_bytes())
      .await
      .unwrap();
    assert_eq!(
      read_vision_packet(&mut receiver, bound)
        .await
        .unwrap_err()
        .kind(),
      std::io::ErrorKind::InvalidData
    );
  }

  #[tokio::test]
  async fn stopped_run_rejects_binding_route() {
    let temp = tempfile::tempdir().unwrap();
    let app = Arc::new(App {
      paths: crate::app::config::Paths {
        config: temp.path().join("config"),
        data: temp.path().join("data"),
        runtime: temp.path().join("run"),
        qualification_projection: None,
      },
      deployment: "default".into(),
    });
    app.paths.prepare().unwrap();
    let router = super::super::router(app);
    let request = Request::builder()
      .uri("/api/isos/v1/vision/bindings")
      .header(header::HOST, "127.0.0.1:17000")
      .body(Body::empty())
      .unwrap();
    let response = router.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
  }
}
