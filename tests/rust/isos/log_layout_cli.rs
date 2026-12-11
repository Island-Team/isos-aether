//! Real manager launch boundaries; owners stay idle and no graph is run.
use std::{
  fs,
  io::{Read, Write},
  net::{TcpListener, TcpStream},
  path::{Path, PathBuf},
  process::{Child, Command, Stdio},
  time::{Duration, Instant},
};

fn process_identity(pid: u32) -> Option<(u64, bool)> {
  let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
  let fields = stat
    .rsplit_once(") ")?
    .1
    .split_whitespace()
    .collect::<Vec<_>>();
  Some((fields.get(19)?.parse().ok()?, *fields.first()? == "Z"))
}

struct Manager {
  child: Child,
  owners: std::collections::BTreeSet<(u32, u64)>,
  runtime: PathBuf,
}
impl Manager {
  fn capture_children(&mut self) {
    // Owners may daemonize before the manager health endpoint becomes ready.
    // Authenticate the isolated test socket's peer rather than relying on PPID.
    use std::os::{fd::AsRawFd, unix::net::UnixStream};
    if let Ok(entries) = fs::read_dir(&self.runtime) {
      for entry in entries.flatten() {
        let path = entry.path();
        if !path.to_string_lossy().ends_with("-owner.sock") {
          continue;
        }
        let Ok(stream) = UnixStream::connect(&path) else {
          continue;
        };
        let mut credentials: libc::ucred = unsafe { std::mem::zeroed() };
        let mut length = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        let result = unsafe {
          libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut credentials as *mut libc::ucred).cast(),
            &mut length,
          )
        };
        if result != 0 || credentials.pid <= 0 {
          continue;
        }
        let pid = credentials.pid as u32;
        let command = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
        if !command
          .split(|byte| *byte == 0)
          .any(|arg| arg == path.as_os_str().as_encoded_bytes())
        {
          continue;
        }
        if let Some((identity, false)) = process_identity(pid) {
          self.owners.insert((pid, identity));
        }
      }
    }
    let pid = self.child.id();
    if let Ok(children) = fs::read_to_string(format!("/proc/{pid}/task/{pid}/children")) {
      for child in children
        .split_whitespace()
        .filter_map(|value| value.parse::<u32>().ok())
      {
        if let Some((identity, _)) = process_identity(child) {
          self.owners.insert((child, identity));
        }
      }
    }
  }
}
impl Drop for Manager {
  fn drop(&mut self) {
    self.capture_children();
    if self.child.try_wait().ok().flatten().is_none() {
      unsafe {
        libc::kill(self.child.id() as i32, libc::SIGTERM);
      }
      let deadline = Instant::now() + Duration::from_secs(15);
      while self.child.try_wait().ok().flatten().is_none() {
        if Instant::now() >= deadline {
          let _ = self.child.kill();
          let _ = self.child.wait();
          break;
        }
        std::thread::sleep(Duration::from_millis(25));
      }
    }
    // Idle owners intentionally survive manager exit. This isolated test owns
    // their recorded PID/start identities and must retire them before relaunch.
    for (pid, identity) in &self.owners {
      if process_identity(*pid) == Some((*identity, false)) {
        unsafe {
          libc::kill(-(*pid as i32), libc::SIGTERM);
        }
      }
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    while self
      .owners
      .iter()
      .any(|(pid, identity)| process_identity(*pid) == Some((*identity, false)))
    {
      if Instant::now() >= deadline {
        for (pid, identity) in &self.owners {
          if process_identity(*pid) == Some((*identity, false)) {
            unsafe {
              libc::kill(-(*pid as i32), libc::SIGKILL);
            }
          }
        }
        break;
      }
      std::thread::sleep(Duration::from_millis(25));
    }
  }
}

fn free_port() -> u16 {
  TcpListener::bind("127.0.0.1:0")
    .unwrap()
    .local_addr()
    .unwrap()
    .port()
}

fn ready(port: u16) -> bool {
  let Ok(mut stream) = TcpStream::connect_timeout(
    &format!("127.0.0.1:{port}").parse().unwrap(),
    Duration::from_millis(100),
  ) else {
    return false;
  };
  let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
  if write!(
    stream,
    "GET /api/isos/v1/system/health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
  )
  .is_err()
  {
    return false;
  }
  let mut bytes = Vec::new();
  stream.take(65_536).read_to_end(&mut bytes).is_ok() && bytes.starts_with(b"HTTP/1.1 200")
}

fn launch(home: &Path, replace: bool, number: u8) -> (Manager, PathBuf) {
  let port = free_port();
  let mut ui_port = free_port();
  while ui_port == port {
    ui_port = free_port();
  }
  let config = home.join("config/isos.toml");
  fs::create_dir_all(config.parent().unwrap()).unwrap();
  fs::write(&config,format!("[launch]\nmode='dev'\n[server]\nhttp_port={port}\nui_port={ui_port}\n[logging]\nreplace={replace}\nlevel='info'\n")).unwrap();
  let graph = home.join("config/graph-pool/demo-mujoco.nodes.json");
  if !graph.exists() {
    fs::create_dir_all(graph.parent().unwrap()).unwrap();
    fs::write(
      &graph,
      include_bytes!("../../../config/graph-pool/demo-mujoco.nodes.json"),
    )
    .unwrap();
  }
  let binding = home.join("config/deployments/default.graph.json");
  fs::create_dir_all(binding.parent().unwrap()).unwrap();
  fs::write(binding, br#"{"pool_name":"demo-mujoco"}"#).unwrap();
  let binary = Path::new(env!("CARGO_BIN_EXE_isos"));
  let mut command = Command::new(binary);
  command
    .args(["serve", "--no-ui"])
    .env("ISOS_HOME", home)
    .env("ISOS_CONFIG", &config)
    .env("ISOS_MODE", "dev")
    .env("ISOS_LOG_REPLACE", replace.to_string())
    .env("ISOS_LOG_LEVEL", "info")
    .env("ISOS_LOG_DETAIL", "standard")
    .env("ISOS_AETHER_BIN_DIR", binary.parent().unwrap())
    .env(
      "ISOS_EI_BIN_DIR",
      Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ei/bin"),
    )
    .env_remove("ISOS_LOG_DIR")
    .env_remove("ISOS_PROFILE")
    .env_remove("ISOS_LAUNCH_ID")
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::from(
      fs::File::create(home.join(format!("launch-{number}.stderr"))).unwrap(),
    ));
  let mut manager = Manager {
    child: command.spawn().unwrap(),
    owners: Default::default(),
    runtime: home.join("data/isos/run"),
  };
  let deadline = Instant::now() + Duration::from_secs(30);
  while !ready(port) {
    manager.capture_children();
    assert!(
      manager.child.try_wait().unwrap().is_none(),
      "manager exited: {}",
      fs::read_to_string(home.join(format!("launch-{number}.stderr"))).unwrap()
    );
    assert!(Instant::now() < deadline, "manager startup timed out");
    std::thread::sleep(Duration::from_millis(50));
  }
  let client = reqwest::blocking::Client::builder()
    .timeout(Duration::from_secs(2))
    .build()
    .unwrap();
  let health_url = format!("http://127.0.0.1:{port}/api/isos/v1/system/health");
  let deadline = Instant::now() + Duration::from_secs(15);
  loop {
    let health: serde_json::Value = client
      .get(&health_url)
      .send()
      .and_then(|reply| reply.json())
      .unwrap_or_default();
    let idle = |id: &str| {
      health["data"]["owners"].as_array().is_some_and(|owners| {
        owners.iter().any(|owner| {
          owner["id"] == id
            && owner["state"] == "idle"
            && owner["run_id"].is_null()
            && owner["processes"].as_array().is_some_and(|processes| {
              processes.iter().any(|process| {
                process["id"] == "setup"
                  && process["state"] == "ready"
                  && process["pid"].as_u64().is_some()
              })
            })
        })
      })
    };
    if idle("ei") && idle("eos-primary") {
      break;
    }
    manager.capture_children();
    assert!(
      Instant::now() < deadline,
      "idle owners did not start automatically: {health}"
    );
    std::thread::sleep(Duration::from_millis(50));
  }
  for core in ["ei", "eos"] {
    let info: serde_json::Value = client
      .get(format!(
        "http://127.0.0.1:{port}/api/isos/v1/cores/setup/{core}/identity"
      ))
      .send()
      .unwrap()
      .error_for_status()
      .unwrap()
      .json()
      .unwrap();
    assert!(info["data"]["version"].as_str().is_some(), "{info}");
    assert!(info["data"]["path"].as_str().is_some(), "{info}");
  }
  let owners_url = format!("http://127.0.0.1:{port}/api/isos/v1/owners");
  assert_eq!(
    client
      .post(format!("{owners_url}/other/launch"))
      .send()
      .unwrap()
      .status(),
    reqwest::StatusCode::BAD_REQUEST
  );
  assert_eq!(
    client
      .post(format!("{owners_url}/ei/launch"))
      .header("Origin", "https://invalid.example")
      .send()
      .unwrap()
      .status(),
    reqwest::StatusCode::FORBIDDEN
  );
  let graph = home.join("config/graph-pool/demo-mujoco.nodes.json");
  let original = fs::read(&graph).unwrap();
  fs::write(&graph, b"{}").unwrap();
  let rejected = client
    .post(format!("{owners_url}/eos/launch"))
    .send()
    .unwrap();
  assert_eq!(rejected.status(), reqwest::StatusCode::SERVICE_UNAVAILABLE);
  assert!(!manager.runtime.join("eos-owner.sock").exists());
  fs::write(graph, original).unwrap();
  for core in ["ei", "eos"] {
    let reply = client
      .post(format!("{owners_url}/{core}/launch"))
      .send()
      .unwrap();
    assert!(
      reply.status().is_success(),
      "{core}: {}",
      reply.text().unwrap()
    );
  }
  let selection: serde_json::Value = serde_json::from_slice(
    &fs::read(home.join("data/isos/state/logging/default/selection.json")).unwrap(),
  )
  .unwrap();
  let directory = PathBuf::from(selection["directory"].as_str().unwrap());
  let deadline = Instant::now() + Duration::from_secs(15);
  while !directory.join("ei.jsonl").exists() || !directory.join("eos-primary.jsonl").exists() {
    assert!(
      Instant::now() < deadline,
      "owner diagnostics did not reach shared directory: {}",
      fs::read_to_string(home.join(format!("launch-{number}.stderr"))).unwrap()
    );
    std::thread::sleep(Duration::from_millis(50));
  }
  manager.capture_children();
  (manager, directory)
}

#[test]
fn managed_launches_switch_between_flat_replacement_and_retained_archives() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  let base = home.join("data/log");
  let (first, first_dir) = launch(home, false, 1);
  assert_eq!(first_dir.parent(), Some(base.as_path()));
  assert_eq!(
    fs::read_link(base.join("latest")).unwrap(),
    PathBuf::from(first_dir.file_name().unwrap())
  );
  drop(first);
  let first_log = fs::read(first_dir.join("isos.log")).unwrap();
  let (second, second_dir) = launch(home, false, 2);
  assert_ne!(first_dir, second_dir);
  assert_eq!(fs::read(first_dir.join("isos.log")).unwrap(), first_log);
  drop(second);
  fs::write(base.join("old.log"), "old diagnostics").unwrap();
  let (third, flat) = launch(home, true, 3);
  assert_eq!(flat, base);
  assert!(!base.join("old.log").exists());
  assert!(fs::symlink_metadata(base.join("latest")).is_err());
  let text = fs::read_to_string(base.join("isos.log")).unwrap();
  assert!(text.contains("@IsOS-aether-v0.2.2[INFO]["));
  assert!(!text.contains('\u{1b}'));
  assert!(!text.contains("http_request"));
  assert!(
    home
      .join("data/isos/state/logging/default/cursor-state.json")
      .exists()
  );
  assert!(!base.join("cursor-state.json").exists());
  drop(third);
}
