use super::{assert_success, fixture_archive_exact, output, seed_snapshot_with_key};
use super::package_manager_http::{command, manager};
use reqwest::StatusCode;
use ring::{
  rand::SystemRandom,
  signature::{Ed25519KeyPair, KeyPair},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

const UUID: &str = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";
const OTHER_UUID: &str = "17ed24c7-fa43-49d5-9de4-90a74915966b";
const SOURCE: &str = "lab-center";

fn archive(home: &Path, dir: &str, version: &str, uuid: &str) -> (Value, std::path::PathBuf) {
  let dir = home.join(dir);
  fs::create_dir(&dir).unwrap();
  fixture_archive_exact(&dir, "camera", version, uuid)
}

#[test]
fn signed_updates_agree_between_cli_and_http_without_changing_the_selected_pin() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  let config = home.join("config");
  fs::create_dir(&config).unwrap();
  let (current, current_archive) = archive(home, "current", "1.0.0", UUID);
  let (next, next_archive) = archive(home, "next", "1.0.1", UUID);
  let (wrong, wrong_archive) = archive(home, "wrong", "1.0.2", OTHER_UUID);
  let (after_gap, after_gap_archive) = archive(home, "after-gap", "1.0.3", UUID);
  let (foreign, foreign_archive) = archive(home, "foreign", "1.0.2", UUID);
  for asset in [
    next_archive,
    wrong_archive,
    after_gap_archive,
    foreign_archive,
  ] {
    fs::remove_file(asset).unwrap();
  }
  let key = || {
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap()
  };
  let main_key = key();
  let key_id = hex::encode(Sha256::digest(main_key.public_key()));
  let now = chrono::Utc::now().timestamp();
  let config_entries = seed_snapshot_with_key(
    home,
    SOURCE,
    json!({"schema_version":2,"package_names":[],"source_id":SOURCE,"revision":7,"generated_at":now-60,
      "expires_at":now+3600,"releases":[current,next,wrong,after_gap]}),
    &main_key,
  ) + &seed_snapshot_with_key(
    home,
    "alternate",
    json!({"schema_version":2,"package_names":[],"source_id":"alternate","revision":8,"generated_at":now-60,
      "expires_at":now+3600,"releases":[foreign]}),
    &key(),
  );
  fs::write(config.join("package-centers.toml"), config_entries).unwrap();
  let cli = |args: &[&str]| command(home).args(args).output().unwrap();
  let cache = home.join("data/isos/package-indices/lab-center.v2.json");
  let carried = home.join("carried.json");
  fs::rename(&cache, &carried).unwrap();
  let imported = output(cli(&[
    "pkg",
    "index",
    "import",
    SOURCE,
    carried.to_str().unwrap(),
  ]));
  assert_eq!(imported["revision"], 7);

  let install = [
    "pkg",
    "install",
    "lab/camera@1.0.0",
    "--center",
    SOURCE,
    "--uuid-store",
    "--asset",
    current_archive.to_str().unwrap(),
  ];
  let preview = cli(&install);
  assert!(!preview.status.success());
  let plan: Value = serde_json::from_slice(&preview.stdout)
    .unwrap_or_else(|err| panic!("{err}: {}", String::from_utf8_lossy(&preview.stderr)));
  assert_eq!(plan["download_bytes"], 0);
  assert_success(cli(
    &[
      install.as_slice(),
      &["--approve-plan", plan["approval"].as_str().unwrap()],
    ]
    .concat(),
  ));

  let store = home.join("data/isos/state/packages");
  let profile = home.join("fixture-profile");
  assert_success(cli(&[
    "profile",
    "create",
    "fixture",
    "--path",
    profile.to_str().unwrap(),
    "--store",
    store.to_str().unwrap(),
  ]));
  let graph = home.join("camera.nodes.json");
  fs::write(
    &graph,
    json!({
      "version":"0.2.2","robot":{"id":"r","name":"Robot"},"eos_instances":{"primary":{}},
      "nodes":{"isos/process/service/camera":{"node_type":"isos.process.service.camera@v0.1",
        "package":{"id":"lab/camera","version":"1.0.0"}}},
      "requirements":{"isos_min_inclusive":"0.2.2","isos_max_exclusive":"0.2.3",
        "packages":{"lab/camera":"1.0.0"}}
    })
    .to_string(),
  )
  .unwrap();
  let bind = [
    "pkg",
    "bind-lineage",
    "--graph",
    graph.to_str().unwrap(),
    "--uuid-store",
    "--center",
    SOURCE,
  ];
  let preview = output(cli(&bind));
  output(cli(
    &[
      bind.as_slice(),
      &["--revision", preview["previous_revision"].as_str().unwrap()],
    ]
    .concat(),
  ));
  assert_success(
    command(home)
      .env_remove("ISOS_HOME")
      .args([
        "--profile",
        "fixture",
        "pkg",
        "sync",
        "--graph",
        graph.to_str().unwrap(),
      ])
      .output()
      .unwrap(),
  );

  let slot = store.join(".identity-v1").join(UUID);
  let tracked = [
    graph,
    profile.join("config/package-selections.json"),
    slot.join("authority.json"),
    slot.join("1.0.0/receipt.json"),
    cache.clone(),
  ];
  let before: Vec<_> = tracked.iter().map(|path| fs::read(path).unwrap()).collect();
  let (_manager, client, api) = manager(home);
  let list = || output(cli(&["pkg", "update", "--signed"]));
  let read_api = || {
    let response = client
      .get(format!("{api}/packages/updates/signed"))
      .send()
      .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body: Value = response.json().unwrap();
    assert_eq!(body["ok"], true, "{body}");
    body["data"].clone()
  };
  let result = list();
  let info = output(cli(&[
    "pkg",
    "index",
    "info",
    SOURCE,
    "lab/camera",
    "1.0.1",
  ]));
  let release_sha256 = info["receipt_manifest_sha256"].as_str().unwrap();
  assert_eq!(read_api(), result);
  assert_eq!(result["rows"].as_array().unwrap().len(), 1);
  assert_eq!(
    result["rows"][0],
    json!({
      "id":"lab/camera","version":"1.0.0","source":SOURCE,"key_id":key_id,
      "package_uuid":UUID,"uuid_store":true,"status":"available",
      "candidate":{"id":"lab/camera","version":"1.0.1","release_sha256":release_sha256},
      "profiles":["fixture"]
    })
  );
  for (path, expected) in tracked.iter().zip(&before) {
    assert_eq!(&fs::read(path).unwrap(), expected, "{}", path.display());
  }
  assert!(!slot.join("1.0.1").exists());
  assert!(!slot.join("1.0.2").exists());
  assert!(!slot.join("1.0.3").exists());
  assert!(!store.join(".identity-v1").join(OTHER_UUID).exists());
  let candidate_preview: Value = client
    .post(format!("{api}/packages/preview-download"))
    .json(&json!({"id":UUID,"version":"1.0.1","center":SOURCE,"uuid_store":true}))
    .send()
    .unwrap()
    .error_for_status()
    .unwrap()
    .json()
    .unwrap();
  assert_eq!(
    candidate_preview["data"]["preview"]["release_sha256"],
    release_sha256
  );
  assert!(!slot.join("1.0.1").exists());

  seed_snapshot_with_key(
    home,
    SOURCE,
    json!({"schema_version":2,"package_names":[],"source_id":SOURCE,"revision":7,"generated_at":now-60,
      "expires_at":now-1,"releases":[current,next,wrong,after_gap]}),
    &main_key,
  );
  let expired = list();
  assert_eq!(expired, read_api());
  assert_eq!(expired["rows"][0]["status"], "index_unavailable");
  assert!(expired["rows"][0]["candidate"].is_null());

  fs::remove_file(cache).unwrap();
  let missing = list();
  assert_eq!(missing, read_api());
  let row = &missing["rows"][0];
  assert_eq!(row["status"], "index_unavailable");
  assert!(row["candidate"].is_null());
  assert_eq!(row["profiles"], json!(["fixture"]));
  for (path, expected) in tracked.iter().zip(&before).take(4) {
    assert_eq!(&fs::read(path).unwrap(), expected, "{}", path.display());
  }
}
