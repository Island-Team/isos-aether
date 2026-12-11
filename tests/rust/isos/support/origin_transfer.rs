use super::{assert_success, fixture_archive_exact, output, seed_snapshot_with_key};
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

const UUID: &str = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";
const PREDECESSOR: &str = "predecessor";
const SUCCESSOR: &str = "successor";

fn key() -> Ed25519KeyPair {
  let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
  Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap()
}

fn key_id(key: &Ed25519KeyPair) -> String {
  hex::encode(Sha256::digest(key.public_key()))
}

fn seed_center(
  home: &Path,
  source: &str,
  revision: u64,
  releases: &[Value],
  key: &Ed25519KeyPair,
) -> String {
  let now = chrono::Utc::now().timestamp();
  seed_snapshot_with_key(
    home,
    source,
    json!({
      "schema_version":2,"package_names":[],"source_id":source,"revision":revision,
      "generated_at":now-10,"expires_at":now+1800,"releases":releases
    }),
    key,
  )
}

fn sign(statement: &Value, old: &Ed25519KeyPair, new: &Ed25519KeyPair) -> Value {
  let payload = serde_json::to_vec(statement).unwrap();
  json!({
    "payload":STANDARD.encode(&payload),
    "from_public_key":hex::encode(old.public_key()),
    "from_signature":STANDARD.encode(old.sign(&payload)),
    "to_public_key":hex::encode(new.public_key()),
    "to_signature":STANDARD.encode(new.sign(&payload))
  })
}

fn first_handoff(
  from: &str,
  to: &str,
  old: &Ed25519KeyPair,
  new: &Ed25519KeyPair,
  manifest: &str,
) -> Value {
  json!({
    "contract":"isos.package-origin-transfer@v1",
    "uuid":UUID,"sequence":1,"previous_sha256":null,
    "from":{"source":from,"key_id":key_id(old)},
    "to":{"source":to,"key_id":key_id(new)},
    "releases":{"1.0.0":manifest},
  })
}

fn cli(home: &Path, args: &[&str]) -> Output {
  Command::new(env!("CARGO_BIN_EXE_isos"))
    .arg("pkg")
    .args(args)
    .env("ISOS_HOME", home)
    .env("PATH", "")
    .env_remove("ISOS_CONFIG")
    .env_remove("ISOS_DEPLOYMENT")
    .env_remove("ISOS_PROFILE")
    .output()
    .unwrap()
}

fn install_args<'a>(pin: &'a str, source: &'a str, archive: &'a Path) -> [&'a str; 7] {
  [
    "install",
    pin,
    "--center",
    source,
    "--uuid-store",
    "--asset",
    archive.to_str().unwrap(),
  ]
}

fn install(home: &Path, pin: &str, source: &str, archive: &Path) {
  let args = install_args(pin, source, archive);
  let preview = cli(home, &args);
  assert!(!preview.status.success());
  let plan: Value = serde_json::from_slice(&preview.stdout)
    .unwrap_or_else(|err| panic!("{err}: {}", String::from_utf8_lossy(&preview.stderr)));
  assert_eq!(plan["download_bytes"], 0);
  assert_eq!(plan["center"]["source"], source);
  let approved = [
    args.as_slice(),
    &["--approve-plan", plan["approval"].as_str().unwrap()],
  ]
  .concat();
  assert_success(cli(home, &approved));
}

fn rejected(command: Output) -> String {
  let diagnostic = String::from_utf8_lossy(&command.stderr);
  assert!(!command.status.success(), "{diagnostic}");
  assert!(command.stdout.is_empty(), "{diagnostic}");
  assert!(!diagnostic.is_empty());
  diagnostic.into_owned()
}

fn graph(version: &str) -> Value {
  json!({
    "version":"0.2.1",
    "robots":{"r":{"name":"Robot"}},
    "eos_instances":{"primary":{"robot_id":"r"}},
    "nodes":{"isos/process/service/camera":{
      "node_type":"isos.process.service.camera@v0.1",
      "package":{"id":"lab/camera","version":version}
    }},
    "requirements":{"isos_min_inclusive":"0.2.3","isos_max_exclusive":"0.2.4",
      "packages":{"lab/camera":version}}
  })
}

