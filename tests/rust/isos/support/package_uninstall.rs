use super::{
  assert_success, fixture_archive_exact, output,
  package_manager_http::{command, manager},
  seed,
};
use reqwest::StatusCode;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;

#[test]
fn reviewed_uninstall_rechecks_profile_references_and_exact_receipt() {
  const ID: &str = "lab/camera";
  const UUID: &str = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";
  const VERSION: &str = "1.0.0";
  const SOURCE: &str = "uninstall-center";

  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  let config = home.join("config");
  fs::create_dir(&config).unwrap();
  let (release, archive) = fixture_archive_exact(home, "camera", VERSION, UUID);
  let expiry = chrono::Utc::now().timestamp() + 1800;
  fs::write(
    config.join("package-centers.toml"),
    seed(home, SOURCE, expiry, json!([release])),
  )
  .unwrap();
  let cli = |args: &[&str]| command(home).args(args).output().unwrap();
  let pin = format!("{ID}@{VERSION}");
  for uuid_store in [false, true] {
    let mut args = vec![
      "pkg",
      "install",
      &pin,
      "--center",
      SOURCE,
      "--asset",
      archive.to_str().unwrap(),
    ];
    if uuid_store {
      args.push("--uuid-store");
    }
    let preview = cli(&args);
    assert!(!preview.status.success());
    let plan: Value = serde_json::from_slice(&preview.stdout)
      .unwrap_or_else(|err| panic!("{err}: {}", String::from_utf8_lossy(&preview.stderr)));
    assert_eq!(plan["download_bytes"], 0);
    args.extend(["--approve-plan", plan["approval"].as_str().unwrap()]);
    assert_success(cli(&args));
  }

  let store = home.join("data/isos/state/packages");
  let named_receipt = store.join(ID).join(VERSION).join("receipt.json");
  let uuid_dir = store.join(".identity-v1").join(UUID);
  let uuid_receipt = uuid_dir.join(VERSION).join("receipt.json");
  let authority = uuid_dir.join("authority.json");
  let original_named = fs::read(&named_receipt).unwrap();
  let original_uuid = fs::read(&uuid_receipt).unwrap();
  let original_authority = fs::read(&authority).unwrap();

  let (_manager, client, api) = manager(home);
  let post = |action, body: &Value, expected| {
    let response = client
      .post(format!("{api}/packages/{action}"))
      .json(body)
      .send()
      .unwrap();
    let status = response.status();
    let payload: Value = response.json().unwrap();
    assert_eq!(status, expected, "{payload}");
    assert_eq!(payload["ok"], status.is_success(), "{payload}");
    payload
  };
  let preview =
    |selection: &Value| post("uninstall-preview", selection, StatusCode::OK)["data"].clone();
  let named = json!({"id":ID,"version":VERSION});
  let uuid = json!({"id":ID,"version":VERSION,"package_uuid":UUID});
  let named_review = preview(&named);
  let uuid_review = preview(&uuid);
  assert_eq!(named_review["id"], ID);
  assert_eq!(named_review["version"], VERSION);
  assert!(named_review["package_uuid"].is_null());
  assert_eq!(uuid_review["id"], ID);
  assert_eq!(uuid_review["version"], VERSION);
  assert_eq!(uuid_review["package_uuid"], UUID);
  assert_eq!(
    named_review["receipt_sha256"],
    hex::encode(Sha256::digest(&original_named))
  );
  assert_eq!(
    uuid_review["receipt_sha256"],
    hex::encode(Sha256::digest(&original_uuid))
  );
  assert_ne!(named_review["approval"], uuid_review["approval"]);
  assert_eq!(fs::read(&named_receipt).unwrap(), original_named);
  assert_eq!(fs::read(&uuid_receipt).unwrap(), original_uuid);
  assert_eq!(fs::read(&authority).unwrap(), original_authority);

  let uninstall = |selection: &Value, review: &Value, expected| {
    let mut request = selection.clone();
    request["approval"] = json!(review["approval"].as_str().unwrap());
    post("uninstall", &request, expected)
  };
  uninstall(&named, &uuid_review, StatusCode::CONFLICT);
  uninstall(&uuid, &named_review, StatusCode::CONFLICT);
  assert_eq!(fs::read(&named_receipt).unwrap(), original_named);
  assert_eq!(fs::read(&uuid_receipt).unwrap(), original_uuid);

  // Change the receipt's encoding while keeping its verified fields identical.
  let mut updated_named = original_named.clone();
  updated_named.push(b'\n');
  fs::write(&named_receipt, &updated_named).unwrap();
  uninstall(&named, &named_review, StatusCode::CONFLICT);
  assert_eq!(fs::read(&named_receipt).unwrap(), updated_named);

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
  let graph_path = home.join("camera.nodes.json");
  let mut graph = json!({
    "version":"0.2.1","robots":{"r":{"name":"Robot"}},"eos_instances":{"primary":{"robot_id":"r"}},
    "nodes":{"isos/process/service/camera":{
      "node_type":"isos.process.service.camera@v0.1","package":{"id":ID,"version":VERSION}
    }},
    "requirements":{"isos_min_inclusive":"0.2.2","isos_max_exclusive":"0.2.3","packages":{ID:VERSION}}
  });
  fs::write(&graph_path, graph.to_string()).unwrap();
  let graph_path = graph_path.to_str().unwrap();
  let bind = [
    "pkg",
    "bind-lineage",
    "--graph",
    graph_path,
    "--uuid-store",
    "--center",
    SOURCE,
  ];
  let binding = output(cli(&bind));
  output(cli(
    &[
      bind.as_slice(),
      &["--revision", binding["previous_revision"].as_str().unwrap()],
    ]
    .concat(),
  ));
  let sync = || {
    assert_success(
      command(home)
        .env_remove("ISOS_HOME")
        .args(["--profile", "fixture", "pkg", "sync", "--graph", graph_path])
        .output()
        .unwrap(),
    )
  };
  sync();
  let selected = profile.join("config/package-selections.json");
  let original_selection = fs::read(&selected).unwrap();

  post("uninstall-preview", &uuid, StatusCode::CONFLICT);
  uninstall(&uuid, &uuid_review, StatusCode::CONFLICT);
  assert_eq!(fs::read(&uuid_receipt).unwrap(), original_uuid);
  assert_eq!(fs::read(&selected).unwrap(), original_selection);

  let named_review = preview(&named);
  assert_eq!(
    named_review["receipt_sha256"],
    hex::encode(Sha256::digest(updated_named))
  );
  assert_eq!(
    uninstall(&named, &named_review, StatusCode::OK)["data"],
    json!({"removed":true})
  );
  assert!(!named_receipt.exists());
  post("uninstall-preview", &named, StatusCode::NOT_FOUND);
  assert_eq!(fs::read(&uuid_receipt).unwrap(), original_uuid);

  graph["nodes"] = json!({});
  graph["requirements"]["packages"] = json!({});
  fs::write(graph_path, graph.to_string()).unwrap();
  sync();
  let uuid_review = preview(&uuid);
  assert_eq!(
    uninstall(&uuid, &uuid_review, StatusCode::OK)["data"],
    json!({"removed":true})
  );
  assert!(!uuid_receipt.exists());
  assert_eq!(fs::read(authority).unwrap(), original_authority);
  assert!(archive.is_file());
  post("uninstall-preview", &uuid, StatusCode::NOT_FOUND);
}
