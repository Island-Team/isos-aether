use base64::{Engine, engine::general_purpose::STANDARD};
use ring::{
  rand::SystemRandom,
  signature::{Ed25519KeyPair, KeyPair},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
  fs,
  path::Path,
  process::{Command, Output},
};

#[cfg(target_os = "linux")]
#[path = "support/alias_qualification.rs"]
mod alias_qualification;

#[path = "support/origin_transfer.rs"]
mod origin_transfer;

#[path = "support/package_index_batch.rs"]
mod package_index_batch;

#[path = "support/package_center_sources.rs"]
mod package_center_sources;

#[path = "support/package_manager_http.rs"]
mod package_manager_http;

#[path = "support/package_uninstall.rs"]
mod package_uninstall;

#[path = "support/signed_discovery.rs"]
mod signed_discovery;

#[path = "support/signed_updates.rs"]
mod signed_updates;

fn query(home: &Path, args: &[&str]) -> Output {
  Command::new(env!("CARGO_BIN_EXE_isos"))
    .args(["pkg", "index"])
    .args(args)
    .env("ISOS_HOME", home)
    .env_remove("ISOS_CONFIG")
    .env_remove("ISOS_PROFILE")
    .output()
    .unwrap()
}

fn assert_success(command: Output) -> Output {
  assert!(
    command.status.success(),
    "{}",
    String::from_utf8_lossy(&command.stderr)
  );
  command
}

fn output(command: Output) -> Value {
  serde_json::from_slice(&assert_success(command).stdout).unwrap()
}

fn seed(home: &Path, source: &str, expiry: i64, releases: Value) -> String {
  seed_snapshot(
    home,
    source,
    json!({
      "schema_version":2,"package_names":[],"source_id":source,"revision":7,"generated_at":expiry-3600,
      "expires_at":expiry,"releases":releases,
    }),
  )
}

fn seed_snapshot(home: &Path, source: &str, snapshot: Value) -> String {
  let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
  let key = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
  seed_snapshot_with_key(home, source, snapshot, &key)
}

fn seed_snapshot_with_key(
  home: &Path,
  source: &str,
  snapshot: Value,
  key: &Ed25519KeyPair,
) -> String {
  let cache = home.join("data/isos/package-indices");
  fs::create_dir_all(&cache).unwrap();
  assert_eq!(snapshot["schema_version"], 2);
  fs::write(
    cache.join(format!("{source}.v2.json")),
    signed_envelope(&snapshot, key).to_string(),
  )
  .unwrap();
  source_config(source, key)
}

fn source_config(source: &str, key: &Ed25519KeyPair) -> String {
  format!(
    "[[sources]]\nid = \"{source}\"\nurl = \"https://registry.invalid\"\npublic_key = \"{}\"\nnamespaces = [\"lab\"]\n",
    hex::encode(key.public_key())
  )
}

fn signed_envelope(document: &Value, key: &Ed25519KeyPair) -> Value {
  let bytes = serde_json::to_vec(document).unwrap();
  json!({"success":true,"data":{
    "algorithm":"ed25519","key_id":hex::encode(Sha256::digest(key.public_key())),
    "payload":STANDARD.encode(&bytes),"signature":STANDARD.encode(key.sign(&bytes)),
  }})
}

#[test]
fn verifies_one_exact_signed_publisher_transfer_offline() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  fs::create_dir(home.join("config")).unwrap();
  let uuid = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";
  let now = chrono::Utc::now().timestamp();
  let statement = json!({
    "contract":"isos.package-publisher-transfer@v1","source_id":"fixture","issued_at":now,
    "expires_at":now+7200,"transfer":{"uuid":uuid,"revision":1,
      "request_id":"17ed24c7-fa43-49d5-9de4-90a74915966b",
      "from_id":"lab/camera","to_id":"partner/stereo",
      "from_source_url":"https://github.com/lab/mono.camera",
      "to_source_url":"https://github.com/partner/stereo",
      "approved_at":now-60,"terms_sha256":"b".repeat(64)}
  });
  let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
  let key = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
  fs::write(
    home.join("config/package-centers.toml"),
    source_config("fixture", &key),
  )
  .unwrap();
  let file = home.join("transfer.json");
  fs::write(&file, signed_envelope(&statement, &key).to_string()).unwrap();
  let inspect = |revision| {
    query(
      home,
      &[
        "transfer",
        "fixture",
        uuid,
        revision,
        "--statement",
        file.to_str().unwrap(),
      ],
    )
  };
  assert_eq!(output(inspect("1")), statement);
  assert!(!inspect("2").status.success());
  let mut envelope: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
  let mut modified = statement;
  modified["transfer"]["to_id"] = json!("lab/redirected");
  envelope["data"]["payload"] = json!(STANDARD.encode(modified.to_string()));
  fs::write(&file, envelope.to_string()).unwrap();
  let rejected = inspect("1");
  assert!(!rejected.status.success());
  assert!(String::from_utf8_lossy(&rejected.stderr).contains("invalid package index signature"));
}

#[test]
fn package_index_offline_search_preserves_source_expiry_and_legacy_releases() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  fs::create_dir(home.join("config")).unwrap();
  let now = chrono::Utc::now().timestamp();
  let config = seed(
    home,
    "expired",
    now - 10,
    json!([
      {"id":"lab/camera","version":"0.2.9","schema_version":4,"description":"Legacy image driver"},
      {"id":"lab/camera","version":"0.2.10","schema_version":"0.2.3","description":"Image driver"},
      {"id":"lab/motor","version":"1.0.0","description":"Motor control"},
    ]),
  );
  let other = seed(
    home,
    "other",
    now + 1800,
    json!([
      {"id":"lab/camera","version":"0.2.9","schema_version":1,"description":"Other source"},
    ]),
  );
  fs::write(home.join("config/package-centers.toml"), config + &other).unwrap();

  let first = output(query(home, &["search", "expired", "IMAGE", "--limit", "1"]));
  assert_eq!(first["index"]["source"], "expired");
  assert_eq!(first["index"]["revision"], 7);
  assert_eq!(first["index"]["expired"], true);
  assert_eq!(first["items"][0]["version"], "0.2.10");
  assert_eq!(first["next_offset"], 1);
  let second = output(query(
    home,
    &[
      "search", "expired", "image", "--limit", "1", "--offset", "1",
    ],
  ));
  assert_eq!(second["items"][0]["version"], "0.2.9");
  assert!(second["next_offset"].is_null());
  let old = output(query(home, &["info", "expired", "lab/camera", "0.2.9"]));
  assert_eq!(old["release"]["schema_version"], 4);
  assert_eq!(old["index"]["expired"], true);
  let different = output(query(home, &["info", "other", "lab/camera", "0.2.9"]));
  assert_eq!(different["release"]["schema_version"], 1);
  assert_eq!(different["index"]["expired"], false);
  assert!(
    !query(home, &["info", "other", "lab/camera", "0.2.10"])
      .status
      .success()
  );
  assert!(
    !query(home, &["info", "expired", "lab/camera", "latest"])
      .status
      .success()
  );
  assert!(!query(home, &["search", "unconfigured"]).status.success());
}

fn fixture_archive(dir: &Path, name: &str) -> (Value, std::path::PathBuf) {
  let uuid = match name {
    "dep" => "16ecf74b-ff53-4eb3-a849-1f49b2ead970",
    "root" => "17ed24c7-fa43-49d5-9de4-90a74915966b",
    "offline" => "18ed24c7-fa43-49d5-9de4-90a74915966b",
    _ => panic!("unexpected fixture name"),
  };
  fixture_archive_with_uuid(dir, name, uuid)
}

fn fixture_archive_with_uuid(dir: &Path, name: &str, uuid: &str) -> (Value, std::path::PathBuf) {
  fixture_archive_exact(dir, name, "1.0.0", uuid)
}

fn fixture_archive_exact(
  dir: &Path,
  name: &str,
  version: &str,
  uuid: &str,
) -> (Value, std::path::PathBuf) {
  fixture_archive_contents(dir, name, version, uuid, false)
}

fn fixture_archive_contents(
  dir: &Path,
  name: &str,
  version: &str,
  uuid: &str,
  with_config: bool,
) -> (Value, std::path::PathBuf) {
  let archive = dir.join(format!("{name}.tar.gz"));
  let file = fs::File::create(&archive).unwrap();
  let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
    file,
    flate2::Compression::fast(),
  ));
  let mut append = |path, bytes: &[u8]| {
    let mut header = tar::Header::new_gnu();
    header.set_size(bytes.len() as u64);
    header.set_mode(0o600);
    header.set_cksum();
    tar.append_data(&mut header, path, bytes).unwrap();
  };
  append("payload.txt", name.as_bytes());
  let lineage = json!({"contract":"isos.package-lineage.v1","id":format!("lab/{name}"),"version":version,"uuid":uuid}).to_string();
  append("package-lineage.json", lineage.as_bytes());
  let config = with_config.then(|| {
    let text = json!({"en":"Setting","cn":"设置"});
    let descriptor = json!({
      "contract":"isos.package-config@v1","schema_version":"0.1.0",
      "sections":[
        {"id":"package","label":text,"description":text,"fields":[
          {"name":"id","type":"string","required":true,"label":text,"description":text}
        ]},
        {"id":"host","label":text,"description":text,"fields":[
          {"name":"gain","type":"integer","required":true,"min":1,"max":10,"label":text,"description":text}
        ]}
      ]
    }).to_string();
    let template = format!("[package]\nid = 'lab/{name}'\n[host]\ngain = 1\n");
    append("descriptor.json", descriptor.as_bytes());
    append("package.toml", template.as_bytes());
    json!({"descriptor":"descriptor.json","template":"package.toml",
      "descriptor_sha256":hex::encode(Sha256::digest(descriptor.as_bytes())),
      "template_sha256":hex::encode(Sha256::digest(template.as_bytes()))})
  });
  tar.into_inner().unwrap().finish().unwrap();
  let bytes = fs::read(&archive).unwrap();
  let mut manifest = json!({
    "contract":"isos.package@v1","schema_version":"0.2.3","id":format!("lab/{name}"),
    "version":version,"kind":"component","source_commit":"a".repeat(40),
    "contracts":["isos.package-lineage.v1",format!("isos.package-uuid.{uuid}")],
    "node_contributions":{},"dependencies":[],"assets":[{
      "os":std::env::consts::OS,"arch":std::env::consts::ARCH,"size_bytes":bytes.len(),
      "sha256":hex::encode(Sha256::digest(bytes)),
      "url":format!("https://github.com/lab/{name}/releases/download/v{version}/{name}.tar.gz")
    }]
  });
  if let Some(config) = config {
    manifest["package_config"] = config;
  }
  (manifest, archive)
}

