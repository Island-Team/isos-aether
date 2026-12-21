//! Bounded framed data lane. Owner policy stays on the existing control actor.
use std::os::fd::AsRawFd;
use std::{
  collections::BTreeMap,
  fs,
  io::{self, Read, Write},
  os::unix::{
    fs::{FileTypeExt, MetadataExt, PermissionsExt},
    net::{UnixListener, UnixStream},
  },
  path::{Path, PathBuf},
  sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc,
  },
  thread::{self, JoinHandle},
  time::Duration,
};
use island_foundation::bridge::{Frame, Kind, Payload, peer_uid, receive_frame_with_limit, send_frame};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub use island_foundation::contract::INPUT_LIMIT;
use island_foundation::{contract, session};
const REPLY_LIMIT: usize = contract::EOS_REPLY_LIMIT;
const TIMEOUT: Duration = Duration::from_secs(contract::FRAME_TIMEOUT_SECONDS);

#[derive(Clone)]
pub struct Control {
  stop: Arc<AtomicBool>,
  epoch: Arc<AtomicU64>,
  clients: Arc<Mutex<BTreeMap<u64, UnixStream>>>,
  event_receipts: Arc<Mutex<BTreeMap<EventKey, EventReceipt>>>,
}
impl Control {
  pub fn fence(&self) {
    self.epoch.fetch_add(1, Ordering::AcqRel);
    if let Ok(clients) = self.clients.lock() {
      for stream in clients.values() {
        let _ = stream.shutdown(std::net::Shutdown::Both);
      }
    }
  }
  pub fn current(&self, epoch: u64) -> bool {
    !self.stop.load(Ordering::Acquire) && self.epoch.load(Ordering::Acquire) == epoch
  }
}
type EventKey = (String, String, String, String);

struct EventReceipt {
  sequence: u64,
  digest: [u8; 32],
  in_flight: bool,
  response: Option<(u16, Vec<u8>)>,
}

enum EventAdmission {
  Reserved(EventReservation),
  Replay(u16, Vec<u8>),
  Rejected(&'static str),
}

/// The same publication and route may retry after losing its acknowledgement,
/// but an uncertain or outstanding input must not execute again.
struct EventReservation {
  control: Control,
  key: EventKey,
  sequence: u64,
  previous: Option<EventReceipt>,
}

impl Control {
  fn admit_event(&self, value: &Value, bytes: &[u8]) -> io::Result<EventAdmission> {
    let key = ("source_node", "source_port", "node", "port");
    let key = (
      value[key.0].as_str().unwrap_or_default().to_owned(),
      value[key.1].as_str().unwrap_or_default().to_owned(),
      value[key.2].as_str().unwrap_or_default().to_owned(),
      value[key.3].as_str().unwrap_or_default().to_owned(),
    );
    let sequence = value["event_sequence"]
      .as_u64()
      .ok_or_else(|| invalid("event sequence missing"))?;
    let digest: [u8; 32] = Sha256::digest(bytes).into();
    let mut receipts = self
      .event_receipts
      .lock()
      .map_err(|_| invalid("event receipts unavailable"))?;
    if let Some(receipt) = receipts.get(&key) {
      if sequence < receipt.sequence || (sequence == receipt.sequence && digest != receipt.digest) {
        return Ok(EventAdmission::Rejected("stale_or_conflicting_owner_event"));
      }
      if sequence == receipt.sequence {
        if let Some((status, body)) = &receipt.response {
          return Ok(EventAdmission::Replay(*status, body.clone()));
        }
        if receipt.in_flight {
          return Err(invalid("owner event still in flight"));
        }
        return Ok(EventAdmission::Rejected("owner_event_outcome_unknown"));
      }
      if receipt.in_flight {
        return Err(invalid("previous owner event still in flight"));
      }
    }
    let previous = receipts.insert(
      key.clone(),
      EventReceipt {
        sequence,
        digest,
        in_flight: true,
        response: None,
      },
    );
    Ok(EventAdmission::Reserved(EventReservation {
      control: self.clone(),
      key,
      sequence,
      previous,
    }))
  }
}

impl EventReservation {
  /// No actor admitted the event. Restore the previous receipt, if any.
  fn release(mut self) {
    if let Ok(mut receipts) = self.control.event_receipts.lock() {
      if let Some(previous) = self.previous.take() {
        receipts.insert(self.key.clone(), previous);
      } else {
        receipts.remove(&self.key);
      }
    }
  }

