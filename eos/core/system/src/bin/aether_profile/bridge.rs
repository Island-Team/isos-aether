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
use isos_foundation::bridge::{Frame, Kind, Payload, peer_uid, receive_frame_with_limit, send_frame};
use serde_json::{Value, json};

pub use isos_foundation::contract::INPUT_LIMIT;
use isos_foundation::{contract, session};
const REPLY_LIMIT: usize = contract::EOS_REPLY_LIMIT;
const TIMEOUT: Duration = Duration::from_secs(contract::FRAME_TIMEOUT_SECONDS);

#[derive(Clone)]
pub struct Control {
  stop: Arc<AtomicBool>,
  epoch: Arc<AtomicU64>,
  clients: Arc<Mutex<BTreeMap<u64, UnixStream>>>,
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
      match isos_foundation::bridge::connect_bounded(&path, TIMEOUT) {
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
  if hello.kind != Kind::Hello
    || hello.sequence != 0
    || !hello.payload.as_bytes().is_empty()
    || metadata["core"] != "ei"
    || metadata["receiver"] != "eos"
  {
    return Err(invalid("invalid bridge hello"));
  }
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
    let metadata: Value = serde_json::from_slice(&input.metadata)?;
    session::validate("data", &metadata)?;
    if input.kind != Kind::Data
      || metadata.as_object().is_none_or(|v| v.len() != 2)
      || metadata["run_id"] != run_id
      || metadata["revision"] != revision
    {
      return Err(invalid("bridge session mismatch"));
    }
    let bytes = input.payload.as_bytes().to_vec();
    let value: Value = serde_json::from_slice(&bytes)?;
    session::validate("owner_input", &value)?;
    if value["run_id"] != run_id
      || value["revision"] != revision
      || value["op"] != "input"
      || value["core"] != "eos"
      || value["schema_version"] != 1
    {
      return Err(invalid("bridge input envelope mismatch"));
    }
    drop(input); // No borrowed mapping remains when the owner callback runs.
    let (mut client, actor) = UnixStream::pair()?;
    client.set_read_timeout(Some(TIMEOUT))?;
    client.set_write_timeout(Some(TIMEOUT))?;
    actor.set_read_timeout(Some(TIMEOUT))?;
    actor.set_write_timeout(Some(TIMEOUT))?;
    sender
      .try_send(Job::Input {
        stream: actor,
        run_id: run_id.clone(),
        revision: revision.clone(),
        epoch,
      })
      .map_err(|_| invalid("bridge busy"))?;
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
    if !control.current(epoch) {
      return Ok(());
    }
    send_frame(
      &mut stream,
      &frame(
        Kind::Ack,
        sequence,
        json!({"status":status}),
        response[split + 4..].to_vec(),
      )?,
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
  channel: isos_foundation::bridge::Channel,
}
/// One bounded owner pool. Cancellation controls do not share the request mutex.
#[derive(Default)]
pub struct Outgoing {
  peer: Option<session::PeerPair>,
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
  pub fn available(owner: &Path) -> io::Result<bool> {
    let mut path = owner.as_os_str().to_owned();
    path.push(".bridge");
    Path::new(&path).try_exists()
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
      let hello =
        serde_json::to_vec(&self.hello(run_id, revision)).map_err(|_| "ei_bridge_failed")?;
      let channel =
        isos_foundation::bridge::Channel::connect(&path, &hello, contract::EI_REPLY_LIMIT, TIMEOUT)
          .map_err(|_| "ei_bridge_unavailable")?;
      let hello: Value =
        serde_json::from_slice(channel.hello_metadata()).map_err(|_| "ei_bridge_failed")?;
      session::PeerPair::read("hello_ack", &hello).map_err(|_| "ei_bridge_incompatible")?;
      if hello != self.expected_ack(run_id, revision) || !generation.load(Ordering::Acquire) {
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
      let reply = channels
        .get_mut(&path)
        .ok_or("ei_bridge_unavailable")?
        .channel
        .request(&metadata, bytes, Some(contract::SHM_THRESHOLD))
        .map_err(|_| "ei_bridge_failed")?;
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
      clients
        .push(isos_foundation::bridge::connect_bounded(&path, Duration::from_millis(40)).unwrap());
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