#[test]
fn signed_uuid_slots_isolate_same_named_releases_and_pin_center_authority() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  let uuid_a = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";
  let uuid_b = "17ed24c7-fa43-49d5-9de4-90a74915966b";
  let archive_a = home.join("archive-a");
  let archive_b = home.join("archive-b");
  let copied = home.join("copied-archive");
  for dir in [&archive_a, &archive_b, &copied, &home.join("config")] {
    fs::create_dir(dir).unwrap();
  }
  let (a, asset_a) = fixture_archive_contents(&archive_a, "camera", "1.0.0", uuid_a, true);
  let (b, asset_b) = fixture_archive_contents(&archive_b, "camera", "1.0.0", uuid_b, true);
  let (later, later_asset) = fixture_archive_exact(&copied, "camera", "2.0.0", uuid_a);
  let expires = chrono::Utc::now().timestamp() + 1800;
  let config_file = home.join("config/package-centers.toml");
  fs::write(
    &config_file,
    seed(home, "lab-a", expires, json!([a, later]))
      + &seed(home, "lab-b", expires, json!([b]))
      + &seed(home, "copied", expires, json!([a, later])),
  )
  .unwrap();
  let cli = |args: &[&str]| {
    Command::new(env!("CARGO_BIN_EXE_isos"))
      .arg("pkg")
      .args(args)
      .env("ISOS_HOME", home)
      .env("PATH", "")
      .env_remove("ISOS_CONFIG")
      .env_remove("ISOS_PROFILE")
      .output()
      .unwrap()
  };
  let install = |center: &str, asset: &Path, uuid_store: bool| {
    let mut args = vec![
      "install",
      "lab/camera@1.0.0",
      "--center",
      center,
      "--asset",
      asset.to_str().unwrap(),
    ];
    if uuid_store {
      args.push("--uuid-store");
    }
    let preview = cli(&args);
    assert!(!preview.status.success());
    let plan: Value = serde_json::from_slice(&preview.stdout)
      .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&preview.stderr)));
    assert_eq!(plan["download_bytes"], 0);
    assert_eq!(plan["uuid_store"].as_bool().unwrap_or(false), uuid_store);
    assert_eq!(plan["center"]["source"], center);
    args.extend(["--approve-plan", plan["approval"].as_str().unwrap()]);
    let installed = cli(&args);
    assert!(
      installed.status.success(),
      "{}",
      String::from_utf8_lossy(&installed.stderr)
    );
  };
  install("lab-a", &asset_a, false);
  let package_store = home.join("data/isos/state/packages");
  let named = package_store.join("lab/camera/1.0.0");
  let named_receipt = fs::read(named.join("receipt.json")).unwrap();
  let named_payload = fs::read(named.join("package-lineage.json")).unwrap();
  let copied_first = cli(&[
    "install",
    "lab/camera@2.0.0",
    "--center",
    "copied",
    "--uuid-store",
    "--asset",
    later_asset.to_str().unwrap(),
  ]);
  assert!(!copied_first.status.success());
  assert!(String::from_utf8_lossy(&copied_first.stderr).contains("by a named receipt"));
  install("lab-a", &asset_a, true);
  install("lab-b", &asset_b, true);

  let pool = home.join("data/graph-pool");
  fs::create_dir_all(&pool).unwrap();
  let bind = |label: &str, center: &str| {
    let file = pool.join(format!("{label}.nodes.json"));
    fs::write(&file, json!({
      "version":"0.2.2","robot":{"id":"r","name":"Robot"},"eos_instances":{"primary":{}},
      "nodes":{"isos/process/service/camera":{"node_type":"isos.process.service.camera@v0.1",
        "package":{"id":"lab/camera","version":"1.0.0"}}},
      "requirements":{"isos_min_inclusive":"0.2.2","isos_max_exclusive":"0.2.3","packages":{"lab/camera":"1.0.0"}}
    }).to_string()).unwrap();
    let args = [
      "bind-lineage",
      "--graph",
      file.to_str().unwrap(),
      "--uuid-store",
      "--center",
      center,
    ];
    let preview = output(cli(&args));
    let args = [
      args.as_slice(),
      &["--revision", preview["previous_revision"].as_str().unwrap()],
    ]
    .concat();
    output(cli(&args));
    let revision = hex::encode(Sha256::digest(fs::read(&file).unwrap()));
    (file, revision)
  };
  let (graph_a, revision_a) = bind("camera-a", "lab-a");
  let (graph_b, revision_b) = bind("camera-b", "lab-b");

  let target = pool.join("camera-upgrade.nodes.json");
  let original_graph = fs::read(&graph_a).unwrap();
  fs::write(&target, &original_graph).unwrap();
  let draft = home.join("upgrade-draft.nodes.json");
  let target = target.to_str().unwrap();
  let draft_path = draft.to_str().unwrap();
  fs::write(&draft, &original_graph).unwrap();
  let switch = cli(&[
    "bind-lineage",
    "--graph",
    target,
    "--from-draft",
    draft_path,
    "--uuid-store",
    "--center",
    "lab-b",
  ]);
  assert!(!switch.status.success());
  assert!(String::from_utf8_lossy(&switch.stderr).contains("changes the UUID selected"));
  assert_eq!(fs::read(target).unwrap(), original_graph);

  let later = [
    "install",
    "lab/camera@2.0.0",
    "--center",
    "lab-a",
    "--uuid-store",
    "--asset",
    later_asset.to_str().unwrap(),
  ];
  let preview = cli(&later);
  assert!(!preview.status.success());
  let plan: Value = serde_json::from_slice(&preview.stdout).unwrap();
  let later = [
    later.as_slice(),
    &["--approve-plan", plan["approval"].as_str().unwrap()],
  ]
  .concat();
  assert_success(cli(&later));
  let mut candidate: Value = serde_json::from_slice(&original_graph).unwrap();
  candidate["nodes"]["isos/process/service/camera"]["package"]["version"] = json!("2.0.0");
  fs::write(&draft, candidate.to_string()).unwrap();
  let upgrade = [
    "bind-lineage",
    "--graph",
    target,
    "--from-draft",
    draft_path,
    "--uuid-store",
    "--center",
    "lab-a",
  ];
  let proposal = output(cli(&upgrade));
  assert_eq!(proposal["previous_revision"], revision_a);
  assert_eq!(
    proposal["package_lineage"]["packages"]["lab/camera"]["version"],
    "2.0.0"
  );
  assert_eq!(
    proposal["package_lineage"]["packages"]["lab/camera"]["uuid"],
    uuid_a
  );
  let stale = [
    upgrade.as_slice(),
    &["--revision", &revision_a, "--draft-revision", "bad-draft"],
  ]
  .concat();
  assert!(!cli(&stale).status.success());
  assert_eq!(fs::read(target).unwrap(), original_graph);
  let confirmed = [
    upgrade.as_slice(),
    &[
      "--revision",
      &revision_a,
      "--draft-revision",
      proposal["draft_revision"].as_str().unwrap(),
    ],
  ]
  .concat();
  assert_eq!(output(cli(&confirmed))["written"], true);
  let updated: Value = serde_json::from_slice(&fs::read(target).unwrap()).unwrap();
  assert_eq!(updated["requirements"]["packages"]["lab/camera"], "2.0.0");

  for (pin, asset) in [
    ("lab/camera@1.0.0", &asset_a),
    ("lab/camera@2.0.0", &later_asset),
  ] {
    let rejected = cli(&[
      "install",
      pin,
      "--center",
      "copied",
      "--uuid-store",
      "--asset",
      asset.to_str().unwrap(),
    ]);
    assert!(!rejected.status.success());
    let stderr = String::from_utf8_lossy(&rejected.stderr);
    assert!(stderr.contains("already bound to Center lab-a"), "{stderr}");
  }

  fs::remove_file(config_file).unwrap();
  fs::remove_dir_all(home.join("data/isos/package-indices")).unwrap();
  let uuid_pin_a = format!("{uuid_a}@1.0.0");
  let uuid_pin_b = format!("{uuid_b}@1.0.0");
  let config_output = |pin: &str| {
    let shown = cli(&["config", "show", pin]);
    assert!(
      shown.status.success(),
      "{}",
      String::from_utf8_lossy(&shown.stderr)
    );
    String::from_utf8(shown.stdout).unwrap()
  };
  let original = config_output(&uuid_pin_a);
  let revision = hex::encode(Sha256::digest(
    original.strip_suffix('\n').unwrap().as_bytes(),
  ));
  let draft = home.join("camera-config.toml");
  fs::write(&draft, original.replace("gain = 1", "gain = 8")).unwrap();
  let import = cli(&[
    "config",
    "import",
    &uuid_pin_a,
    draft.to_str().unwrap(),
    "--revision",
    &revision,
  ]);
  assert!(
    import.status.success(),
    "{}",
    String::from_utf8_lossy(&import.stderr)
  );
  assert!(config_output(&uuid_pin_a).contains("gain = 8"));
  assert_eq!(config_output(&uuid_pin_b), original);
  assert_eq!(config_output("lab/camera@1.0.0"), original);
  assert_eq!(
    output(cli(&["config", "check", &uuid_pin_a]))["valid"],
    true
  );
  let after_import = config_output(&uuid_pin_a);
  let revision = hex::encode(Sha256::digest(
    after_import.strip_suffix('\n').unwrap().as_bytes(),
  ));
  let import = |gain: i32| {
    let path = home.join(format!("camera-concurrent-{gain}.toml"));
    fs::write(
      &path,
      after_import.replace("gain = 8", &format!("gain = {gain}")),
    )
    .unwrap();
    cli(&[
      "config",
      "import",
      &uuid_pin_a,
      path.to_str().unwrap(),
      "--revision",
      &revision,
    ])
  };
  let (first, second) = std::thread::scope(|scope| {
    let first = scope.spawn(|| import(9));
    let second = scope.spawn(|| import(10));
    (first.join().unwrap(), second.join().unwrap())
  });
  assert_ne!(first.status.success(), second.status.success());
  let failed = if first.status.success() {
    second
  } else {
    first
  };
  assert!(String::from_utf8_lossy(&failed.stderr).contains("revision mismatch"));
  fs::write(&draft, original.replace("gain = 1", "gain = 11")).unwrap();
  assert!(
    !cli(&["config", "validate", &uuid_pin_a, draft.to_str().unwrap()])
      .status
      .success()
  );

  // A profile may share the store but selects one exact UUID per package.
  // Begin with the legacy profile format and switch selection through Sync.
  fs::write(
    home.join("config/profile.json"),
    json!({
      "name":"test","home":home,"store":package_store
    })
    .to_string(),
  )
  .unwrap();
  let selection_file = home.join("config/package-selections.json");
  fs::write(&selection_file, br#"{"lab/camera":"1.0.0"}"#).unwrap();
  let generation = home.join("data/isos/state/generated/default");
  fs::create_dir_all(&generation).unwrap();
  let marker = generation.join("selection.json");
  let sync = |graph: &Path| assert_success(cli(&["sync", "--graph", graph.to_str().unwrap()]));
  let check = |name: &str, revision: &str| {
    cli(&[
      "config",
      "check",
      "lab/camera@1.0.0",
      "--graph",
      name,
      "--graph-revision",
      revision,
    ])
  };
  fs::write(&marker, b"{}").unwrap();
  assert!(!check("camera-a", &revision_a).status.success());
  sync(&graph_a);
  assert!(!marker.exists());
  assert_eq!(output(check("camera-a", &revision_a))["valid"], true);
  assert!(!check("camera-b", &revision_b).status.success());
  fs::write(&marker, b"{}").unwrap();
  sync(&graph_b);
  assert!(!marker.exists());
  assert_eq!(output(check("camera-b", &revision_b))["valid"], true);
  assert!(!check("camera-a", &revision_a).status.success());
  let selected: Value = serde_json::from_slice(&fs::read(selection_file).unwrap()).unwrap();
  assert_eq!(selected["packages"]["lab/camera"]["uuid"], uuid_b);
  let receipts = output(cli(&["identity", "list"]));
  assert_eq!(receipts.as_array().unwrap().len(), 3);
  for (index, (uuid, center)) in [(uuid_a, "lab-a"), (uuid_b, "lab-b")]
    .into_iter()
    .enumerate()
  {
    let receipt = output(cli(&["identity", "verify", uuid, "1.0.0"]));
    assert_eq!(receipt, receipts[2 * index]);
    assert_eq!(receipt["schema_version"], 3);
    assert_eq!(receipt["id"], "lab/camera");
    assert_eq!(receipt["version"], "1.0.0");
    assert_eq!(receipt["package_uuid"], uuid);
    assert_eq!(receipt["center"]["source"], center);
    let version_dir = package_store.join(".identity-v1").join(uuid).join("1.0.0");
    let stored =
      serde_json::from_slice::<Value>(&fs::read(version_dir.join("package-lineage.json")).unwrap())
        .unwrap();
    assert_eq!(stored["uuid"], uuid);
  }
  assert_ne!(receipts[0]["asset_sha256"], receipts[2]["asset_sha256"]);
  assert_eq!(receipts[1]["version"], "2.0.0");
  let legacy = output(cli(&["list", "--json"]));
  assert_eq!(legacy.as_array().unwrap().len(), 1);
  assert_eq!(legacy[0]["id"], "lab/camera");
  assert_eq!(fs::read(named.join("receipt.json")).unwrap(), named_receipt);
  assert_eq!(
    fs::read(named.join("package-lineage.json")).unwrap(),
    named_payload
  );

  fs::write(
    package_store
      .join(".identity-v1")
      .join(uuid_a)
      .join("1.0.0/payload.txt"),
    "tampered",
  )
  .unwrap();
  assert!(
    !cli(&["identity", "verify", uuid_a, "1.0.0"])
      .status
      .success()
  );
  assert_eq!(
    output(cli(&["identity", "verify", uuid_b, "1.0.0"])),
    receipts[2]
  );
}