  fn settle(&self, status: u16, response: Vec<u8>) {
    if let Ok(mut receipts) = self.control.event_receipts.lock() {
      if let Some(receipt) = receipts
        .get_mut(&self.key)
        .filter(|receipt| receipt.sequence == self.sequence)
      {
        receipt.in_flight = false;
        receipt.response = Some((status, response));
      }
    }
  }
}

impl Drop for EventReservation {
  fn drop(&mut self) {
    if let Ok(mut receipts) = self.control.event_receipts.lock() {
      if let Some(receipt) = receipts
        .get_mut(&self.key)
        .filter(|receipt| receipt.sequence == self.sequence)
      {
        receipt.in_flight = false;
      }
    }
  }
}

pub enum Job {
  Hello {
    metadata: Value,
    epoch: u64,
    reply: mpsc::SyncSender<Value>,
  },
  Input {
    stream: UnixStream,
    run_id: String,
    revision: String,
    epoch: u64,
  },
}
pub struct Server {
  path: PathBuf,
  pub control: Control,
  jobs: mpsc::Receiver<Job>,
  thread: Option<JoinHandle<()>>,
}
impl Server {
  pub fn bind(owner: &Path) -> io::Result<Self> {
    let mut name = owner.as_os_str().to_owned();
    name.push(".bridge");
    let path = PathBuf::from(name);
    if path.exists() {
      let info = fs::symlink_metadata(&path)?;
      if !info.file_type().is_socket() || info.uid() != unsafe { libc::geteuid() } {
        return Err(io::Error::new(
          io::ErrorKind::AlreadyExists,
          "unsafe bridge path",
        ));
      }
      match island_foundation::bridge::connect_bounded(&path, TIMEOUT) {
        Err(error) if error.kind() == io::ErrorKind::ConnectionRefused => fs::remove_file(&path)?,
        _ => {
          return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "active bridge path",
          ))
        }
      }
    }
    let listener = UnixListener::bind(&path)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    listener.set_nonblocking(true)?;
    let (sender, jobs) = mpsc::sync_channel(contract::MAX_CONNECTIONS);
    let control = Control {
      stop: Arc::new(AtomicBool::new(false)),
      epoch: Arc::new(AtomicU64::new(0)),
      clients: Arc::new(Mutex::new(BTreeMap::new())),
      event_receipts: Arc::new(Mutex::new(BTreeMap::new())),
    };
    let owner_control = control.clone();
    let thread = thread::Builder::new()
      .name("eos-bridge-listener".into())
      .spawn(move || {
        let mut workers: Vec<JoinHandle<()>> = Vec::new();
        let mut next = 0;
        while !owner_control.stop.load(Ordering::Acquire) {
          let mut index = 0;
          while index < workers.len() {
            if workers[index].is_finished() {
              let _ = workers.swap_remove(index).join();
            } else {
              index += 1;
            }
          }
          match listener.accept() {
            Ok((stream, _)) => {
              let id = next;
              next += 1;
              let Ok(mut clients) = owner_control.clients.lock() else {
                break;
              };
              if clients.len() >= contract::MAX_CONNECTIONS {
                continue;
              }
              let Ok(cancel) = stream.try_clone() else {
                continue;
              };
              clients.insert(id, cancel);
              drop(clients);
              let control = owner_control.clone();
              let sender = sender.clone();
              match thread::Builder::new()
                .name("eos-bridge-client".into())
                .spawn(move || {
                  let _ = serve_client(stream, &sender, &control);
                  if let Ok(mut clients) = control.clients.lock() {
                    clients.remove(&id);
                  }
                }) {
                Ok(worker) => workers.push(worker),
                Err(_) => {
                  if let Ok(mut clients) = owner_control.clients.lock() {
                    clients.remove(&id);
                  }
                }
              }
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
              thread::sleep(Duration::from_millis(1))
            }
            Err(_) => break,
          }
        }
        owner_control.fence();
        for worker in workers {
          let _ = worker.join();
        }
      })?;
    Ok(Self {
      path,
      control,
      jobs,
      thread: Some(thread),
    })
  }
  pub fn next(&self) -> Option<Job> {
    self.jobs.try_recv().ok()
  }
}
impl Drop for Server {
  fn drop(&mut self) {
    self.control.stop.store(true, Ordering::Release);
    self.control.fence();
    // Dropping queued actor endpoints wakes clients before joining threads.
    while self.jobs.try_recv().is_ok() {}
    if let Some(thread) = self.thread.take() {
      let _ = thread.join();
    }
    let _ = fs::remove_file(&self.path);
  }
}
fn invalid(message: &str) -> io::Error {
  io::Error::new(io::ErrorKind::InvalidData, message)
}
fn frame(kind: Kind, sequence: u64, metadata: Value, bytes: Vec<u8>) -> io::Result<Frame> {
  Ok(Frame {
    kind,
    sequence,
    metadata: serde_json::to_vec(&metadata)?,
    payload: Payload::Inline(bytes),
  })
}
fn serve_client(
  mut stream: UnixStream,
  sender: &mpsc::SyncSender<Job>,
  control: &Control,
) -> io::Result<()> {
  stream.set_read_timeout(Some(TIMEOUT))?;
  stream.set_write_timeout(Some(TIMEOUT))?;
  if peer_uid(&stream)? != unsafe { libc::geteuid() } {
    return Err(invalid("foreign bridge peer"));
  }
  let epoch = control.epoch.load(Ordering::Acquire);
  let hello =
    receive_frame_with_limit(&mut stream, INPUT_LIMIT)?.ok_or_else(|| invalid("missing hello"))?;
  let metadata: Value = serde_json::from_slice(&hello.metadata)?;
  session::PeerPair::read("hello", &metadata)?;
  let generic =
    metadata["schema_version"].as_u64() == Some(contract::OWNER_PEER_SESSION_VERSION as u64);
  let owner_session = if generic {
    Some(session::OwnerEventSession::from_hello(&hello, "eos")?)
  } else {
    if hello.kind != Kind::Hello
      || hello.sequence != 0
      || !hello.payload.as_bytes().is_empty()
      || metadata["core"] != "ei"
      || metadata["receiver"] != "eos"
    {
      return Err(invalid("invalid bridge hello"));
    }
    None
  };
  let run_id = metadata["run_id"]
    .as_str()
    .ok_or_else(|| invalid("missing run"))?
    .to_owned();
  let revision = metadata["revision"]
    .as_str()
    .ok_or_else(|| invalid("missing revision"))?
    .to_owned();
  let (reply, result) = mpsc::sync_channel(1);
  sender
    .try_send(Job::Hello {
      metadata,
      epoch,
      reply,
    })
    .map_err(|_| invalid("bridge busy"))?;
  let reply = result
    .recv_timeout(TIMEOUT)
    .map_err(|_| invalid("hello unavailable"))?;
  let accepted = reply.get("error").is_none();
  send_frame(
    &mut stream,
    &frame(
      if accepted { Kind::Ack } else { Kind::Error },
      0,
      reply,
      Vec::new(),
    )?,
  )?;
  if !accepted {
    return Ok(());
  }
  let mut sequence = 1;
  while control.current(epoch) {
    if !wait_readable(&stream, control, epoch)? {
      return Ok(());
    }
    let Some(input) = receive_frame_with_limit(&mut stream, INPUT_LIMIT)? else {
      return Ok(());
    };
    if input.sequence != sequence {
      return Err(invalid("bridge sequence mismatch"));
    }
    if input.kind == Kind::Close {
      let metadata: Value = serde_json::from_slice(&input.metadata)?;
      if metadata != json!({})
        || !input.payload.as_bytes().is_empty()
        || !matches!(input.payload, Payload::Inline(_))
      {
        return Err(invalid("invalid bridge close"));
      }
      send_frame(
        &mut stream,
        &frame(Kind::Ack, sequence, json!({}), Vec::new())?,
      )?;
      return Ok(());
    }
    let bytes = input.payload.as_bytes().to_vec();
    let value = if let Some(owner_session) = &owner_session {
      owner_session.validate_event(&input, sequence)?
    } else {
      let metadata: Value = serde_json::from_slice(&input.metadata)?;
      session::validate("data", &metadata)?;
      if input.kind != Kind::Data
        || metadata.as_object().is_none_or(|v| v.len() != 2)
        || metadata["run_id"] != run_id
        || metadata["revision"] != revision
      {
        return Err(invalid("bridge session mismatch"));
      }
      let value: Value = serde_json::from_slice(&bytes)?;
      session::validate("owner_input", &value)?;
      if value["run_id"] != run_id
        || value["revision"] != revision
        || value["op"] != "input"
        || value["core"] != "eos"
      {
        return Err(invalid("bridge input envelope mismatch"));
      }
      value
    };
    drop(input); // No borrowed mapping remains when the owner callback runs.
    let reservation = if generic {
      match control.admit_event(&value, &bytes)? {
        EventAdmission::Replay(status, body) => {
          send_frame(
            &mut stream,
            &frame(Kind::Ack, sequence, json!({"status":status}), body)?,
          )?;
          sequence = sequence
            .checked_add(1)
            .ok_or_else(|| invalid("sequence exhausted"))?;
          continue;
        }
        EventAdmission::Reserved(reservation) => Some(reservation),
        EventAdmission::Rejected(error) => {
          send_frame(
            &mut stream,
            &frame(
              Kind::Ack,
              sequence,
              json!({"status":409}),
              serde_json::to_vec(&json!({"ok":false,"error":error}))?,
            )?,
          )?;
          sequence = sequence
            .checked_add(1)
            .ok_or_else(|| invalid("sequence exhausted"))?;
          continue;
        }
      }
    } else {
      None
    };
    let (mut client, actor) = UnixStream::pair()?;
    client.set_read_timeout(Some(TIMEOUT))?;
    client.set_write_timeout(Some(TIMEOUT))?;
    actor.set_read_timeout(Some(TIMEOUT))?;
    actor.set_write_timeout(Some(TIMEOUT))?;
    if sender
      .try_send(Job::Input {
        stream: actor,
        run_id: run_id.clone(),
        revision: revision.clone(),
        epoch,
      })
      .is_err()
    {
      if let Some(reservation) = reservation {
        reservation.release();
      }
      return Err(invalid("bridge busy"));
    }
    write!(
      client,
      "POST /v1/input HTTP/1.1\r\nHost: owner\r\nContent-Length: {}\r\n\r\n",
      bytes.len()
    )?;
    client.write_all(&bytes)?;
    let mut response = Vec::new();
    client
      .take((REPLY_LIMIT + 8193) as u64)
      .read_to_end(&mut response)?;
    if response.len() > REPLY_LIMIT + 8192 {
      return Err(invalid("bridge reply too large"));
    }
    let split = response
      .windows(4)
      .position(|s| s == b"\r\n\r\n")
      .ok_or_else(|| invalid("missing owner reply"))?;
    let status = std::str::from_utf8(&response[..split])
      .ok()
      .and_then(|s| s.split_whitespace().nth(1))
      .and_then(|v| v.parse::<u16>().ok())
      .ok_or_else(|| invalid("invalid owner status"))?;
    let mut body = response[split + 4..].to_vec();
    if generic {
      let value: Value = serde_json::from_slice(&body)?;
      if status == 200 && value["ok"] == true {
        // The graph result travels on its declared output edge, not the
        // transport acceptance reply.
        body = serde_json::to_vec(&json!({"ok":true,"run_id":run_id,"revision":revision}))?;
      }
      if let Some(reservation) = reservation {
        if matches!(
          value["error"].as_str(),
          Some(
            "input_route_mismatch"
              | "input_source_untrusted"
              | "invalid_input_payload"
              | "invalid_envelope"
          )
        ) {
          reservation.release();
        } else {
          reservation.settle(status, body.clone());
        }
      }
    }
    if !control.current(epoch) {
      return Ok(());
    }
    send_frame(
      &mut stream,
      &frame(Kind::Ack, sequence, json!({"status":status}), body)?,
    )?;
    sequence = sequence
      .checked_add(1)
      .ok_or_else(|| invalid("sequence exhausted"))?;
  }
  Ok(())
}