#[test]
fn transfers_uuid_authority_offline_while_preserving_verified_release_and_graph_pins() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  let old_dir = home.join("old");
  let new_dir = home.join("new");
  let late_dir = home.join("late");
  let config_dir = home.join("config");
  for dir in [&old_dir, &new_dir, &late_dir, &config_dir] {
    fs::create_dir(dir).unwrap();
  }
  let (old, old_archive) = fixture_archive_exact(&old_dir, "camera", "1.0.0", UUID);
  let (new, new_archive) = fixture_archive_exact(&new_dir, "camera", "2.0.0", UUID);
  let (late, late_archive) = fixture_archive_exact(&late_dir, "camera", "3.0.0", UUID);
  let predecessor = key();
  let successor = key();
  let old_source = seed_center(
    home,
    PREDECESSOR,
    1,
    std::slice::from_ref(&old),
    &predecessor,
  );
  let new_source = seed_center(home, SUCCESSOR, 1, &[old.clone(), new.clone()], &successor);
  let sources = config_dir.join("package-centers.toml");
  fs::write(&sources, old_source + &new_source).unwrap();

  let old_pin = "lab/camera@1.0.0";
  let new_pin = "lab/camera@2.0.0";
  let verify = |version| output(cli(home, &["identity", "verify", UUID, version]));
  install(home, old_pin, PREDECESSOR, &old_archive);
  let original_receipt = verify("1.0.0");
  assert_eq!(original_receipt["center"]["source"], PREDECESSOR);
  assert_eq!(original_receipt["center"]["key_id"], key_id(&predecessor));
  let info = output(cli(
    home,
    &["index", "info", PREDECESSOR, "lab/camera", "1.0.0"],
  ));
  assert_eq!(
    info["receipt_manifest_sha256"],
    original_receipt["release_sha256"]
  );
  let original_manifest = original_receipt["release_sha256"].as_str().unwrap();
  let original_dir = home
    .join("data/isos/state/packages/.identity-v1")
    .join(UUID);
  let authority_path = original_dir.join("authority.json");
  let original_authority = fs::read(&authority_path).unwrap();
  let old_receipt_path = original_dir.join("1.0.0/receipt.json");
  let original_receipt_bytes = fs::read(&old_receipt_path).unwrap();
  let path = home.join("original.nodes.json");
  let saved = path.to_str().unwrap();
  fs::write(&path, graph("1.0.0").to_string()).unwrap();
  let bind = [
    "bind-lineage",
    "--graph",
    saved,
    "--uuid-store",
    "--center",
    PREDECESSOR,
  ];
  let proposal = output(cli(home, &bind));
  let confirmed = [
    bind.as_slice(),
    &[
      "--revision",
      proposal["previous_revision"].as_str().unwrap(),
    ],
  ]
  .concat();
  assert_eq!(output(cli(home, &confirmed))["written"], true);
  let original_graph_bytes = fs::read(&path).unwrap();
  let original_graph: Value = serde_json::from_slice(&original_graph_bytes).unwrap();
  assert_eq!(
    original_graph["requirements"]["package_lineage"]["packages"]["lab/camera"]["center"]["source"],
    PREDECESSOR
  );

  rejected(cli(home, &install_args(new_pin, SUCCESSOR, &new_archive)));
  assert!(!original_dir.join("2.0.0").exists());
  let proof = home.join("transfer.json");
  let transfer = ["identity", "transfer", UUID, proof.to_str().unwrap()];
  let statement = first_handoff(
    PREDECESSOR,
    SUCCESSOR,
    &predecessor,
    &successor,
    original_manifest,
  );
  let approved_proof = sign(&statement, &predecessor, &successor);
  let mut invalid = approved_proof.clone();
  invalid["to_signature"] = invalid["from_signature"].clone();
  fs::write(&proof, invalid.to_string()).unwrap();
  rejected(cli(home, &transfer));
  let mut unconfigured = statement.clone();
  unconfigured["to"]["source"] = json!("unlisted");
  fs::write(
    &proof,
    sign(&unconfigured, &predecessor, &successor).to_string(),
  )
  .unwrap();
  rejected(cli(home, &transfer));
  let mut missing_commitment = statement.clone();
  missing_commitment["releases"] = json!({"0.9.0":"b".repeat(64)});
  fs::write(
    &proof,
    sign(&missing_commitment, &predecessor, &successor).to_string(),
  )
  .unwrap();
  rejected(cli(home, &transfer));
  let mut wrong_manifest = statement.clone();
  wrong_manifest["releases"]["1.0.0"] = json!("b".repeat(64));
  fs::write(
    &proof,
    sign(&wrong_manifest, &predecessor, &successor).to_string(),
  )
  .unwrap();
  rejected(cli(home, &transfer));

  fs::write(&proof, approved_proof.to_string()).unwrap();
  let preview = output(cli(home, &transfer));
  assert_eq!(preview["active"], false);
  let unmatched = "0".repeat(64);
  let wrong_approval = [transfer.as_slice(), &["--approve-plan", &unmatched]].concat();
  rejected(cli(home, &wrong_approval));
  rejected(cli(home, &install_args(new_pin, SUCCESSOR, &new_archive)));
  assert_eq!(fs::read(&old_receipt_path).unwrap(), original_receipt_bytes);
  assert_eq!(fs::read(&authority_path).unwrap(), original_authority);
  assert_eq!(fs::read(&path).unwrap(), original_graph_bytes);
  let approved = [
    transfer.as_slice(),
    &["--approve-plan", preview["approval"].as_str().unwrap()],
  ]
  .concat();
  assert_eq!(output(cli(home, &approved))["active"], true);
  let current_authority = fs::read(&authority_path).unwrap();
  assert_ne!(current_authority, original_authority);
  assert_eq!(output(cli(home, &approved))["active"], true);
  assert_eq!(fs::read(&authority_path).unwrap(), current_authority);
  assert_eq!(fs::read(&old_receipt_path).unwrap(), original_receipt_bytes);
  let authority = output(cli(home, &["identity", "authority", UUID]));
  assert_eq!(authority["root"]["source"], PREDECESSOR);
  assert_eq!(authority["current"]["source"], SUCCESSOR);
  assert_eq!(authority["sequence"], 1);
  assert_eq!(authority["proof_sha256"], preview["proof_sha256"]);

  assert_success(cli(home, &install_args(old_pin, SUCCESSOR, &old_archive)));
  assert_eq!(fs::read(&old_receipt_path).unwrap(), original_receipt_bytes);
  install(home, new_pin, SUCCESSOR, &new_archive);
  let new_receipt = verify("2.0.0");
  assert_eq!(new_receipt["center"]["source"], SUCCESSOR);
  assert_eq!(new_receipt["center"]["key_id"], key_id(&successor));
  seed_center(home, PREDECESSOR, 2, &[old.clone(), late], &predecessor);
  rejected(cli(
    home,
    &install_args("lab/camera@3.0.0", PREDECESSOR, &late_archive),
  ));
  assert!(!original_dir.join("3.0.0").exists());
  assert_success(cli(home, &["sync", "--graph", saved]));
  assert_eq!(fs::read(&old_receipt_path).unwrap(), original_receipt_bytes);

  let upgraded_path = home.join("upgraded.nodes.json");
  let upgraded = upgraded_path.to_str().unwrap();
  fs::write(&upgraded_path, &original_graph_bytes).unwrap();
  let draft = home.join("next.nodes.json");
  fs::write(&draft, graph("2.0.0").to_string()).unwrap();
  let upgrade = [
    "bind-lineage",
    "--graph",
    upgraded,
    "--from-draft",
    draft.to_str().unwrap(),
    "--uuid-store",
    "--center",
    SUCCESSOR,
  ];
  let proposal = output(cli(home, &upgrade));
  let confirmed = [
    upgrade.as_slice(),
    &[
      "--revision",
      proposal["previous_revision"].as_str().unwrap(),
      "--draft-revision",
      proposal["draft_revision"].as_str().unwrap(),
    ],
  ]
  .concat();
  let result = output(cli(home, &confirmed));
  assert_eq!(result["written"], true);
  let selected = &result["package_lineage"]["packages"]["lab/camera"];
  assert_eq!(selected["uuid"], UUID);
  assert_eq!(selected["version"], "2.0.0");
  assert_eq!(selected["center"]["source"], SUCCESSOR);
  assert_eq!(fs::read(&path).unwrap(), original_graph_bytes);

  assert_eq!(
    output(cli(home, &["identity", "remove", UUID, "1.0.0"]))["removed"],
    true
  );
  assert!(!old_receipt_path.exists());
  let mut conflicting = old.clone();
  conflicting["source_commit"] = json!("b".repeat(40));
  seed_center(home, SUCCESSOR, 2, &[conflicting, new], &successor);
  rejected(cli(home, &install_args(old_pin, SUCCESSOR, &old_archive)));
  assert!(!old_receipt_path.exists());
  install(home, old_pin, PREDECESSOR, &old_archive);
  let restored = verify("1.0.0");
  assert_eq!(restored["release_sha256"], original_manifest);
  assert_eq!(restored["center"]["source"], PREDECESSOR);

  fs::remove_file(sources).unwrap();
  fs::remove_dir_all(home.join("data/isos/package-indices")).unwrap();
  assert_eq!(verify("1.0.0"), restored);
  assert_eq!(verify("2.0.0"), new_receipt);
  assert_success(cli(home, &["sync", "--graph", saved]));
  assert_success(cli(home, &["sync", "--graph", upgraded]));

  // Offline reads also authenticate the append-only authority chain.
  let mut damaged: Value = serde_json::from_slice(&current_authority).unwrap();
  damaged["transfers"][0]["to_signature"] = approved_proof["from_signature"].clone();
  fs::write(&authority_path, damaged.to_string()).unwrap();
  rejected(cli(home, &["identity", "verify", UUID, "2.0.0"]));
  fs::write(&authority_path, &current_authority).unwrap();
  assert_eq!(verify("2.0.0"), new_receipt);
}