#[test]
fn uuid_removal_protects_exact_dependencies_profiles_and_active_runs() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  let a = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";
  let b = "17ed24c7-fa43-49d5-9de4-90a74915966b";
  let dependent = "18ed24c7-fa43-49d5-9de4-90a74915966b";
  let legacy = "19ed24c7-fa43-49d5-9de4-90a74915966b";
  let incoming = home.join("other");
  fs::create_dir(&incoming).unwrap();
  fs::create_dir(home.join("config")).unwrap();
  let (manifest_a, asset_a) = fixture_archive_with_uuid(home, "camera", a);
  let (manifest_b, asset_b) = fixture_archive_with_uuid(&incoming, "camera", b);
  let (mut parent, parent_asset) = fixture_archive_with_uuid(home, "filter", dependent);
  parent["schema_version"] = json!("0.2.4");
  parent["dependencies"] = json!([{"id":"lab/camera","version":"1.0.0","uuid":a}]);
  let (mut old, old_asset) = fixture_archive_with_uuid(home, "legacy-filter", legacy);
  old["dependencies"] = json!([{"id":"lab/camera","version":"1.0.0"}]);
  let expiry = chrono::Utc::now().timestamp() + 1800;
  fs::write(
    home.join("config/package-centers.toml"),
    seed(home, "lab-a", expiry, json!([manifest_a, parent, old]))
      + &seed(home, "lab-b", expiry, json!([manifest_b]))
      + &seed(home, "copy", expiry, json!([manifest_b])),
  )
  .unwrap();

  let command = |profile, args: &[&str]| {
    let mut command = Command::new(env!("CARGO_BIN_EXE_isos"));
    command
      .env("XDG_DATA_HOME", home.join("xdg-data"))
      .env("XDG_CONFIG_HOME", home.join("xdg-config"))
      .env("XDG_RUNTIME_DIR", home.join("xdg-run"))
      .env("PATH", "")
      .env_remove("ISOS_HOME")
      .env_remove("ISOS_PROFILE")
      .env_remove("ISOS_CONFIG");
    if profile {
      command.args(["--profile", "lab"]);
    } else {
      command.env("ISOS_HOME", home);
    }
    command.args(args).output().unwrap()
  };
  let install = |id: &str, source: &str, asset: &Path, uuid_store: bool| {
    let mut args = vec![
      "pkg",
      "install",
      id,
      "--center",
      source,
      "--asset",
      asset.to_str().unwrap(),
    ];
    if uuid_store {
      args.push("--uuid-store");
    }
    let preview = command(false, &args);
    assert!(!preview.status.success());
    let plan: Value = serde_json::from_slice(&preview.stdout)
      .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&preview.stderr)));
    args.extend(["--approve-plan", plan["approval"].as_str().unwrap()]);
    assert_success(command(false, &args));
  };
  let remove = |profile, uuid| command(profile, &["pkg", "identity", "remove", uuid, "1.0.0"]);
  let blocked = |result: Output, reason: &str| {
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
      !result.status.success() && stderr.contains(reason),
      "{stderr}"
    );
  };

  install("lab/camera@1.0.0", "lab-a", &asset_a, false);
  install("lab/camera@1.0.0", "lab-a", &asset_a, true);
  install("lab/camera@1.0.0", "lab-b", &asset_b, true);
  install("lab/filter@1.0.0", "lab-a", &parent_asset, true);
  install("lab/legacy-filter@1.0.0", "lab-a", &old_asset, true);
  blocked(
    remove(false, b),
    "required by installed package lab/legacy-filter",
  );
  assert_eq!(output(remove(false, legacy))["removed"], true);
  blocked(remove(false, a), "required by installed package lab/filter");

  let store = home.join("data/isos/state/packages");
  let profile = home.join("lab-profile");
  output(command(
    false,
    &[
      "profile",
      "create",
      "lab",
      "--path",
      profile.to_str().unwrap(),
      "--store",
      store.to_str().unwrap(),
    ],
  ));
  let graph_path = home.join("camera.nodes.json");
  let graph = json!({
    "version":"0.2.2","robot":{"id":"r","name":"Robot"},"eos_instances":{"primary":{}},
    "nodes":{"isos/process/service/camera":{
      "node_type":"isos.process.service.camera@v0.1","package":{"id":"lab/camera","version":"1.0.0"}
    }},
    "requirements":{"isos_min_inclusive":"0.2.2","isos_max_exclusive":"0.2.3","packages":{"lab/camera":"1.0.0"}}
  });
  fs::write(&graph_path, graph.to_string()).unwrap();
  let bind = [
    "pkg",
    "bind-lineage",
    "--graph",
    graph_path.to_str().unwrap(),
    "--uuid-store",
    "--center",
    "lab-a",
  ];
  let preview = output(command(false, &bind));
  let bind = [
    bind.as_slice(),
    &["--revision", preview["previous_revision"].as_str().unwrap()],
  ]
  .concat();
  output(command(false, &bind));
  let bound_graph = fs::read(&graph_path).unwrap();
  let sync = ["pkg", "sync", "--graph", graph_path.to_str().unwrap()];
  assert_success(command(true, &sync));
  blocked(remove(false, a), "selected by profile lab");
  blocked(remove(true, a), "selected by profile lab");
  assert_eq!(output(remove(false, b))["removed"], true);
  let b_store = store.join(".identity-v1").join(b);
  assert!(!b_store.join("1.0.0").exists());
  assert!(b_store.join("authority.json").is_file());
  blocked(
    command(
      false,
      &[
        "pkg",
        "install",
        "lab/camera@1.0.0",
        "--center",
        "copy",
        "--uuid-store",
        "--asset",
        asset_b.to_str().unwrap(),
      ],
    ),
    "already bound to Center lab-b",
  );
  assert!(store.join("lab/camera/1.0.0/receipt.json").exists());

  let mut empty = graph;
  empty["nodes"] = json!({});
  empty["requirements"]["packages"] = json!({});
  fs::write(&graph_path, empty.to_string()).unwrap();
  assert_success(command(true, &sync));
  assert_eq!(output(remove(false, dependent))["removed"], true);

  let run = profile.join("data/isos/run/default.owner-run.json");
  fs::create_dir_all(run.parent().unwrap()).unwrap();
  let packages = json!([{"id":"lab/camera","version":"1.0.0","package_uuid":a}]);
  fs::write(&run, json!({"package_inventory":packages}).to_string()).unwrap();
  blocked(remove(false, a), "active or interrupted deployment default");
  fs::remove_file(run).unwrap();

  // The current generation references this slot even if the saved graph has no pin.
  let saved = profile.join("data/graph-pool/demo.nodes.json");
  fs::create_dir_all(saved.parent().unwrap()).unwrap();
  fs::write(&saved, empty.to_string()).unwrap();
  let revision = hex::encode(Sha256::digest(fs::read(&saved).unwrap()));
  let generation = "b".repeat(64);
  let root = profile.join("data/isos/state/generated/default");
  let published = root.join("v2").join(&revision).join(&generation);
  fs::create_dir_all(&published).unwrap();
  let marker = root.join("selection.json");
  fs::write(
    &marker,
    json!({"entries":{revision:{"generation":generation}}}).to_string(),
  )
  .unwrap();
  fs::write(
    published.join("manifest.json"),
    json!({"packages":packages}).to_string(),
  )
  .unwrap();
  blocked(remove(false, a), "referenced by an applied deployment");

  // A generation produced before inventory rows carried a UUID uses its exact saved revision.
  fs::write(&saved, &bound_graph).unwrap();
  let revision = hex::encode(Sha256::digest(&bound_graph));
  let published = root.join("v2").join(&revision).join(&generation);
  fs::create_dir_all(&published).unwrap();
  fs::write(
    &marker,
    json!({"entries":{revision:{"generation":generation}}}).to_string(),
  )
  .unwrap();
  fs::write(
    published.join("manifest.json"),
    json!({"packages":[{"id":"lab/camera","version":"1.0.0"}]}).to_string(),
  )
  .unwrap();
  blocked(remove(false, a), "referenced by an applied deployment");
  fs::remove_file(marker).unwrap();

  output(command(false, &["pkg", "identity", "verify", a, "1.0.0"]));
  fs::remove_file(home.join("config/package-centers.toml")).unwrap();
  assert_eq!(output(remove(false, a))["removed"], true);
  assert_eq!(
    output(command(false, &["pkg", "identity", "list"])),
    json!([])
  );
  assert!(store.join("lab/camera/1.0.0/receipt.json").exists());
}

