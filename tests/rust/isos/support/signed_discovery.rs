use super::*;
use reqwest::{StatusCode, blocking::Client};
use std::{
  net::TcpListener,
  process::{Child, Stdio},
  thread,
  time::{Duration, Instant},
};

const SOURCE: &str = "fixture";
const UUID: &str = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";

fn release(package: &str, version: &str, owner: &str, arch: &str) -> Value {
  let node = format!("{owner}.process.mock.aperture@v0.2");
  let uuid = match package {
    "camera" | "iris" => UUID,
    "opposite" => "17ed24c7-fa43-49d5-9de4-90a74915966b",
    "vision" => "18ed24c7-fa43-49d5-9de4-90a74915966b",
    _ => panic!("unknown package fixture"),
  };
  json!({
    "contract":"isos.package@v1",
    "schema_version":"0.2.3",
    "id":format!("lab/{package}"),
    "version":version,
    "kind":"component",
    "description":"Image controls",
    "source_commit":"a".repeat(40),
    "contracts":["isos.package-lineage.v1",format!("isos.package-uuid.{uuid}")],
    "assets":[{
      "os":std::env::consts::OS,"arch":arch,
      "url":format!("https://github.com/lab/{package}/releases/download/v{version}/asset.tar.gz"),
      "size_bytes":1,"sha256":"b".repeat(64)
    }],
    "node_contributions":{
      "node_types":[{
        "id":node,"core":owner,"layer":"process","group":"mock","kind":"software",
        "description":"Camera process","lifecycle":"process","capabilities":["process"],
        "settings":[],"inputs":[],"outputs":[],
        "implementation":{"kind":"managed_process","interface":"mock-v1","version":"1","lifecycle_adapter":"mock-v1"}
      }],
      "processes":[{"node_type":node,"entrypoint":"bin/mock","lifecycle_adapter":"mock-v1","args":["--socket","${socket}"],"resources":[]}]
    }
  })
}

fn import_catalog(home: &Path) {
  fs::create_dir_all(home.join("config")).unwrap();
  let now = chrono::Utc::now().timestamp();
  let host = std::env::consts::ARCH;
  let other = if host == "aarch64" {
    "x86_64"
  } else {
    "aarch64"
  };
  let mut vision = release("vision", "1.0.0", "ei", host);
  vision["node_contributions"]["data_types"] = json!([{
    "id":"lab.vision.spectrum@v1.0","version":"1.0","purpose":"Image spectrum",
    "media_type":"application/json","codec":"json_v1","schema":{"type":"object"},
    "max_payload_bytes":4096
  }]);
  let config = seed_snapshot(
    home,
    SOURCE,
    json!({
      "schema_version":2,"source_id":SOURCE,"revision":7,
      "generated_at":now-60,"expires_at":now+3600,
      "releases":[
        release("camera","1.2.0","eos",host),
        release("camera","1.10.0","eos",host),
        release("iris","1.1.0","eos",host),
        release("opposite","1.0.0","eos",other),
        vision,
        {"id":"lab/iris","version":"1.0.0","schema_version":4},
        {"id":"lab/legacy","version":"1.0.0","schema_version":4,"description":"Legacy controls"}
      ],
      "package_names":[{
        "uuid":UUID,"current_id":"lab/camera","names":["lab/camera","lab/iris"],
        "releases":[{"id":"lab/camera","version":"1.10.0"},{"id":"lab/camera","version":"1.2.0"},{"id":"lab/iris","version":"1.1.0"}]
      }]
    }),
  );
  fs::write(home.join("config/package-centers.toml"), config).unwrap();
  let carried = home.join("carried-index.json");
  fs::rename(
    home.join("data/isos/package-indices/fixture.v2.json"),
    &carried,
  )
  .unwrap();
  let imported = output(query(home, &["import", SOURCE, carried.to_str().unwrap()]));
  assert_eq!(imported["revision"], 7);
}

struct RunningManager(Child);

impl Drop for RunningManager {
  fn drop(&mut self) {
    let _ = self.0.kill();
    let _ = self.0.wait();
  }
}

fn manager(home: &Path) -> (RunningManager, Client, String) {
  let port = TcpListener::bind("127.0.0.1:0")
    .unwrap()
    .local_addr()
    .unwrap()
    .port();
  let mut server = RunningManager(
    Command::new(env!("CARGO_BIN_EXE_isos"))
      .args(["serve", "--no-ui"])
      .env("ISOS_HOME", home)
      .env("ISOS_HTTP_PORT", port.to_string())
      .env_remove("ISOS_CONFIG")
      .env_remove("ISOS_PROFILE")
      .env_remove("ISOS_MODE")
      .env_remove("ISOS_DEPLOYMENT")
      .stdout(Stdio::null())
      .spawn()
      .unwrap(),
  );
  let client = Client::builder()
    .no_proxy()
    .timeout(Duration::from_secs(5))
    .build()
    .unwrap();
  let api = format!("http://127.0.0.1:{port}/api/isos/v1");
  let deadline = Instant::now() + Duration::from_secs(10);
  while client.get(format!("{api}/system/version")).send().is_err() {
    assert!(
      Instant::now() < deadline && server.0.try_wait().unwrap().is_none(),
      "IsOS manager did not become ready"
    );
    thread::sleep(Duration::from_millis(25));
  }
  (server, client, api)
}