struct CachedChannel {
  run_id: String,
  revision: String,
  channel: PeerChannel,
}

enum PeerChannel {
  Legacy(island_foundation::bridge::Channel),
  Generic(session::OwnerEventClient),
}

impl PeerChannel {
  fn control(&self) -> io::Result<UnixStream> {
    match self {
      Self::Legacy(channel) => channel.control(),
      Self::Generic(channel) => channel.control(),
    }
  }
}
/// One bounded owner pool. Cancellation controls do not share the request mutex.
#[derive(Default)]
pub struct Outgoing {
  peer: Option<session::PeerPair>,
  generic_role: Option<String>,
  event_sequence: AtomicU64,
  channels: Mutex<BTreeMap<PathBuf, CachedChannel>>,
  controls: Mutex<BTreeMap<PathBuf, UnixStream>>,
}
impl Outgoing {
  pub fn with_peer(peer: session::PeerPair) -> Self {
    Self {
      peer: Some(peer),
      ..Self::default()
    }
  }

  pub fn with_owner_peer(core: String, peer: session::PeerPair) -> Self {
    Self {
      generic_role: Some(core),
      peer: Some(peer),
      ..Self::default()
    }
  }

  pub fn peer_role(&self) -> &str {
    self.generic_role.as_deref().unwrap_or("ei")
  }