#[test]
fn signed_name_history_installs_the_original_exact_package_offline() {
  const UUID: &str = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  fs::create_dir(home.join("config")).unwrap();
  let (old, archive) = fixture_archive_exact(home, "old-name", "1.0.0", UUID);
  let (new, _) = fixture_archive_exact(home, "new-name", "2.0.0", UUID);
  // This older release advertises the same UUID, but it has no recorded
  // publication attestation in the Center's signed history.
  let unbound_dir = home.join("unbound-archive");
  fs::create_dir(&unbound_dir).unwrap();
  let (unbound, unbound_archive) = fixture_archive_exact(&unbound_dir, "old-name", "0.9.0", UUID);
  let now = chrono::Utc::now().timestamp();
  let config = seed_snapshot(
    home,
    "lab",
    json!({
      "schema_version":2,"source_id":"lab","revision":8,"generated_at":now-10,
      "expires_at":now+1800,"releases":[unbound,old,new],"package_names":[{
        "uuid":UUID,"current_id":"lab/new-name","names":["lab/new-name","lab/old-name"],
        "releases":[{"id":"lab/new-name","version":"2.0.0"},{"id":"lab/old-name","version":"1.0.0"}]
      }]
    }),
  );
  fs::write(home.join("config/package-centers.toml"), config).unwrap();
  let run = |args: &[&str]| {
    Command::new(env!("CARGO_BIN_EXE_isos"))
      .args(["pkg"])
      .args(args)
      .env("ISOS_HOME", home)
      .env("PATH", "")
      .env_remove("ISOS_CONFIG")
      .env_remove("ISOS_PROFILE")
      .output()
      .unwrap()
  };
  let search = output(run(&["index", "search", "lab", "lab/new-name"]));
  let hits = search["items"].as_array().unwrap();
  assert!(
    hits
      .iter()
      .any(|item| item["id"] == "lab/old-name" && item["version"] == "1.0.0")
  );
  assert!(
    hits
      .iter()
      .any(|item| item["id"] == "lab/new-name" && item["version"] == "2.0.0")
  );
  assert!(!hits.iter().any(|item| item["version"] == "0.9.0"));

  let info = |id, version| run(&["index", "info", "lab", id, version]);
  assert_eq!(output(info("lab/new-name", "1.0.0"))["release"], old);
  assert_eq!(
    output(info("lab/old-name", "2.0.0"))["release"]["id"],
    "lab/new-name"
  );
  assert_eq!(
    output(info("lab/old-name", "0.9.0"))["release"]["id"],
    "lab/old-name"
  );
  assert!(!info("lab/new-name", "0.9.0").status.success());

  let args = [
    "install",
    "lab/new-name@1.0.0",
    "--center",
    "lab",
    "--asset",
    archive.to_str().unwrap(),
  ];
  let preview = run(&args);
  assert!(!preview.status.success());
  let plan: Value = serde_json::from_slice(&preview.stdout)
    .unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&preview.stderr)));
  assert_eq!(plan["download_bytes"], 0);
  assert_eq!(plan["packages"][0]["id"], "lab/old-name");
  assert_eq!(plan["packages"][0]["release"]["id"], old["id"]);
  assert_eq!(plan["packages"][0]["release"]["assets"], old["assets"]);
  let uuid_pin = format!("{UUID}@1.0.0");
  let preview_from_uuid = run(&[
    "install",
    &uuid_pin,
    "--center",
    "lab",
    "--asset",
    archive.to_str().unwrap(),
  ]);
  assert!(!preview_from_uuid.status.success());
  let uuid_plan: Value =
    serde_json::from_slice(&preview_from_uuid.stdout).unwrap_or_else(|error| {
      panic!(
        "{error}: {}",
        String::from_utf8_lossy(&preview_from_uuid.stderr)
      )
    });
  assert_eq!(uuid_plan["packages"][0]["id"], "lab/old-name");
  assert_eq!(uuid_plan["packages"][0]["version"], "1.0.0");
  let unbound_uuid_pin = format!("{UUID}@0.9.0");
  let unbound_uuid = run(&[
    "install",
    &unbound_uuid_pin,
    "--center",
    "lab",
    "--asset",
    unbound_archive.to_str().unwrap(),
  ]);
  assert!(!unbound_uuid.status.success());
  assert!(
    unbound_uuid.stdout.is_empty(),
    "unattested UUID lookup created a plan"
  );
  let approved = [
    args.as_slice(),
    &["--approve-plan", plan["approval"].as_str().unwrap()],
  ]
  .concat();
  let installed = run(&approved);
  assert!(
    installed.status.success(),
    "{}",
    String::from_utf8_lossy(&installed.stderr)
  );
  let listed = output(run(&["list", "--json"]));
  assert_eq!(listed.as_array().unwrap().len(), 1);
  assert_eq!(listed[0]["id"], "lab/old-name");
  assert_eq!(listed[0]["package_uuid"], UUID);
  let store = home.join("data/isos/state/packages/lab");
  assert_eq!(
    fs::read(store.join("old-name/1.0.0/payload.txt")).unwrap(),
    b"old-name"
  );
  assert!(!store.join("new-name/1.0.0").exists());

  let exact = [
    "install",
    "lab/old-name@0.9.0",
    "--center",
    "lab",
    "--asset",
    unbound_archive.to_str().unwrap(),
  ];
  let preview = run(&exact);
  assert!(!preview.status.success());
  let plan: Value = serde_json::from_slice(&preview.stdout)
    .unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&preview.stderr)));
  let approved = [
    exact.as_slice(),
    &["--approve-plan", plan["approval"].as_str().unwrap()],
  ]
  .concat();
  let installed = run(&approved);
  assert!(
    installed.status.success(),
    "{}",
    String::from_utf8_lossy(&installed.stderr)
  );
  assert!(store.join("old-name/0.9.0/receipt.json").is_file());

  let consumer = home.join("consumer");
  let created = run(&[
    "new",
    "lab/consumer",
    "--interface",
    "isos_node_v1",
    "--output",
    consumer.to_str().unwrap(),
  ]);
  assert!(
    created.status.success(),
    "{}",
    String::from_utf8_lossy(&created.stderr)
  );
  let expected = json!({"id":"lab/old-name","version":"1.0.0","uuid":UUID});
  assert_eq!(
    output(run(&[
      "dep",
      "add",
      "lab/new-name",
      "--version",
      "1.0.0",
      "--center",
      "lab",
      "--source",
      consumer.to_str().unwrap(),
    ])),
    expected
  );
  let written: Value =
    toml::from_str(&fs::read_to_string(consumer.join("isos-package.toml")).unwrap()).unwrap();
  assert_eq!(
    serde_json::to_value(&written["dependencies"][0]).unwrap(),
    expected
  );
}