#[test]
fn rotates_a_center_key_without_rewriting_its_original_receipt() {
  const CENTER: &str = "lab-center";
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  let config = home.join("config");
  let next = home.join("next");
  fs::create_dir(&config).unwrap();
  fs::create_dir(&next).unwrap();
  let (old, old_archive) = fixture_archive_exact(home, "camera", "1.0.0", UUID);
  let (new, new_archive) = fixture_archive_exact(&next, "camera", "2.0.0", UUID);
  let original_key = key();
  let rotated_key = key();
  let sources = config.join("package-centers.toml");
  let original_source = seed_center(home, CENTER, 1, std::slice::from_ref(&old), &original_key);
  fs::write(&sources, original_source).unwrap();
  install(home, "lab/camera@1.0.0", CENTER, &old_archive);
  let verify = |version| output(cli(home, &["identity", "verify", UUID, version]));
  let original = verify("1.0.0");
  assert_eq!(original["center"]["key_id"], key_id(&original_key));

  let rotated_source = seed_center(home, CENTER, 2, &[old, new], &rotated_key);
  fs::write(&sources, rotated_source).unwrap();
  let pin = "lab/camera@2.0.0";
  rejected(cli(home, &install_args(pin, CENTER, &new_archive)));
  let proof = home.join("rotation.json");
  let statement = first_handoff(
    CENTER,
    CENTER,
    &original_key,
    &rotated_key,
    original["release_sha256"].as_str().unwrap(),
  );
  fs::write(
    &proof,
    sign(&statement, &original_key, &rotated_key).to_string(),
  )
  .unwrap();
  let transfer = ["identity", "transfer", UUID, proof.to_str().unwrap()];
  let preview = output(cli(home, &transfer));
  let approve = [
    transfer.as_slice(),
    &["--approve-plan", preview["approval"].as_str().unwrap()],
  ]
  .concat();
  assert_eq!(output(cli(home, &approve))["active"], true);

  install(home, pin, CENTER, &new_archive);
  fs::remove_file(sources).unwrap();
  fs::remove_dir_all(home.join("data/isos/package-indices")).unwrap();
  assert_eq!(verify("1.0.0"), original);
  let installed = verify("2.0.0");
  assert_eq!(installed["center"]["source"], CENTER);
  assert_eq!(installed["center"]["key_id"], key_id(&rotated_key));
}