  pub fn generic(&self) -> bool {
    self.generic_role.is_some()
  }

  pub fn accepts_hello(&self, metadata: &Value) -> bool {
    let generic =
      metadata["schema_version"].as_u64() == Some(contract::OWNER_PEER_SESSION_VERSION as u64);
    generic == self.generic()
      && metadata["core"] == self.peer_role()
      && metadata["receiver"] == "eos"
      && session::PeerPair::read("hello", metadata)
        .is_ok_and(|pair| pair == self.expected_inbound_peer())
  }

  pub fn inbound_ack(&self, run_id: &str, revision: &str) -> Value {
    let metadata = session::hello_ack("eos", run_id, revision);
    match self.peer.as_ref() {
      Some(peer) if self.generic() => peer.attach_owner(metadata),
      Some(peer) => peer.attach(metadata),
      None => metadata,
    }
  }

  pub fn input_envelope(&self, mut body: Value, sequence: Option<u64>) -> Result<Value, String> {
    if self.generic() {
      body["schema_version"] = json!(contract::OWNER_EVENT_VERSION);
      body["core"] = json!(self.peer_role());
      let sequence = match sequence {
        Some(sequence) if sequence > 0 => sequence,
        _ => {
          self
            .event_sequence
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |value| {
              value.checked_add(1)
            })
            .map_err(|_| "owner_event_sequence_exhausted")?
            + 1
        }
      };
      body["event_sequence"] = json!(sequence);
    }
    Ok(body)
  }

  pub fn expected_inbound_peer(&self) -> Option<session::PeerPair> {
    self.peer.as_ref().map(session::PeerPair::reverse)
  }

  pub fn requires_peer(&self) -> bool {
    self.peer.is_some()
  }

  fn hello(&self, run_id: &str, revision: &str) -> Value {
    let metadata = session::hello("eos", "ei", run_id, revision);
    match &self.peer {
      Some(peer) => peer.attach(metadata),
      None => metadata,
    }
  }

  fn expected_ack(&self, run_id: &str, revision: &str) -> Value {
    let metadata = session::hello_ack("ei", run_id, revision);
    match self.expected_inbound_peer() {
      Some(peer) => peer.attach(metadata),
      None => metadata,
    }
  }
  pub fn close(&self) {
    if let Ok(controls) = self.controls.lock() {
      for socket in controls.values() {
        let _ = socket.shutdown(std::net::Shutdown::Both);
      }
    }
  }
  pub fn request(
    &self,
    owner: &Path,
    run_id: &str,
    revision: &str,
    bytes: &[u8],
    generation: &AtomicBool,
  ) -> Result<(), String> {
    if bytes.len() > INPUT_LIMIT {
      return Err("ei_input_quota_exceeded".into());
    }
    let mut path = owner.as_os_str().to_owned();
    path.push(".bridge");
    let path = PathBuf::from(path);
    let mut channels = self.channels.lock().map_err(|_| "ei_bridge_unavailable")?;
    if !generation.load(Ordering::Acquire) {
      return Err("ei_bridge_stopped".into());
    }
    if channels
      .get(&path)
      .is_some_and(|entry| entry.run_id != run_id || entry.revision != revision)
    {
      channels.remove(&path);
      self
        .controls
        .lock()
        .map_err(|_| "ei_bridge_unavailable")?
        .remove(&path);
    }
    if !channels.contains_key(&path) {
      if channels.len() >= contract::MAX_CONNECTIONS {
        return Err("ei_bridge_capacity_exhausted".into());
      }
      let channel = if let Some(role) = &self.generic_role {
        PeerChannel::Generic(
          session::OwnerEventClient::connect(
            &path,
            "eos",
            role,
            run_id,
            revision,
            self.peer.as_ref().ok_or("owner_peer_missing")?,
          )
          .map_err(|_| "owner_bridge_unavailable")?,
        )
      } else {
        let hello =
          serde_json::to_vec(&self.hello(run_id, revision)).map_err(|_| "ei_bridge_failed")?;
        let channel = island_foundation::bridge::Channel::connect(
          &path,
          &hello,
          contract::EI_REPLY_LIMIT,
          TIMEOUT,
        )
        .map_err(|_| "ei_bridge_unavailable")?;
        let hello: Value =
          serde_json::from_slice(channel.hello_metadata()).map_err(|_| "ei_bridge_failed")?;
        session::PeerPair::read("hello_ack", &hello).map_err(|_| "ei_bridge_incompatible")?;
        if hello != self.expected_ack(run_id, revision) {
          return Err("ei_bridge_stopped".into());
        }
        PeerChannel::Legacy(channel)
      };
      if !generation.load(Ordering::Acquire) {
        return Err("ei_bridge_stopped".into());
      }
      let cancel = channel.control().map_err(|_| "ei_bridge_unavailable")?;
      self
        .controls
        .lock()
        .map_err(|_| "ei_bridge_unavailable")?
        .insert(path.clone(), cancel);
      channels.insert(
        path.clone(),
        CachedChannel {
          run_id: run_id.into(),
          revision: revision.into(),
          channel,
        },
      );
    }
    let metadata = serde_json::to_vec(&json!({"run_id":run_id,"revision":revision}))
      .map_err(|_| "ei_bridge_failed")?;
    let result = (|| {
      if !generation.load(Ordering::Acquire) {
        return Err("ei_bridge_stopped");
      }
      let channel = &mut channels
        .get_mut(&path)
        .ok_or("ei_bridge_unavailable")?
        .channel;
      let reply = match channel {
        PeerChannel::Generic(client) => {
          let event: Value = serde_json::from_slice(bytes).map_err(|_| "owner_event_invalid")?;
          client.send(&event).map_err(|error| {
            if matches!(
              error.kind(),
              io::ErrorKind::PermissionDenied | io::ErrorKind::InvalidInput
            ) {
              "owner_event_rejected"
            } else {
              "owner_bridge_failed"
            }
          })?;
          return Ok(());
        }
        PeerChannel::Legacy(channel) => channel
          .request(&metadata, bytes, Some(contract::SHM_THRESHOLD))
          .map_err(|_| "ei_bridge_failed")?,
      };
      let metadata: Value =
        serde_json::from_slice(&reply.metadata).map_err(|_| "ei_bridge_failed")?;
      session::validate("reply", &metadata).map_err(|_| "ei_bridge_failed")?;
      let value: Value =
        serde_json::from_slice(reply.payload.as_bytes()).map_err(|_| "ei_bridge_failed")?;
      if metadata != json!({"status":200})
        || value["ok"] != true
        || value["run_id"] != run_id
        || value["revision"] != revision
      {
        return Err("ei_bridge_rejected");
      }
      Ok(())
    })();
    if result.is_err() {
      channels.remove(&path);
      self
        .controls
        .lock()
        .map_err(|_| "ei_bridge_failed")?
        .remove(&path);
    }
    result.map_err(str::to_owned)
  }
}