#[test]
fn signed_uuid_dependency_alias_preserves_exact_offline_closure() {
  use std::os::unix::fs::PermissionsExt;

  const CHILD: &str = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";
  const ROOT: &str = "17ed24c7-fa43-49d5-9de4-90a74915966b";
  const OTHER: &str = "18ed24c7-fa43-49d5-9de4-90a74915966b";
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  let config = home.join("config");
  let bins = home.join("bin");
  fs::create_dir(&config).unwrap();
  fs::create_dir(&bins).unwrap();
  let fetched = home.join("fetched");
  let curl = bins.join("curl");
  fs::write(
    &curl,
    r#"#!/bin/sh
set -eu
for arg in "$@"; do
  if [ "${next:-}" = yes ]; then out=$arg; next=no; fi
  if [ "$arg" = --output ]; then next=yes; fi
  case "$arg" in
    https://github.com/lab/new-name/releases/download/v2.0.0/new-name.tar.gz) file=new-name;;
    https://github.com/lab/root/releases/download/v1.0.0/root.tar.gz) file=root;;
  esac
done
printf '%s\n' "$file" >> "$PACKAGE_FIXTURE_FETCHED"
/bin/cp "$PACKAGE_FIXTURE_DIR/$file.tar.gz" "$out"
"#,
  )
  .unwrap();
  fs::set_permissions(&curl, fs::Permissions::from_mode(0o700)).unwrap();

  let (child, _) = fixture_archive_exact(home, "new-name", "2.0.0", CHILD);
  let (mut parent, _) = fixture_archive_exact(home, "root", "1.0.0", ROOT);
  let (other, _) = fixture_archive_exact(home, "other", "2.0.0", OTHER);
  let dependencies = json!([{"id":"lab/old-name","version":"2.0.0","uuid":CHILD}]);
  parent["schema_version"] = json!("0.2.4");
  parent["dependencies"] = dependencies.clone();
  let mut wrong_uuid = parent.clone();
  wrong_uuid["dependencies"][0]["uuid"] = json!(OTHER);
  // A legacy indexed row can share a historically reserved name. Its exact
  // pin must be rejected if its UUID differs from the edge's UUID.
  let (conflict, _) = fixture_archive_exact(home, "old-name", "2.0.0", OTHER);
  let now = chrono::Utc::now().timestamp();
  let signed = |source, releases| {
    seed_snapshot(
      home,
      source,
      json!({
        "schema_version":2,"source_id":source,"revision":8,"generated_at":now-10,
        "expires_at":now+1800,"releases":releases,"package_names":[{
          "uuid":CHILD,"current_id":"lab/new-name","names":["lab/new-name","lab/old-name"],
          "releases":[{"id":"lab/new-name","version":"2.0.0"}]
        }]
      }),
    )
  };
  let centers = config.join("package-centers.toml");
  fs::write(
    &centers,
    signed("lab", json!([parent, child]))
      + &signed("wrong-uuid", json!([wrong_uuid, child, other]))
      + &signed("conflict", json!([parent, child, conflict])),
  )
  .unwrap();
  let run_at = |manager_home: &Path, args: &[&str], allow_fixture_fetch: bool| {
    Command::new(env!("CARGO_BIN_EXE_isos"))
      .arg("pkg")
      .args(args)
      .env("ISOS_HOME", manager_home)
      .env_remove("ISOS_CONFIG")
      .env_remove("ISOS_PROFILE")
      .env(
        "PATH",
        if allow_fixture_fetch {
          bins.as_path()
        } else {
          Path::new("")
        },
      )
      .env("PACKAGE_FIXTURE_DIR", home)
      .env("PACKAGE_FIXTURE_FETCHED", &fetched)
      .output()
      .unwrap()
  };
  let run = |args: &[&str], allow_fixture_fetch: bool| run_at(home, args, allow_fixture_fetch);
  for (source, diagnostic) in [
    ("wrong-uuid", "no signed name binding"),
    ("conflict", "requires UUID"),
  ] {
    assert_success(run(&["index", "info", source, "lab/root", "1.0.0"], false));
    let rejected = run(
      &[
        "install",
        "lab/root@1.0.0",
        "--center",
        source,
        "--uuid-store",
      ],
      true,
    );
    assert!(!rejected.status.success());
    let stderr = String::from_utf8_lossy(&rejected.stderr);
    assert!(stderr.contains(diagnostic), "{stderr}");
    assert!(
      rejected.stdout.is_empty(),
      "invalid edge produced an approval plan"
    );
  }
  assert!(!fetched.exists());

  let request = [
    "install",
    "lab/root@1.0.0",
    "--center",
    "lab",
    "--uuid-store",
  ];
  let preview = run(&request, false);
  assert!(!preview.status.success());
  let plan: Value = serde_json::from_slice(&preview.stdout)
    .unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&preview.stderr)));
  let aliases = json!({"lab/old-name":"lab/new-name"});
  assert_eq!(plan["packages"][0]["id"], "lab/new-name");
  assert_eq!(plan["packages"][0]["version"], "2.0.0");
  assert_eq!(plan["packages"][1]["id"], "lab/root");
  assert_eq!(plan["packages"][1]["release"]["dependencies"], dependencies);
  assert_eq!(plan["packages"][1]["dependency_aliases"], aliases);
  let approved = [
    request.as_slice(),
    &["--approve-plan", plan["approval"].as_str().unwrap()],
  ]
  .concat();
  assert_success(run(&approved, true));
  assert_eq!(fs::read_to_string(&fetched).unwrap(), "new-name\nroot\n");
  let receipt = output(run(&["identity", "verify", ROOT, "1.0.0"], false));
  assert_eq!(receipt["dependency_aliases"], aliases);
  let store = home.join("data/isos/state/packages/.identity-v1");
  let root_archive = store.join(ROOT).join("1.0.0");
  let archived: Value =
    serde_json::from_slice(&fs::read(root_archive.join("release.json")).unwrap()).unwrap();
  assert_eq!(archived["dependencies"], dependencies);

  let graph_path = home.join("bound.nodes.json");
  fs::write(&graph_path, json!({
    "version":"0.2.2","robot":{"id":"r","name":"Robot"},
    "eos_instances":{"primary":{}},
    "nodes":{"isos/process/service/root":{"node_type":"isos.process.service.root@v0.1","package":{"id":"lab/root","version":"1.0.0"}}},
    "requirements":{"isos_min_inclusive":"0.2.2","isos_max_exclusive":"0.2.3","packages":{"lab/root":"1.0.0"}}
  }).to_string()).unwrap();
  let graph = graph_path.to_str().unwrap();
  let bind = [
    "bind-lineage",
    "--graph",
    graph,
    "--uuid-store",
    "--center",
    "lab",
  ];
  let binding = output(run(&bind, false));
  let closure = &binding["package_lineage"]["packages"];
  assert_eq!(closure.as_object().unwrap().len(), 2);
  assert_eq!(closure["lab/new-name"]["uuid"], CHILD);
  assert_eq!(closure["lab/new-name"]["version"], "2.0.0");
  assert!(closure.get("lab/old-name").is_none());
  let confirmed = [
    bind.as_slice(),
    &["--revision", binding["previous_revision"].as_str().unwrap()],
  ]
  .concat();
  output(run(&confirmed, false));

  let restored = home.join("restored");
  let restored_cache = restored.join("data/isos/package-indices");
  fs::create_dir_all(restored.join("config")).unwrap();
  fs::create_dir_all(&restored_cache).unwrap();
  fs::copy(&centers, restored.join("config/package-centers.toml")).unwrap();
  fs::copy(
    home.join("data/isos/package-indices/lab.v2.json"),
    restored_cache.join("lab.v2.json"),
  )
  .unwrap();
  let restore = ["sync", "--graph", graph];
  let preview = run_at(&restored, &restore, false);
  assert!(!preview.status.success());
  let plan: Value = serde_json::from_slice(&preview.stdout).unwrap();
  assert_eq!(plan["packages"][1]["dependency_aliases"], aliases);
  let approved = [
    restore.as_slice(),
    &["--approve-plan", plan["approval"].as_str().unwrap()],
  ]
  .concat();
  assert_success(run_at(&restored, &approved, true));
  assert_eq!(
    fs::read_to_string(&fetched).unwrap(),
    "new-name\nroot\nnew-name\nroot\n"
  );
  let receipt = output(run_at(
    &restored,
    &["identity", "verify", ROOT, "1.0.0"],
    false,
  ));
  assert_eq!(receipt["dependency_aliases"], aliases);

  fs::remove_file(centers).unwrap();
  fs::remove_dir_all(home.join("data/isos/package-indices")).unwrap();
  let sync = assert_success(run(&["sync", "--graph", graph], false));
  let stdout = String::from_utf8_lossy(&sync.stdout);
  assert!(
    stdout
      .lines()
      .any(|line| line == "verified lab/new-name@2.0.0")
  );
  assert!(
    !stdout
      .lines()
      .any(|line| line == "verified lab/old-name@2.0.0")
  );
  let remove = run(&["identity", "remove", CHILD, "2.0.0"], false);
  assert!(!remove.status.success());
  assert!(
    String::from_utf8_lossy(&remove.stderr).contains("required by installed package lab/root")
  );
  assert!(store.join(CHILD).join("2.0.0/receipt.json").is_file());
}