#[test]
fn signed_discovery_agrees_between_cli_and_http_without_a_center_connection() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  import_catalog(home);
  let search = |args: &[&str]| {
    let mut prefix = vec!["search", SOURCE];
    prefix.extend_from_slice(args);
    output(query(home, &prefix))
  };

  let first = search(&[
    "APERTURE",
    "--owner",
    "eos",
    "--contribution",
    "node",
    "--compatible-only",
    "--limit",
    "1",
  ]);
  assert_eq!(first["next_offset"], 1);
  let entry = &first["items"][0];
  assert_eq!(entry["id"], "lab/camera");
  assert_eq!(entry["version"], "1.10.0");
  assert_eq!(entry["publisher"], "lab");
  assert_eq!(entry["owners"], json!(["eos"]));
  assert!(
    entry["contributions"]
      .as_array()
      .unwrap()
      .contains(&json!("node"))
  );
  assert_eq!(entry["availability"]["state"], "compatible");

  let second = search(&[
    "IRIS",
    "--owner",
    "eos",
    "--compatible-only",
    "--offset",
    "1",
  ]);
  assert_eq!(second["items"][0]["id"], "lab/camera");
  assert_eq!(second["items"][0]["version"], "1.2.0");
  assert_eq!(second["items"][1]["id"], "lab/iris");
  assert!(second["next_offset"].is_null());
  assert_eq!(
    search(&["APERTURE", "--owner", "ei"])["items"][0]["id"],
    "lab/vision"
  );
  let typed = search(&["SPECTRUM", "--contribution", "type", "--compatible-only"]);
  assert_eq!(typed["items"][0]["id"], "lab/vision");
  assert!(
    typed["items"][0]["contributions"]
      .as_array()
      .unwrap()
      .contains(&json!("type"))
  );
  assert_eq!(
    search(&["opposite"])["items"][0]["availability"]["state"],
    "incompatible"
  );
  assert_eq!(
    search(&["legacy"])["items"][0]["availability"]["state"],
    "unknown"
  );
  assert_eq!(search(&["legacy", "--compatible-only"])["items"], json!([]));
  assert_eq!(
    search(&["", "--contribution", "adapter"])["items"],
    json!([])
  );
  assert!(
    !query(home, &["search", SOURCE, "", "--owner", "unexpected"])
      .status
      .success()
  );

  let detail = output(query(home, &["info", SOURCE, "lab/iris", "1.10.0"]));
  assert_eq!(detail["discovery"], *entry);
  assert_eq!(detail["release"]["id"], "lab/camera");
  assert_eq!(
    detail["versions"],
    json!([{"id":"lab/camera","version":"1.10.0"},{"id":"lab/camera","version":"1.2.0"},{"id":"lab/iris","version":"1.1.0"}])
  );
  assert!(
    !query(home, &["info", SOURCE, "lab/camera", "1.0.0"])
      .status
      .success()
  );
  let unattested = output(query(home, &["info", SOURCE, "lab/iris", "1.0.0"]));
  assert_eq!(unattested["release"]["id"], "lab/iris");

  let (_server, client, api) = manager(home);
  let http = |path, filters: &[(&str, &str)]| {
    client
      .get(format!("{api}/packages/{path}"))
      .header("Origin", "https://os-island.com")
      .query(filters)
      .send()
      .unwrap()
  };
  let filtered = http(
    "index",
    &[
      ("source", SOURCE),
      ("q", "APERTURE"),
      ("owner", "eos"),
      ("contribution", "node"),
      ("compatible_only", "true"),
      ("limit", "1"),
    ],
  );
  assert_eq!(filtered.status(), StatusCode::OK);
  let body: Value = filtered.json().unwrap();
  assert_eq!(body["ok"], true);
  assert_eq!(body["data"]["items"], first["items"]);
  assert_eq!(body["data"]["next_offset"], first["next_offset"]);

  let inspected = http(
    "index/release",
    &[
      ("source", SOURCE),
      ("id", "lab/iris"),
      ("version", "1.10.0"),
    ],
  );
  assert_eq!(inspected.status(), StatusCode::OK);
  let body: Value = inspected.json().unwrap();
  for field in ["release", "discovery", "versions"] {
    assert_eq!(body["data"][field], detail[field]);
  }
  let malformed = http("index", &[("source", SOURCE), ("contribution", "unknown")]);
  assert_eq!(malformed.status(), StatusCode::BAD_REQUEST);
}