fn wait_readable(stream: &UnixStream, control: &Control, epoch: u64) -> io::Result<bool> {
  while control.current(epoch) {
    let mut fd = libc::pollfd {
      fd: stream.as_raw_fd(),
      events: libc::POLLIN,
      revents: 0,
    };
    // SAFETY: one live descriptor; poll writes only this initialized pollfd.
    let ready = unsafe { libc::poll(&mut fd, 1, 200) };
    if ready > 0 {
      return Ok(true);
    }
    if ready < 0 {
      let error = io::Error::last_os_error();
      if error.kind() != io::ErrorKind::Interrupted {
        return Err(error);
      }
    }
  }
  Ok(false)
}

#[cfg(test)]
mod tests {
  use super::*;
  fn generic_pair() -> session::PeerPair {
    session::PeerPair::new(
      "id1_11111111111111111111111111111111",
      "id1_22222222222222222222222222222222",
    )
    .unwrap()
  }

  #[test]
  fn generic_peer_role_and_sessions_are_exact() {
    let peer = generic_pair();
    let outgoing = Outgoing::with_owner_peer("anima".into(), peer.clone());
    let revision = "a".repeat(64);
    assert!(outgoing.accepts_hello(&session::owner_hello(
      "anima",
      "eos",
      "run_1",
      &revision,
      &peer.reverse()
    )));
    assert!(!outgoing.accepts_hello(&session::owner_hello(
      "other",
      "eos",
      "run_1",
      &revision,
      &peer.reverse()
    )));
    assert!(!outgoing.accepts_hello(&session::owner_hello(
      "anima", "eos", "run_1", &revision, &peer
    )));
    assert!(!outgoing.accepts_hello(
      &peer
        .reverse()
        .attach(session::hello("ei", "eos", "run_1", &revision))
    ));
    assert!(Outgoing::default().accepts_hello(&session::hello("ei", "eos", "run_1", &revision)));
  }