#[test]
fn installs_only_the_approved_signed_origin_and_complete_dependency_closure() {
  use std::os::unix::fs::PermissionsExt;

  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  fs::create_dir(home.join("config")).unwrap();
  let bin = home.join("bin");
  fs::create_dir(&bin).unwrap();
  let curl = bin.join("curl");
  let fetched = home.join("fetched");
  fs::write(
    &curl,
    r#"#!/bin/sh
set -eu
out=""
for arg in "$@"; do
  if [ "${next:-}" = yes ]; then out=$arg; next=no; fi
  if [ "$arg" = --output ]; then next=yes; fi
  case "$arg" in
    https://github.com/lab/dep/releases/download/v1.0.0/dep.tar.gz) file=dep;;
    https://github.com/lab/root/releases/download/v1.0.0/root.tar.gz) file=root;;
  esac
done
printf '%s\n' "$file" >> "$PACKAGE_FIXTURE_FETCHED"
/bin/cp "$PACKAGE_FIXTURE_DIR/$file.tar.gz" "$out"
"#,
  )
  .unwrap();
  fs::set_permissions(&curl, fs::Permissions::from_mode(0o700)).unwrap();

  // A checkout for an exact dependency must never participate in a signed plan.
  let checkout = home.join("checkout");
  fs::create_dir(&checkout).unwrap();
  fs::write(
    home.join("config/package-sources.json"),
    json!({"sources":{"lab/dep":checkout}}).to_string(),
  )
  .unwrap();

  let (dep, _) = fixture_archive(home, "dep");
  let (mut root, _) = fixture_archive(home, "root");
  let (mut offline, offline_archive) = fixture_archive(home, "offline");
  root["schema_version"] = json!("0.2.4");
  offline["schema_version"] = json!("0.2.4");
  root["dependencies"] = json!([{"id":"lab/dep","version":"1.0.0",
    "uuid":"16ecf74b-ff53-4eb3-a849-1f49b2ead970"}]);
  offline["dependencies"] = root["dependencies"].clone();
  let now = chrono::Utc::now().timestamp();
  let shared_releases = json!([root, dep, offline]);
  let mut collision = shared_releases.clone();
  collision[1]["description"] = json!("different bytes for this exact manifest");
  let mut wrong_uuid = shared_releases.clone();
  wrong_uuid[1]["contracts"][1] = json!("isos.package-uuid.19ed24c7-fa43-49d5-9de4-90a74915966b");
  let mut duplicate_uuid = shared_releases.clone();
  let mut alias = root.clone();
  alias["id"] = json!("lab/unapproved-alias");
  duplicate_uuid.as_array_mut().unwrap().push(alias);
  let config = seed(home, "lab-a", now + 1800, shared_releases.clone())
    + &seed(home, "lab-b", now + 1800, shared_releases.clone())
    + &seed(home, "collision", now + 1800, collision)
    + &seed(home, "wrong-uuid", now + 1800, wrong_uuid)
    + &seed(home, "duplicate-uuid", now + 1800, duplicate_uuid)
    + &seed(home, "missing", now + 1800, json!([root]))
    + &seed(home, "expired", now - 10, shared_releases);
  fs::write(home.join("config/package-centers.toml"), config).unwrap();

  let run_at = |target: &Path, args: &[&str], network_fixture: bool| {
    Command::new(env!("CARGO_BIN_EXE_isos"))
      .args(["pkg"])
      .args(args)
      .env("ISOS_HOME", target)
      .env_remove("ISOS_CONFIG")
      .env_remove("ISOS_PROFILE")
      .env(
        "PATH",
        if network_fixture {
          bin.as_path()
        } else {
          Path::new("")
        },
      )
      .env("PACKAGE_FIXTURE_DIR", home)
      .env("PACKAGE_FIXTURE_FETCHED", &fetched)
      .output()
      .unwrap()
  };
  let run = |args: &[&str], network_fixture: bool| run_at(home, args, network_fixture);
  let preview = run(&["install", "lab/root@1.0.0", "--center", "lab-a"], true);
  assert!(!preview.status.success());
  let plan: Value = serde_json::from_slice(&preview.stdout).unwrap();
  assert_eq!(plan["center"]["source"], "lab-a");
  assert_eq!(plan["center"]["revision"], 7);
  assert_eq!(plan["center"]["key_id"].as_str().unwrap().len(), 64);
  assert_eq!(plan["packages"][0]["id"], "lab/dep");
  assert_eq!(plan["packages"][1]["id"], "lab/root");
  let approval = plan["approval"].as_str().unwrap();
  let root_uuid = "17ed24c7-fa43-49d5-9de4-90a74915966b@1.0.0";
  let uuid_preview = run(&["install", root_uuid, "--center", "lab-a"], false);
  assert!(!uuid_preview.status.success());
  assert_eq!(
    serde_json::from_slice::<Value>(&uuid_preview.stdout).unwrap(),
    plan
  );
  let ambiguous = run(&["install", root_uuid, "--center", "duplicate-uuid"], false);
  assert!(!ambiguous.status.success());
  assert!(String::from_utf8_lossy(&ambiguous.stderr).contains("matches multiple releases"));
  for (source, error) in [
    ("lab-b", "approval is stale"),
    ("missing", "lab/dep@1.0.0 is missing"),
    (
      "wrong-uuid",
      "package dependency lab/dep@1.0.0 requires UUID",
    ),
    ("expired", "index is expired"),
  ] {
    let rejected = run(
      &[
        "install",
        "lab/root@1.0.0",
        "--center",
        source,
        "--approve-plan",
        approval,
      ],
      true,
    );
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains(error));
  }
  assert!(!fetched.exists());

  let install = run(
    &[
      "install",
      "lab/root@1.0.0",
      "--center",
      "lab-a",
      "--approve-plan",
      approval,
    ],
    true,
  );
  assert!(
    install.status.success(),
    "{}",
    String::from_utf8_lossy(&install.stderr)
  );
  assert_eq!(fs::read_to_string(&fetched).unwrap(), "dep\nroot\n");
  let listing = output(run(&["list", "--json"], false));
  for row in listing.as_array().unwrap() {
    assert_eq!(row["available"], true);
    assert_eq!(row["center"], plan["center"]);
  }
  let update = run(&["update"], false);
  assert!(update.status.success());
  assert!(String::from_utf8_lossy(&update.stdout).contains("no installed packages eligible"));
  let conflict = run(
    &["install", "lab/root@1.0.0", "--center", "collision"],
    true,
  );
  assert!(!conflict.status.success());
  assert!(
    String::from_utf8_lossy(&conflict.stderr).contains("conflicts with the installed package")
  );
  assert_eq!(fs::read_to_string(&fetched).unwrap(), "dep\nroot\n");

  let archive = offline_archive.to_str().unwrap();
  let preview = run(
    &[
      "install",
      "lab/offline@1.0.0",
      "--center",
      "lab-a",
      "--asset",
      archive,
    ],
    false,
  );
  assert!(!preview.status.success());
  let plan: Value = serde_json::from_slice(&preview.stdout).unwrap();
  assert_eq!(plan["download_bytes"], 0);
  assert_eq!(plan["packages"][0]["installed"], true);
  let wrong_archive = home.join("incorrect.tar.gz");
  fs::write(&wrong_archive, b"wrong archive bytes").unwrap();
  let rejected = run(
    &[
      "install",
      "lab/offline@1.0.0",
      "--center",
      "lab-a",
      "--asset",
      wrong_archive.to_str().unwrap(),
      "--approve-plan",
      plan["approval"].as_str().unwrap(),
    ],
    false,
  );
  assert!(!rejected.status.success());
  assert_eq!(
    output(run(&["list", "--json"], false))
      .as_array()
      .unwrap()
      .len(),
    2
  );

  let install = run(
    &[
      "install",
      "lab/offline@1.0.0",
      "--center",
      "lab-a",
      "--asset",
      archive,
      "--approve-plan",
      plan["approval"].as_str().unwrap(),
    ],
    false,
  );
  assert!(
    install.status.success(),
    "{}",
    String::from_utf8_lossy(&install.stderr)
  );
  assert_eq!(fs::read_to_string(&fetched).unwrap(), "dep\nroot\n");

  let graph_path = home.join("bound.nodes.json");
  fs::write(&graph_path, json!({
    "version":"0.2.2", "robot":{"id":"r","name":"Robot"},
    "eos_instances":{"primary":{}},
    "nodes":{"isos/process/service/root":{"node_type":"isos.process.service.root@v0.1","package":{"id":"lab/root","version":"1.0.0"}}},
    "requirements":{"isos_min_inclusive":"0.2.2","isos_max_exclusive":"0.2.3","packages":{"lab/root":"1.0.0"}}
  }).to_string()).unwrap();
  let graph = graph_path.to_str().unwrap();
  let binding = output(run(&["bind-lineage", "--graph", graph], false));
  assert_eq!(
    binding["package_lineage"]["packages"]["lab/root"]["center"]["source"],
    "lab-a"
  );
  assert_eq!(
    binding["package_lineage"]["packages"]["lab/dep"]["center"]["key_id"],
    plan["center"]["key_id"]
  );
  output(run(
    &[
      "bind-lineage",
      "--graph",
      graph,
      "--revision",
      binding["previous_revision"].as_str().unwrap(),
    ],
    false,
  ));

  let restored = home.join("restored");
  fs::create_dir_all(restored.join("config")).unwrap();
  fs::create_dir_all(restored.join("data/isos/package-indices")).unwrap();
  fs::copy(
    home.join("config/package-centers.toml"),
    restored.join("config/package-centers.toml"),
  )
  .unwrap();
  let target = restored.join("data/isos/package-indices/lab-a.v2.json");
  fs::copy(
    home.join("data/isos/package-indices/lab-b.v2.json"),
    &target,
  )
  .unwrap();
  let args = ["sync", "--graph", graph];
  let rejected = run_at(&restored, &args, true);
  assert!(!rejected.status.success());
  assert!(String::from_utf8_lossy(&rejected.stderr).contains("signing key mismatch"));
  assert_eq!(fs::read_to_string(&fetched).unwrap(), "dep\nroot\n");

  fs::copy(
    home.join("data/isos/package-indices/lab-a.v2.json"),
    &target,
  )
  .unwrap();
  let preview = run_at(&restored, &args, true);
  assert!(!preview.status.success());
  let plan: Value = serde_json::from_slice(&preview.stdout).unwrap();
  assert_eq!(plan["center"]["source"], "lab-a");
  let installed = run_at(
    &restored,
    &[
      "sync",
      "--graph",
      graph,
      "--approve-plan",
      plan["approval"].as_str().unwrap(),
    ],
    true,
  );
  assert!(
    installed.status.success(),
    "{}",
    String::from_utf8_lossy(&installed.stderr)
  );
  assert_eq!(
    fs::read_to_string(&fetched).unwrap(),
    "dep\nroot\ndep\nroot\n"
  );

  let uuid_install = [
    "install",
    "lab/root@1.0.0",
    "--center",
    "lab-a",
    "--uuid-store",
  ];
  let preview = run(&uuid_install, false);
  assert!(!preview.status.success());
  let plan: Value = serde_json::from_slice(&preview.stdout).unwrap();
  assert_eq!(plan["uuid_store"], true);
  let install = [
    uuid_install.as_slice(),
    &["--approve-plan", plan["approval"].as_str().unwrap()],
  ]
  .concat();
  assert_success(run(&install, true));
  let named_before = fs::read(&graph_path).unwrap();
  let rejected = run(
    &[
      "bind-lineage",
      "--graph",
      graph,
      "--uuid-store",
      "--center",
      "lab-a",
    ],
    false,
  );
  assert!(!rejected.status.success());
  assert!(String::from_utf8_lossy(&rejected.stderr).contains("UUID binding requires a new graph"));
  assert_eq!(fs::read(&graph_path).unwrap(), named_before);

  let mut uuid_draft: Value = serde_json::from_slice(&named_before).unwrap();
  uuid_draft["requirements"]
    .as_object_mut()
    .unwrap()
    .remove("package_lineage");
  let graph_path = home.join("uuid.nodes.json");
  let before = serde_json::to_vec(&uuid_draft).unwrap();
  fs::write(&graph_path, &before).unwrap();
  let graph = graph_path.to_str().unwrap();
  let args = ["sync", "--graph", graph];
  let bind = [
    "bind-lineage",
    "--graph",
    graph,
    "--uuid-store",
    "--center",
    "lab-a",
  ];
  let binding = output(run(&bind, false));
  assert_eq!(fs::read(&graph_path).unwrap(), before);
  assert_eq!(binding["package_lineage"]["schema_version"], "0.1.2");
  let root = &binding["package_lineage"]["packages"]["lab/root"];
  assert_eq!(root["uuid"], "17ed24c7-fa43-49d5-9de4-90a74915966b");
  assert_eq!(root["asset_sha256"].as_str().unwrap().len(), 64);
  assert_eq!(root["payload_sha256"].as_str().unwrap().len(), 64);
  let stale = [bind.as_slice(), &["--revision", "bad-revision"]].concat();
  assert!(!run(&stale, false).status.success());
  assert_eq!(fs::read(&graph_path).unwrap(), before);
  let confirmed = [
    bind.as_slice(),
    &["--revision", binding["previous_revision"].as_str().unwrap()],
  ]
  .concat();
  output(run(&confirmed, false));

  // Restore the UUID closure even though this destination already has both
  // named slots. Changing the configured snapshot key must prevent acquisition.
  fs::copy(
    home.join("data/isos/package-indices/lab-b.v2.json"),
    &target,
  )
  .unwrap();
  let rejected = run_at(&restored, &args, true);
  assert!(!rejected.status.success());
  assert!(String::from_utf8_lossy(&rejected.stderr).contains("signing key mismatch"));
  fs::copy(
    home.join("data/isos/package-indices/lab-a.v2.json"),
    &target,
  )
  .unwrap();
  let preview = run_at(&restored, &args, false);
  assert!(!preview.status.success());
  let plan: Value = serde_json::from_slice(&preview.stdout).unwrap();
  assert_eq!(plan["uuid_store"], true);
  assert!(
    plan["packages"]
      .as_array()
      .unwrap()
      .iter()
      .all(|package| package["installed"] == false)
  );
  let restore = [
    args.as_slice(),
    &["--approve-plan", plan["approval"].as_str().unwrap()],
  ]
  .concat();
  assert_success(run_at(&restored, &restore, true));
  let fetched_bytes = fs::read(&fetched).unwrap();
  assert_eq!(
    fetched_bytes,
    b"dep\nroot\ndep\nroot\ndep\nroot\ndep\nroot\n"
  );
  fs::remove_file(restored.join("config/package-centers.toml")).unwrap();
  fs::remove_dir_all(restored.join("data/isos/package-indices")).unwrap();
  assert_success(run_at(&restored, &args, false));
  assert_eq!(fs::read(&fetched).unwrap(), fetched_bytes);
  fs::write(restored.join("data/isos/state/packages/.identity-v1/17ed24c7-fa43-49d5-9de4-90a74915966b/1.0.0/payload.txt"), "tampered").unwrap();
  assert!(!run_at(&restored, &args, false).status.success());
  assert_eq!(
    fs::read(restored.join("data/isos/state/packages/lab/root/1.0.0/payload.txt")).unwrap(),
    b"root"
  );

  let fresh = home.join("invalid-payload");
  fs::create_dir_all(fresh.join("config")).unwrap();
  let indices = fresh.join("data/isos/package-indices");
  fs::create_dir_all(&indices).unwrap();
  fs::copy(
    home.join("config/package-centers.toml"),
    fresh.join("config/package-centers.toml"),
  )
  .unwrap();
  fs::copy(
    home.join("data/isos/package-indices/lab-a.v2.json"),
    indices.join("lab-a.v2.json"),
  )
  .unwrap();
  let mut edited: Value = serde_json::from_slice(&fs::read(&graph_path).unwrap()).unwrap();
  edited["requirements"]["package_lineage"]["packages"]["lab/dep"]["payload_sha256"] =
    json!("0".repeat(64));
  let invalid_graph = home.join("invalid-payload.nodes.json");
  fs::write(&invalid_graph, edited.to_string()).unwrap();
  let invalid = ["sync", "--graph", invalid_graph.to_str().unwrap()];
  let preview = run_at(&fresh, &invalid, false);
  assert!(!preview.status.success());
  let edited_plan: Value = serde_json::from_slice(&preview.stdout).unwrap();
  assert_ne!(plan["approval"], edited_plan["approval"]);
  let restore_invalid = [
    invalid.as_slice(),
    &["--approve-plan", edited_plan["approval"].as_str().unwrap()],
  ]
  .concat();
  let rejected = run_at(&fresh, &restore_invalid, true);
  assert!(!rejected.status.success());
  assert!(String::from_utf8_lossy(&rejected.stderr).contains("staged payload differs"));
  let identities = fresh.join("data/isos/state/packages/.identity-v1");
  assert!(fs::read_dir(identities).unwrap().next().is_none());
}

