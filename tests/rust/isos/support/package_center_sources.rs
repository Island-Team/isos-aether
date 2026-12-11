//! Product CLI coverage for Package Center configuration and signed offline discovery.

use super::*;
use std::sync::Barrier;

const SOURCE: &str = "lab-center";
const URL: &str = "https://center.invalid";

fn cli(home: &Path, group: &str, args: &[&str]) -> Output {
  Command::new(env!("CARGO_BIN_EXE_isos"))
    .args(["pkg", group])
    .args(args)
    .env("ISOS_HOME", home)
    .env_remove("ISOS_CONFIG")
    .env_remove("ISOS_PROFILE")
    .env("PATH", "")
    .output()
    .unwrap()
}

fn sources(home: &Path, args: &[&str]) -> Output {
  cli(home, "sources", args)
}

fn add(home: &Path, id: &str, key: &str, flags: &[&str]) -> Output {
  let mut args = vec!["add", id, URL, "--public-key", key, "--namespace", "lab"];
  args.extend_from_slice(flags);
  sources(home, &args)
}

#[test]
fn source_remove_and_readd_preserves_verified_offline_install_and_revision_floor() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  let carrier = tempfile::tempdir().unwrap();
  let uuid = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";
  let (mut release, archive) = fixture_archive_with_uuid(carrier.path(), "camera", uuid);
  release["description"] = json!("Image input");
  let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
  let key = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
  let public_key = hex::encode(key.public_key());
  let now = chrono::Utc::now().timestamp();
  let imported = carrier
    .path()
    .join("data/isos/package-indices/lab-center.v2.json");
  let import = |revision, namespace| {
    let mut release = release.clone();
    release["id"] = json!(format!("{namespace}/camera"));
    seed_snapshot_with_key(
      carrier.path(),
      SOURCE,
      json!({
        "schema_version": 2, "package_names": [], "source_id": SOURCE, "revision": revision,
        "generated_at": now - 10, "expires_at": now + 1200,
        "releases": [release],
      }),
      &key,
    );
    query(home, &["import", SOURCE, imported.to_str().unwrap()])
  };

  assert_eq!(output(sources(home, &["list"])), json!({"sources":[]}));
  let legacy = add(home, SOURCE, &public_key, &["--index-schema", "1"]);
  assert!(!legacy.status.success());
  assert!(String::from_utf8_lossy(&legacy.stderr).contains("requires index_schema = 2"));
  let entry = output(add(home, SOURCE, &public_key, &[]));
  assert_eq!(entry["index_schema"], 2);
  assert_eq!(entry["id"], SOURCE);
  assert_eq!(entry["url"], URL);
  assert_eq!(entry["public_key"], public_key);
  assert_eq!(entry["namespaces"], json!(["lab"]));
  assert_eq!(entry["enabled"], true);
  assert_eq!(entry["refresh_interval_seconds"], 86_400);
  assert_eq!(output(sources(home, &["list"])), json!({"sources":[entry]}));
  assert_eq!(output(import(7, "lab"))["revision"], 7);
  let search = || query(home, &["search", SOURCE, "image"]);
  let verified = output(search());
  assert_eq!(verified["items"][0]["id"], "lab/camera");
  assert_eq!(verified["index"]["revision"], 7);
  let cache = home.join("data/isos/package-indices/lab-center.v2.json");
  let accepted = fs::read(&cache).unwrap();
  let mut install = vec![
    "lab/camera@1.0.0",
    "--center",
    SOURCE,
    "--uuid-store",
    "--asset",
    archive.to_str().unwrap(),
  ];
  let preview = cli(home, "install", &install);
  assert!(!preview.status.success());
  let plan: Value = serde_json::from_slice(&preview.stdout)
    .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&preview.stderr)));
  assert_eq!(plan["center"]["source"], SOURCE);
  assert_eq!(plan["download_bytes"], 0);
  install.extend(["--approve-plan", plan["approval"].as_str().unwrap()]);
  assert_success(cli(home, "install", &install));
  let verify = || output(cli(home, "identity", &["verify", uuid, "1.0.0"]));
  let receipt = verify();
  assert_eq!(receipt["center"]["source"], SOURCE);
  assert_eq!(receipt["package_uuid"], uuid);

  assert_eq!(output(sources(home, &["remove", SOURCE])), entry);
  assert_eq!(output(sources(home, &["list"])), json!({"sources":[]}));
  assert!(!search().status.success());
  assert!(!import(8, "lab").status.success());
  assert_eq!(fs::read(&cache).unwrap(), accepted);
  assert_eq!(verify(), receipt);

  let replacement = add(home, SOURCE, &"b".repeat(64), &[]);
  assert!(!replacement.status.success());
  let narrowed = sources(
    home,
    &[
      "add",
      SOURCE,
      URL,
      "--public-key",
      &public_key,
      "--namespace",
      "other",
    ],
  );
  assert!(!narrowed.status.success());
  assert_eq!(fs::read(&cache).unwrap(), accepted);
  assert_eq!(output(sources(home, &["list"])), json!({"sources":[]}));
  assert_eq!(output(add(home, SOURCE, &public_key, &[])), entry);
  let mut restored = output(search());
  let mut verified = verified;
  // Cache age is recomputed from wall time on each independent CLI call.
  for result in [&mut restored, &mut verified] {
    result["index"]
      .as_object_mut()
      .unwrap()
      .remove("age_seconds");
  }
  assert_eq!(restored, verified);
  let rollback = import(6, "lab");
  assert!(!rollback.status.success());
  assert!(String::from_utf8_lossy(&rollback.stderr).contains("revision would roll back"));
  let forbidden = import(8, "other");
  assert!(!forbidden.status.success());
  assert!(String::from_utf8_lossy(&forbidden.stderr).contains("unauthorized release"));
  assert_eq!(fs::read(cache).unwrap(), accepted);
}

