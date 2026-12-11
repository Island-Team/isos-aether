use super::*;
use std::{
  io::ErrorKind,
  net::TcpListener,
  process::{Child, Stdio},
  sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
  },
  thread::{self, JoinHandle},
  time::{Duration, Instant},
};

fn manager(home: &Path) -> Command {
  let mut command = Command::new(env!("CARGO_BIN_EXE_isos"));
  command
    .env("ISOS_HOME", home)
    .env("HOME", home)
    .env_remove("ISOS_CONFIG")
    .env_remove("ISOS_PROFILE")
    .env_remove("ISOS_MODE")
    .env_remove("ISOS_DEPLOYMENT")
    .env("NO_PROXY", "127.0.0.1")
    .env("no_proxy", "127.0.0.1");
  command
}

struct RejectingCenter {
  url: String,
  stopped: Arc<AtomicBool>,
  connections: Arc<AtomicUsize>,
  worker: Option<JoinHandle<()>>,
}

impl RejectingCenter {
  fn new() -> Self {
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("https://{}", socket.local_addr().unwrap());
    socket.set_nonblocking(true).unwrap();
    let stopped = Arc::new(AtomicBool::new(false));
    let connections = Arc::new(AtomicUsize::new(0));
    let stop = stopped.clone();
    let requests = connections.clone();
    let worker = thread::spawn(move || {
      while !stop.load(Ordering::Relaxed) {
        match socket.accept() {
          Ok((connection, _)) => {
            requests.fetch_add(1, Ordering::Relaxed);
            // A loopback transport failure needs no network or test CA trust.
            drop(connection);
          }
          Err(error) if error.kind() == ErrorKind::WouldBlock => {
            thread::sleep(Duration::from_millis(5));
          }
          Err(error) => panic!("loopback Center listener failed: {error}"),
        }
      }
    });
    Self {
      url,
      stopped,
      connections,
      worker: Some(worker),
    }
  }

  fn connections(&self) -> usize {
    self.connections.load(Ordering::Relaxed)
  }
}

impl Drop for RejectingCenter {
  fn drop(&mut self) {
    self.stopped.store(true, Ordering::Relaxed);
    let _ = self.worker.take().unwrap().join();
  }
}

struct RunningManager(Child);

impl Drop for RunningManager {
  fn drop(&mut self) {
    let _ = self.0.kill();
    let _ = self.0.wait();
  }
}

fn assert_failed_batch(body: &Value) {
  let rows = body["sources"].as_array().unwrap();
  assert_eq!(rows.len(), 2, "{body}");
  assert_eq!(rows[0]["source"], "alpha");
  assert_eq!(rows[1]["source"], "beta");
  assert_eq!(rows[0]["index"]["source"], "alpha");
  assert_eq!(rows[0]["index"]["revision"], 7);
  assert_eq!(rows[0]["index"]["last_attempt_succeeded"], false);
  assert!(rows[0]["index"]["age_seconds"].as_u64().is_some());
  assert!(rows[1]["index"].is_null());
  for row in rows {
    assert_eq!(row["status"], "failed");
    assert_eq!(row["error"]["code"], "package_index_refresh_failed");
    assert!(
      row["error"]["message"]
        .as_str()
        .is_some_and(|message| !message.is_empty()),
      "{row}"
    );
  }
}

#[test]
fn batch_refresh_cli_reports_no_enabled_sources_and_requires_source_for_mirror() {
  let temp = tempfile::tempdir().unwrap();
  let update = |extra: &[&str]| {
    manager(temp.path())
      .args(["pkg", "index", "update"])
      .args(extra)
      .output()
      .unwrap()
  };
  assert_eq!(output(update(&[])), json!({"sources":[]}));
  assert!(!update(&["--via", "mirror"]).status.success());
}