  #[test]
  fn generic_bridge_reconnect_replays_only_the_actual_receipt() {
    use std::io::{BufRead, BufReader};
    let directory = tempfile::tempdir().unwrap();
    let owner = directory.path().join("eos.sock");
    let path = directory.path().join("eos.sock.bridge");
    let server = Server::bind(&owner).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let control = server.control.clone();
    let done = stop.clone();
    let outgoing = Outgoing::with_owner_peer("anima".into(), generic_pair());
    let revision = "a".repeat(64);
    let actor_revision = revision.clone();
    let actor = thread::spawn(move || {
      let mut received = Vec::new();
      while !done.load(Ordering::Acquire) {
        match server.next() {
          Some(Job::Hello {
            metadata, reply, ..
          }) => {
            let value = if outgoing.accepts_hello(&metadata)
              && metadata["run_id"] == "run_1"
              && metadata["revision"] == actor_revision
            {
              outgoing.inbound_ack("run_1", &actor_revision)
            } else {
              json!({"error":"bridge_run_unavailable"})
            };
            reply.send(value).unwrap();
          }
          Some(Job::Input { mut stream, .. }) => {
            let mut reader = BufReader::new(&mut stream);
            let mut length = None;
            loop {
              let mut line = String::new();
              reader.read_line(&mut line).unwrap();
              if line == "\r\n" {
                break;
              }
              if let Some(value) = line.strip_prefix("Content-Length: ") {
                length = Some(value.trim().parse::<usize>().unwrap());
              }
            }
            let mut bytes = vec![0; length.unwrap()];
            reader.read_exact(&mut bytes).unwrap();
            let value: Value = serde_json::from_slice(&bytes).unwrap();
            received.push(value["event_sequence"].as_u64().unwrap());
            let body = json!({"ok":true,"run_id":"run_1","revision":actor_revision}).to_string();
            write!(
              stream,
              "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}",
              body.len(),
              body
            )
            .unwrap();
          }
          None => thread::sleep(Duration::from_millis(1)),
        }
      }
      received
    });
    let event = |sequence, payload| {
      json!({"schema_version":2,"core":"eos","op":"input","run_id":"run_1","revision":revision,
      "source_node":"anima/mission/command/execute","source_port":"action","node":"eos/hardware/browser/mcp","port":"request",
      "payload":payload,"event_sequence":sequence})
    };
    let peer = generic_pair().reverse();
    let connect = || {
      session::OwnerEventClient::connect(&path, "anima", "eos", "run_1", &revision, &peer).unwrap()
    };
    let first = event(1, "first");
    {
      let mut client = connect();
      assert_eq!(client.send(&first).unwrap()["ok"], true);
    }
    let mut client = connect();
    assert_eq!(client.send(&first).unwrap()["ok"], true);
    assert_eq!(client.send(&event(2, "second")).unwrap()["ok"], true);
    assert_eq!(
      client.send(&first).unwrap_err().kind(),
      io::ErrorKind::PermissionDenied
    );
    assert_eq!(
      client.send(&event(2, "different")).unwrap_err().kind(),
      io::ErrorKind::PermissionDenied
    );
    assert!(
      session::OwnerEventClient::connect(&path, "other", "eos", "run_1", &revision, &peer).is_err()
    );
    assert!(session::OwnerEventClient::connect(
      &path,
      "anima",
      "eos",
      "run_1",
      &revision,
      &peer.reverse()
    )
    .is_err());
    control.fence();
    assert!(client.send(&event(3, "stopped")).is_err());
    drop(client);
    stop.store(true, Ordering::Release);
    assert_eq!(actor.join().unwrap(), vec![1, 2]);
  }