#[test]
fn source_edits_serialize_and_reject_invalid_changes_without_rewriting() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  let key = "a".repeat(64);
  let ids = ["charlie", "bravo", "alpha"];
  let start = Barrier::new(ids.len());
  std::thread::scope(|scope| {
    let children: Vec<_> = ids
      .into_iter()
      .map(|id| {
        let start = &start;
        let key = &key;
        scope.spawn(move || {
          start.wait();
          output(add(home, id, key, &[]))
        })
      })
      .collect();
    for (child, id) in children.into_iter().zip(ids) {
      assert_eq!(child.join().unwrap()["id"], id);
    }
  });
  let mirror = output(add(
    home,
    "delta",
    &key,
    &[
      "--mirror",
      "alpha",
      "--namespace",
      "tools",
      "--index-schema",
      "2",
      "--refresh-interval-seconds",
      "0",
      "--disabled",
    ],
  ));
  assert_eq!(mirror["mirror"], "alpha");
  assert_eq!(mirror["enabled"], false);
  assert_eq!(mirror["index_schema"], 2);
  assert_eq!(mirror["namespaces"], json!(["lab", "tools"]));
  assert_eq!(mirror["refresh_interval_seconds"], 0);

  let config = home.join("config/package-centers.toml");
  let accepted = fs::read(&config).unwrap();
  let entries = output(sources(home, &["list"]));
  let ids: Vec<_> = entries["sources"]
    .as_array()
    .unwrap()
    .iter()
    .map(|entry| entry["id"].as_str().unwrap())
    .collect();
  assert_eq!(ids, ["alpha", "bravo", "charlie", "delta"]);
  for rejected in [
    add(home, "alpha", &key, &[]),
    add(home, "bad-key", "invalid", &[]),
    add(home, "missing-mirror", &key, &["--mirror", "missing"]),
    sources(home, &["remove", "alpha"]),
    sources(home, &["remove", "missing"]),
  ] {
    assert!(!rejected.status.success());
    assert_eq!(fs::read(&config).unwrap(), accepted);
  }
  assert_eq!(output(sources(home, &["remove", "delta"])), mirror);
  assert_eq!(output(sources(home, &["remove", "alpha"]))["id"], "alpha");
}