#[test]
fn batch_refresh_cli_and_http_report_failures_without_replacing_verified_cache() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  let alpha = RejectingCenter::new();
  let beta = RejectingCenter::new();
  let gamma = RejectingCenter::new();
  fs::create_dir(home.join("config")).unwrap();
  let now = chrono::Utc::now().timestamp();
  let catalog = |source, center: &RejectingCenter| {
    seed(
      home,
      source,
      now + 3600,
      json!([{"id":"lab/camera","version":"1.0.0","description":"Test camera"}]),
    )
    .replace("https://registry.invalid", &center.url)
  };
  let beta_config = catalog("beta", &beta);
  let alpha_config = catalog("alpha", &alpha);
  let gamma_config = catalog("gamma", &gamma);
  fs::write(
    home.join("config/package-centers.toml"),
    format!(
      "{beta_config}{gamma_config}enabled = false\n{alpha_config}refresh_interval_seconds = 0\n"
    ),
  )
  .unwrap();
  let cache = home.join("data/isos/package-indices");
  fs::remove_file(cache.join("beta.v2.json")).unwrap();
  fs::remove_file(cache.join("gamma.v2.json")).unwrap();
  let cached = cache.join("alpha.v2.json");
  let carried = home.join("carried.json");
  fs::rename(&cached, &carried).unwrap();
  let imported = output(
    manager(home)
      .args(["pkg", "index", "import", "alpha"])
      .arg(&carried)
      .output()
      .unwrap(),
  );
  assert_eq!(imported["revision"], 7);
  let accepted = fs::read(&cached).unwrap();

  let cli_result = manager(home)
    .args(["pkg", "index", "update"])
    .output()
    .unwrap();
  assert!(!cli_result.status.success());
  let cli: Value = serde_json::from_slice(&cli_result.stdout).unwrap_or_else(|error| {
    panic!(
      "{error}; stdout={}; stderr={}",
      String::from_utf8_lossy(&cli_result.stdout),
      String::from_utf8_lossy(&cli_result.stderr)
    )
  });
  assert_failed_batch(&cli);
  let initial_requests = [alpha.connections(), beta.connections()];
  assert!(initial_requests.iter().all(|count| *count > 0));
  assert_eq!(gamma.connections(), 0);
  assert_eq!(fs::read(&cached).unwrap(), accepted);

  let port = TcpListener::bind("127.0.0.1:0")
    .unwrap()
    .local_addr()
    .unwrap()
    .port();
  let mut server = RunningManager(
    manager(home)
      .args(["serve", "--no-ui"])
      .env("ISOS_HTTP_PORT", port.to_string())
      .stdout(Stdio::null())
      .spawn()
      .unwrap(),
  );
  let client = reqwest::blocking::Client::builder()
    .no_proxy()
    .timeout(Duration::from_secs(5))
    .build()
    .unwrap();
  let api = format!("http://127.0.0.1:{port}/api/isos/v1");
  let deadline = Instant::now() + Duration::from_secs(10);
  while client.get(format!("{api}/system/version")).send().is_err() {
    assert!(
      Instant::now() < deadline,
      "IsOS manager did not become ready"
    );
    assert!(
      server.0.try_wait().unwrap().is_none(),
      "IsOS manager exited"
    );
    thread::sleep(Duration::from_millis(25));
  }
  let http = |origin, input: Value| {
    client
      .post(format!("{api}/packages/index/refresh"))
      .header("Origin", origin)
      .json(&input)
      .send()
      .unwrap()
  };
  assert_eq!(
    http("https://example.invalid", json!({})).status(),
    reqwest::StatusCode::FORBIDDEN
  );
  let batch = http("https://os-island.com", json!({}));
  assert_eq!(batch.status(), reqwest::StatusCode::OK);
  let batch: Value = batch.json().unwrap();
  assert_eq!(batch["ok"], true);
  assert_failed_batch(&batch["data"]);
  assert!(alpha.connections() > initial_requests[0]);
  assert!(beta.connections() > initial_requests[1]);
  assert_eq!(gamma.connections(), 0);
  assert_eq!(fs::read(&cached).unwrap(), accepted);
  let single = http("https://os-island.com", json!({"source":"alpha"}));
  assert_eq!(single.status(), reqwest::StatusCode::SERVICE_UNAVAILABLE);
  let single: Value = single.json().unwrap();
  assert_eq!(single["error"]["code"], "package_index_unavailable");

  let offline = output(query(home, &["search", "alpha", "camera"]));
  assert_eq!(offline["index"]["revision"], 7);
  assert_eq!(offline["items"][0]["id"], "lab/camera");
}