#[test]
fn uuid_dependency_local_archive_rejects_a_verified_lookalike() {
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let correct = root.join("correct");
  let wrong = root.join("wrong");
  for path in [&correct, &wrong] {
    fs::create_dir(path).unwrap();
  }
  let (dependency, dep_archive) = fixture_archive(root, "dep");
  let (lookalike, wrong_archive) =
    fixture_archive_with_uuid(&wrong, "dep", "19ed24c7-fa43-49d5-9de4-90a74915966b");
  let (mut parent, parent_archive) = fixture_archive(root, "root");
  parent["schema_version"] = json!("0.2.4");
  parent["dependencies"] = json!([{"id":"lab/dep","version":"1.0.0",
    "uuid":"16ecf74b-ff53-4eb3-a849-1f49b2ead970"}]);
  let manifest_file = |name: &str, manifest: &Value| {
    let file = root.join(name);
    fs::write(&file, serde_json::to_vec(manifest).unwrap()).unwrap();
    file
  };
  let dep_file = manifest_file("child.json", &dependency);
  let lookalike_file = manifest_file("lookalike.json", &lookalike);
  let parent_file = manifest_file("parent.json", &parent);
  let install = |home: &Path, manifest: &Path, archive: &Path, approval: Option<&str>| {
    let mut command = Command::new(env!("CARGO_BIN_EXE_isos"));
    command
      .args(["pkg", "install", "--allow-unapproved", "--manifest"])
      .arg(manifest)
      .arg("--asset")
      .arg(archive)
      .env("ISOS_HOME", home)
      .env("PATH", "")
      .env_remove("ISOS_CONFIG")
      .env_remove("ISOS_PROFILE");
    if let Some(approval) = approval {
      command.args(["--approve-plan", approval]);
    }
    command.output().unwrap()
  };
  let approve = |home: &Path, manifest: &Path, archive: &Path| {
    let preview = install(home, manifest, archive, None);
    assert!(!preview.status.success());
    let plan: Value = serde_json::from_slice(&preview.stdout).unwrap();
    let installed = install(home, manifest, archive, plan["approval"].as_str());
    assert!(
      installed.status.success(),
      "{}",
      String::from_utf8_lossy(&installed.stderr)
    );
  };
  let missing = install(&correct, &parent_file, &parent_archive, None);
  assert!(!missing.status.success());
  assert!(String::from_utf8_lossy(&missing.stderr).contains("requires a verified local install"));
  approve(&wrong, &lookalike_file, &wrong_archive);
  let rejected = install(&wrong, &parent_file, &parent_archive, None);
  assert!(!rejected.status.success());
  assert!(String::from_utf8_lossy(&rejected.stderr).contains("requires UUID"));
  assert!(
    !wrong
      .join("data/isos/state/packages/lab/root/1.0.0")
      .exists()
  );
  approve(&correct, &dep_file, &dep_archive);
  approve(&correct, &parent_file, &parent_archive);
}