  #[test]
  fn stop_during_handshake_never_submits_data() {
    let directory = tempfile::tempdir().unwrap();
    let owner = directory.path().join("ei.sock");
    let listener = UnixListener::bind(directory.path().join("ei.sock.bridge")).unwrap();
    let generation = Arc::new(AtomicBool::new(true));
    let outgoing = Arc::new(Outgoing::default());
    let (waiting, ready) = mpsc::sync_channel(1);
    let (release, released) = mpsc::sync_channel(1);
    let peer = thread::spawn(move || {
      let (mut stream, _) = listener.accept().unwrap();
      stream.set_read_timeout(Some(TIMEOUT)).unwrap();
      let hello = receive_frame_with_limit(&mut stream, INPUT_LIMIT)
        .unwrap()
        .unwrap();
      assert_eq!(hello.kind, Kind::Hello);
      waiting.send(()).unwrap();
      released.recv_timeout(TIMEOUT).unwrap();
      send_frame(
        &mut stream,
        &frame(
          Kind::Ack,
          0,
          session::hello_ack("ei", "run_1", &"a".repeat(64)),
          Vec::new(),
        )
        .unwrap(),
      )
      .unwrap();
      assert!(receive_frame_with_limit(&mut stream, INPUT_LIMIT)
        .unwrap()
        .is_none());
    });
    let worker_pool = Arc::clone(&outgoing);
    let worker_generation = Arc::clone(&generation);
    let worker = thread::spawn(move || {
      worker_pool.request(&owner, "run_1", &"a".repeat(64), b"{}", &worker_generation)
    });
    ready.recv_timeout(TIMEOUT).unwrap();
    generation.store(false, Ordering::Release);
    outgoing.close(); // Must not acquire the request mutex held by the handshake.
    release.send(()).unwrap();
    assert!(worker.join().unwrap().is_err());
    peer.join().unwrap();
  }
}

#[cfg(test)]
mod backlog_tests {
  use super::*;

  #[test]
  fn full_backlog_probe_preserves_active_socket() {
    let directory = tempfile::tempdir().unwrap();
    let owner = directory.path().join("owner.sock");
    let path = directory.path().join("owner.sock.bridge");
    let listener = UnixListener::bind(&path).unwrap();
    assert_eq!(unsafe { libc::listen(listener.as_raw_fd(), 1) }, 0);
    let mut clients = Vec::new();
    for _ in 0..2 {
      clients.push(
        island_foundation::bridge::connect_bounded(&path, Duration::from_millis(40)).unwrap(),
      );
    }
    let started = std::time::Instant::now();
    let error = match Server::bind(&owner) {
      Ok(_) => panic!("active socket replaced"),
      Err(error) => error,
    };
    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    assert!(started.elapsed() < Duration::from_millis(500));
    assert!(fs::symlink_metadata(&path).unwrap().file_type().is_socket());
    drop(clients);
    drop(listener);
  }
}