#[test]
fn dependency_authoring_records_the_signed_exact_pin_without_installing() {
  use std::os::unix::fs::PermissionsExt;

  let home = tempfile::tempdir().unwrap();
  let root = home.path();
  let project = root.join("parent");
  let empty = root.join("second-parent");
  let run = |cwd: &Path, args: &[&str]| {
    Command::new(env!("CARGO_BIN_EXE_isos"))
      .current_dir(cwd)
      .arg("pkg")
      .args(args)
      .env("ISOS_HOME", root)
      .env("PATH", "")
      .env_remove("ISOS_CONFIG")
      .env_remove("ISOS_PROFILE")
      .output()
      .unwrap()
  };
  for name in ["parent", "second-parent"] {
    let result = run(
      root,
      &[
        "new",
        "lab/parent",
        "--interface",
        "isos_node_v1",
        "--output",
        name,
      ],
    );
    assert!(
      result.status.success(),
      "{}",
      String::from_utf8_lossy(&result.stderr)
    );
  }
  let (child, _) = fixture_archive(root, "dep");
  let mut legacy = child.clone();
  legacy["contracts"] = json!(["isos.package-lineage.v1"]);
  let now = chrono::Utc::now().timestamp();
  fs::create_dir(root.join("config")).unwrap();
  fs::write(
    root.join("config/package-centers.toml"),
    seed(root, "lab", now + 1800, json!([child]))
      + &seed(root, "legacy", now + 1800, json!([legacy])),
  )
  .unwrap();
  let manifest = project.join("isos-package.toml");
  let original = fs::read_to_string(&manifest).unwrap().replace(
    "format_version = 2",
    "# Keep dependency guidance.\ndependencies = [] # Retain this comment.\nformat_version = 2",
  );
  fs::write(&manifest, &original).unwrap();
  let mut source: Value = toml::from_str(&fs::read_to_string(&manifest).unwrap()).unwrap();
  source.as_object_mut().unwrap().remove("dependencies");
  fs::set_permissions(&project, fs::Permissions::from_mode(0o750)).unwrap();
  fs::set_permissions(&manifest, fs::Permissions::from_mode(0o640)).unwrap();
  let before = fs::read(&manifest).unwrap();
  let refused = run(
    &project,
    &[
      "dep",
      "add",
      "lab/dep",
      "--version",
      "1.0.0",
      "--center",
      "legacy",
    ],
  );
  assert!(!refused.status.success());
  assert_eq!(fs::read(&manifest).unwrap(), before);

  let args = [
    "dep",
    "add",
    "lab/dep",
    "--version",
    "1.0.0",
    "--center",
    "lab",
  ];
  let pin = output(run(&project, &args));
  assert_eq!(
    pin,
    json!({"id":"lab/dep", "version":"1.0.0", "uuid":"16ecf74b-ff53-4eb3-a849-1f49b2ead970"})
  );
  let updated = fs::read_to_string(&manifest).unwrap();
  assert!(updated.contains("# Keep dependency guidance."));
  assert!(updated.contains("# Retain this comment."));
  let mut updated_spec: Value = toml::from_str(&updated).unwrap();
  assert_eq!(
    updated_spec.as_object_mut().unwrap().remove("dependencies"),
    Some(json!([pin]))
  );
  assert_eq!(updated_spec, source);
  assert_eq!(
    fs::metadata(&project).unwrap().permissions().mode() & 0o777,
    0o750
  );
  assert_eq!(
    fs::metadata(&manifest).unwrap().permissions().mode() & 0o777,
    0o640
  );
  assert_eq!(output(run(&project, &args)), pin);
  assert_eq!(fs::read_to_string(&manifest).unwrap(), updated);

  let from_uuid = [
    "dep",
    "add",
    pin["uuid"].as_str().unwrap(),
    "--version",
    "1.0.0",
    "--center",
    "lab",
    "--source",
    empty.to_str().unwrap(),
  ];
  assert_eq!(output(run(root, &from_uuid)), pin);
  let other = fs::read_to_string(empty.join("isos-package.toml")).unwrap();
  let manifest: Value = toml::from_str(&other).unwrap();
  assert_eq!(
    serde_json::to_value(&manifest["dependencies"][0]).unwrap(),
    pin
  );
  assert!(!root.join("data/isos/state/packages/lab").exists());
}

#[test]
fn dependency_authoring_normalizes_signed_alias_without_changing_the_pin() {
  const UUID: &str = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";
  const OTHER_UUID: &str = "17ed24c7-fa43-49d5-9de4-90a74915966b";
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  let project = home.join("parent");
  let run = |cwd: &Path, args: &[&str]| {
    Command::new(env!("CARGO_BIN_EXE_isos"))
      .current_dir(cwd)
      .arg("pkg")
      .args(args)
      .env("ISOS_HOME", home)
      .env("PATH", "")
      .env_remove("ISOS_CONFIG")
      .env_remove("ISOS_PROFILE")
      .output()
      .unwrap()
  };
  assert_success(run(
    home,
    &[
      "new",
      "lab/parent",
      "--interface",
      "isos_node_v1",
      "--output",
      "parent",
    ],
  ));
  fs::create_dir(home.join("config")).unwrap();
  let (canonical, _) = fixture_archive_exact(home, "new-name", "2.0.0", UUID);
  let (conflict, _) = fixture_archive_exact(home, "old-name", "2.0.0", OTHER_UUID);
  let now = chrono::Utc::now().timestamp();
  let signed = |source, releases| {
    seed_snapshot(
      home,
      source,
      json!({
        "schema_version":2,"source_id":source,"revision":8,"generated_at":now-10,
        "expires_at":now+1800,"releases":releases,"package_names":[{
          "uuid":UUID,"current_id":"lab/new-name","names":["lab/new-name","lab/old-name"],
          "releases":[{"id":"lab/new-name","version":"2.0.0"}]
        }]
      }),
    )
  };
  fs::write(
    home.join("config/package-centers.toml"),
    signed("lab", json!([canonical])) + &signed("collision", json!([canonical, conflict])),
  )
  .unwrap();

  let authored = project.join("isos-package.toml");
  let text = fs::read_to_string(&authored).unwrap();
  let mut spec: Value = toml::from_str(&text).unwrap();
  spec.as_object_mut().unwrap().remove("format_version");
  let add = |selector, center| {
    run(
      &project,
      &[
        "dep",
        "add",
        selector,
        "--version",
        "2.0.0",
        "--center",
        center,
      ],
    )
  };
  let pin = json!({"id":"lab/new-name","version":"2.0.0","uuid":UUID});
  let unversioned = toml::to_string(&spec).unwrap();
  let outdated = format!("format_version = 1\n{unversioned}");
  for invalid in [unversioned, outdated] {
    fs::write(&authored, &invalid).unwrap();
    let denied = add("lab/new-name", "lab");
    assert!(!denied.status.success());
    assert!(String::from_utf8_lossy(&denied.stderr).contains("format_version = 2"));
    assert_eq!(fs::read_to_string(&authored).unwrap(), invalid);
  }

  let alias = format!(
    "{text}\n[[dependencies]]\n# Keep this dependency pinned.\nid = \"lab/old-name\" # signed alias\nversion = \"2.0.0\"\nuuid = \"{UUID}\"\n"
  );
  fs::write(&authored, &alias).unwrap();
  assert_eq!(output(add("lab/new-name", "lab")), pin);
  let normalized = fs::read_to_string(&authored).unwrap();
  assert_eq!(normalized, alias.replace("lab/old-name", "lab/new-name"));

  for selector in ["lab/new-name", UUID, "lab/old-name"] {
    fs::write(&authored, &alias).unwrap();
    assert_eq!(output(add(selector, "lab")), pin);
    let edited = fs::read_to_string(&authored).unwrap();
    assert_eq!(edited, normalized);
    let updated: Value = toml::from_str(&edited).unwrap();
    assert_eq!(updated["dependencies"], json!([pin]));
    assert_eq!(updated["package"], spec["package"]);
    assert_eq!(output(add(selector, "lab")), pin);
    assert_eq!(fs::read_to_string(&authored).unwrap(), edited);
  }

  for (text, center, reason) in [
    (
      alias.replace("lab/old-name", "lab/unreviewed"),
      "lab",
      "not a signed alias",
    ),
    (
      alias.replace("2.0.0", "1.0.0"),
      "lab",
      "already has a different pin",
    ),
    (
      alias.replace(UUID, OTHER_UUID),
      "lab",
      "already has a different pin",
    ),
    (alias.clone(), "collision", "not a signed alias"),
  ] {
    fs::write(&authored, &text).unwrap();
    let rejected = add("lab/new-name", center);
    assert!(!rejected.status.success());
    assert!(
      String::from_utf8_lossy(&rejected.stderr).contains(reason),
      "{:?}",
      rejected
    );
    assert_eq!(fs::read_to_string(&authored).unwrap(), text);
  }
  fs::remove_file(&authored).unwrap();
  let retired = project.join("isos-package.json");
  let legacy_bytes = serde_json::to_vec(&spec).unwrap();
  fs::write(&retired, &legacy_bytes).unwrap();
  let rejected = add("lab/new-name", "lab");
  assert!(!rejected.status.success());
  let stderr = String::from_utf8_lossy(&rejected.stderr);
  assert!(
    stderr.contains("locate package source manifest isos-package.toml"),
    "{stderr}"
  );
  assert_eq!(fs::read(retired).unwrap(), legacy_bytes);
  assert!(!authored.exists());
  assert!(!home.join("data/isos/state/packages/lab").exists());
}
