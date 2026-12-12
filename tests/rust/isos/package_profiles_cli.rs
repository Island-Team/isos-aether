use serde_json::{Value, json};
use std::{
  fs,
  path::Path,
  process::{Command, Output},
};

fn command(root: &Path, args: &[&str]) -> Output {
  Command::new(env!("CARGO_BIN_EXE_isos"))
    .args(args)
    .env("XDG_DATA_HOME", root.join("xdg-data"))
    .env("XDG_CONFIG_HOME", root.join("xdg-config"))
    .env("XDG_RUNTIME_DIR", root.join("xdg-runtime"))
    .env_remove("ISOS_PROFILE")
    .env_remove("ISOS_HOME")
    .env_remove("ISOS_CONFIG")
    .output()
    .unwrap()
}
fn success(output: Output) -> Vec<u8> {
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  output.stdout
}
fn create(root: &Path, name: &str) -> Value {
  serde_json::from_slice(&success(command(root, &["profile", "create", name]))).unwrap()
}
fn graph(root: &Path, version: Option<&str>) -> std::path::PathBuf {
  let (nodes, packages) = match version {
    Some(version) => (
      json!({"isos/process/service/test":{"node_type":"isos.process.service.test@v0.1","package":{"id":"test/node","version":version}}}),
      json!({"test/node":version}),
    ),
    None => (json!({}), json!({})),
  };
  let value = json!({"version":"0.2.1","robots":{"r":{"name":"Robot"}},"eos_instances":{"primary":{"robot_id":"r"}},"nodes":nodes,"requirements":{"isos_min_inclusive":"0.2.2","isos_max_exclusive":"0.2.3","packages":packages}});
  let path = root.join(format!("graph-{}.json", version.unwrap_or("empty")));
  fs::write(&path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
  path
}
fn linked_package(root: &Path, profile: &str, version: &str) {
  let source = root.join(format!("source-{version}"));
  fs::create_dir_all(&source).unwrap();
  fs::write(source.join("payload"), b"fixture").unwrap();
  let release = json!({"contract":"isos.package@v1","schema_version":"0.2.0","id":"test/node","kind":"skill","version":version,"source_commit":"a".repeat(40),"node_contributions":{},"assets":[{"os":std::env::consts::OS,"arch":std::env::consts::ARCH,"url":format!("https://github.com/test/node/releases/download/v{version}/asset.tgz"),"size_bytes":1,"sha256":"b".repeat(64)}]});
  fs::write(
    source.join("release.json"),
    serde_json::to_vec(&release).unwrap(),
  )
  .unwrap();
  success(command(
    root,
    &[
      "--profile",
      profile,
      "pkg",
      "link",
      "test/node",
      version,
      source.to_str().unwrap(),
    ],
  ));
}
#[test]
fn profile_create_list_show_and_home_conflict() {
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let profile = create(root, "one");
  assert_eq!(profile["name"], "one");
  let listed: Value =
    serde_json::from_slice(&success(command(root, &["profile", "list"]))).unwrap();
  assert_eq!(listed.as_array().unwrap().len(), 1);
  let shown: Value =
    serde_json::from_slice(&success(command(root, &["profile", "show", "one"]))).unwrap();
  assert_eq!(shown, profile);
  let output = Command::new(env!("CARGO_BIN_EXE_isos"))
    .args(["--profile", "one", "pkg", "list"])
    .env("XDG_DATA_HOME", root.join("xdg-data"))
    .env("ISOS_HOME", root.join("other"))
    .output()
    .unwrap();
  assert!(!output.status.success());
  assert!(String::from_utf8_lossy(&output.stderr).contains("conflicts with ISOS_HOME"));
}
#[test]
fn custom_profile_paths_bind_graph_without_fetching_or_launching() {
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let home = root.join("custom-home");
  let store = root.join("custom-store");
  let file = graph(root, Some("1.0.0"));
  success(command(
    root,
    &[
      "profile",
      "create",
      "custom",
      "--path",
      home.to_str().unwrap(),
      "--store",
      store.to_str().unwrap(),
      "--graph",
      file.to_str().unwrap(),
    ],
  ));
  assert_eq!(
    fs::read(home.join("config/graph-pool/profile.nodes.json")).unwrap(),
    fs::read(file).unwrap()
  );
  assert!(home.join("config/deployments/default.graph.json").exists());
  assert!(!store.join("test/node/1.0.0").exists());
  assert!(!home.join("data/isos/run/default.owner-run.json").exists());
}
#[test]
fn package_free_graph_install_preserves_bytes_and_isolates_logs() {
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let first = create(root, "one");
  let second = create(root, "two");
  let file = graph(root, None);
  let before = fs::read(&file).unwrap();
  success(command(
    root,
    &[
      "--profile",
      "one",
      "pkg",
      "install",
      "--graph",
      file.to_str().unwrap(),
    ],
  ));
  assert_eq!(fs::read(&file).unwrap(), before);
  let first_home = Path::new(first["home"].as_str().unwrap());
  let second_home = Path::new(second["home"].as_str().unwrap());
  assert!(first_home.join("data/isos/state/logging").exists());
  assert!(!second_home.join("data/isos/state/logging").exists());
}
#[test]
fn default_profiles_have_private_stores_and_select_without_binding_a_graph() {
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let first = create(root, "one");
  let second = create(root, "two");
  let home = Path::new(first["home"].as_str().unwrap());
  let store = Path::new(first["store"].as_str().unwrap());
  assert_eq!(store, home.join("data/isos/state/packages"));
  assert_ne!(first["store"], second["store"]);
  linked_package(root, "one", "1.0.0");
  success(command(
    root,
    &["--profile", "one", "pkg", "select", "test/node@1.0.0"],
  ));
  let selection_path = home.join("config/package-selections.json");
  let selection: Value = serde_json::from_slice(&fs::read(&selection_path).unwrap()).unwrap();
  let schema: Value = serde_json::from_str(include_str!(
    "../../../contract/foundation/schemas/package/profile-selections.v1.json"
  ))
  .unwrap();
  assert!(
    jsonschema::validator_for(&schema)
      .unwrap()
      .is_valid(&selection)
  );
  assert_eq!(selection, json!({"test/node":"1.0.0"}));
  assert!(!home.join("config/deployments/default.graph.json").exists());
  assert!(
    !command(
      root,
      &["--profile", "two", "pkg", "select", "test/node@1.0.0"]
    )
    .status
    .success()
  );
  assert!(
    !command(
      root,
      &["--profile", "one", "pkg", "select", "test/node@2.0.0"]
    )
    .status
    .success()
  );
  assert_eq!(
    serde_json::from_slice::<Value>(&fs::read(selection_path).unwrap()).unwrap(),
    selection
  );
  success(command(
    root,
    &["--profile", "one", "pkg", "select", "--clear"],
  ));
  let cleared: Value =
    serde_json::from_slice(&fs::read(home.join("config/package-selections.json")).unwrap())
      .unwrap();
  assert_eq!(cleared, json!({}));
}

#[test]
fn profiles_select_distinct_versions_and_uninstall_protects_references() {
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let shared = root.join("shared-store");
  let create_shared = |name| -> Value {
    serde_json::from_slice(&success(command(
      root,
      &[
        "profile",
        "create",
        name,
        "--store",
        shared.to_str().unwrap(),
      ],
    )))
    .unwrap()
  };
  let first = create_shared("one");
  let second = create_shared("two");
  for (profile, version) in [("one", "1.0.0"), ("two", "2.0.0")] {
    linked_package(root, profile, version);
    let file = graph(root, Some(version));
    success(command(
      root,
      &[
        "--profile",
        profile,
        "pkg",
        "install",
        "--graph",
        file.to_str().unwrap(),
      ],
    ));
  }
  let store = Path::new(first["store"].as_str().unwrap());
  assert_eq!(first["store"], second["store"]);
  assert!(store.join("test/node/1.0.0/receipt.json").exists());
  assert!(store.join("test/node/2.0.0/receipt.json").exists());
  for alias in ["uninstall", "remove"] {
    let output = command(
      root,
      &["--profile", "one", "pkg", alias, "test/node", "2.0.0"],
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("selected by profile two"));
  }
  let file = graph(root, None);
  success(command(
    root,
    &[
      "--profile",
      "two",
      "pkg",
      "sync",
      "--graph",
      file.to_str().unwrap(),
    ],
  ));
  success(command(
    root,
    &["--profile", "one", "pkg", "uninstall", "test/node", "2.0.0"],
  ));
  assert!(!store.join("test/node/2.0.0").exists());
  assert!(store.join("test/node/1.0.0").exists());
  fs::write(
    Path::new(second["home"].as_str().unwrap()).join("config/package-selections.json"),
    b"broken",
  )
  .unwrap();
  let output = command(
    root,
    &["--profile", "one", "pkg", "remove", "test/node", "1.0.0"],
  );
  assert!(!output.status.success());
}

#[test]
fn named_profile_uninstall_respects_unregistered_default_home_run() {
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let store = root.join("xdg-data/island/isos/state/packages");
  let profile: Value = serde_json::from_slice(&success(command(
    root,
    &[
      "profile",
      "create",
      "empty",
      "--store",
      store.to_str().unwrap(),
    ],
  )))
  .unwrap();
  linked_package(root, "empty", "1.0.0");
  let legacy_runtime = root.join("xdg-runtime/isos");
  fs::create_dir_all(&legacy_runtime).unwrap();
  fs::write(legacy_runtime.join("default.owner-run.json"), b"{}").unwrap();
  let output = command(
    root,
    &[
      "--profile",
      "empty",
      "pkg",
      "uninstall",
      "test/node",
      "1.0.0",
    ],
  );
  assert!(!output.status.success());
  assert!(String::from_utf8_lossy(&output.stderr).contains("active or interrupted owner run"));
  assert!(
    Path::new(profile["store"].as_str().unwrap())
      .join("test/node/1.0.0")
      .exists()
  );
  fs::remove_file(legacy_runtime.join("default.owner-run.json")).unwrap();
  success(command(
    root,
    &[
      "--profile",
      "empty",
      "pkg",
      "uninstall",
      "test/node",
      "1.0.0",
    ],
  ));
}

#[test]
fn cached_historical_generation_does_not_prevent_uninstall() {
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let profile = create(root, "empty");
  linked_package(root, "empty", "1.0.0");
  let home = Path::new(profile["home"].as_str().unwrap());
  let graph_file = graph(root, None);
  fs::create_dir_all(home.join("config/graph-pool")).unwrap();
  fs::copy(graph_file, home.join("config/graph-pool/demo.nodes.json")).unwrap();
  let generated = home.join("data/isos/state/generated/default");
  fs::create_dir_all(&generated).unwrap();
  let mut entries = serde_json::Map::new();
  entries.insert(
    "a".repeat(64),
    json!({"kind":"v2","generation":"b".repeat(64)}),
  );
  fs::write(
    generated.join("selection.json"),
    serde_json::to_vec(&json!({"schema_version":2,"entries":entries})).unwrap(),
  )
  .unwrap();
  success(command(
    root,
    &[
      "--profile",
      "empty",
      "pkg",
      "uninstall",
      "test/node",
      "1.0.0",
    ],
  ));
}

#[test]
fn concurrent_creators_across_stores_cannot_overwrite_name_or_home() {
  use std::os::fd::AsRawFd;
  for same_name in [true, false] {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let registry = root.join("xdg-data/island/isos/profile-registry");
    fs::create_dir_all(&registry).unwrap();
    let registry_lock = fs::File::create(registry.join(".registry.lock")).unwrap();
    assert_eq!(
      unsafe { libc::flock(registry_lock.as_raw_fd(), libc::LOCK_EX) },
      0
    );
    let home = root.join("shared-home");
    let stores = [root.join("store-one"), root.join("store-two")];
    let mut locks = Vec::new();
    for store in &stores {
      fs::create_dir_all(store).unwrap();
      let lock = fs::File::create(store.join(".store.lock")).unwrap();
      assert_eq!(unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) }, 0);
      locks.push(lock);
    }
    let graphs = [graph(root, Some("1.0.0")), graph(root, Some("2.0.0"))];
    let mut children = Vec::new();
    for index in 0..2 {
      let name = if same_name || index == 0 {
        "race"
      } else {
        "other"
      };
      children.push(
        Command::new(env!("CARGO_BIN_EXE_isos"))
          .args([
            "profile",
            "create",
            name,
            "--path",
            home.to_str().unwrap(),
            "--store",
            stores[index].to_str().unwrap(),
            "--graph",
            graphs[index].to_str().unwrap(),
          ])
          .env("XDG_DATA_HOME", root.join("xdg-data"))
          .env_remove("ISOS_PROFILE")
          .env_remove("ISOS_HOME")
          .env_remove("ISOS_CONFIG")
          .stdout(std::process::Stdio::piped())
          .stderr(std::process::Stdio::piped())
          .spawn()
          .unwrap(),
      );
    }
    // Hold both stores while creators contend, then release the registry gate.
    std::thread::sleep(std::time::Duration::from_millis(100));
    drop(locks);
    drop(registry_lock);
    let outputs: Vec<_> = children
      .into_iter()
      .map(|child| child.wait_with_output().unwrap())
      .collect();
    assert_eq!(outputs.iter().filter(|out| out.status.success()).count(), 1);
    let winner = outputs.iter().position(|out| out.status.success()).unwrap();
    let metadata: Value =
      serde_json::from_slice(&fs::read(home.join("config/profile.json")).unwrap()).unwrap();
    assert_eq!(metadata["store"], stores[winner].to_string_lossy().as_ref());
    let selections = fs::read(home.join("config/package-selections.json")).unwrap();
    let selected: Value = serde_json::from_slice(&selections).unwrap();
    assert_eq!(
      selected["test/node"],
      if winner == 0 { "1.0.0" } else { "2.0.0" }
    );
    let output = command(
      root,
      &[
        "profile",
        "create",
        metadata["name"].as_str().unwrap(),
        "--path",
        home.to_str().unwrap(),
        "--store",
        stores[1 - winner].to_str().unwrap(),
      ],
    );
    assert!(!output.status.success());
    assert_eq!(
      fs::read(home.join("config/package-selections.json")).unwrap(),
      selections
    );
  }
}

#[test]
fn aliased_store_cannot_bypass_default_home_run_protection() {
  use std::os::unix::fs::symlink;
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let default_store = root.join("xdg-data/island/isos/state/packages");
  fs::create_dir_all(default_store.join("nested")).unwrap();
  let alias = root.join("store-alias");
  symlink(&default_store, &alias).unwrap();
  for (name, store) in [
    ("symlink", alias),
    ("parent", default_store.join("nested/..")),
  ] {
    let output = success(command(
      root,
      &[
        "profile",
        "create",
        name,
        "--store",
        store.to_str().unwrap(),
      ],
    ));
    let profile: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(
      profile["store"],
      fs::canonicalize(&default_store)
        .unwrap()
        .to_string_lossy()
        .as_ref()
    );
    linked_package(root, name, "1.0.0");
    // Existing installations may still carry pre-normalization lexical aliases.
    let mut legacy_profile = profile.clone();
    legacy_profile["store"] = json!(store);
    fs::write(
      Path::new(profile["home"].as_str().unwrap()).join("config/profile.json"),
      serde_json::to_vec(&legacy_profile).unwrap(),
    )
    .unwrap();
    for entry in fs::read_dir(default_store.join(".profiles")).unwrap() {
      let path = entry.unwrap().path();
      let registered: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
      if registered["name"] == name {
        fs::write(path, serde_json::to_vec(&legacy_profile).unwrap()).unwrap();
      }
    }
    let legacy_runtime = root.join("xdg-runtime/isos");
    fs::create_dir_all(&legacy_runtime).unwrap();
    fs::write(legacy_runtime.join("default.owner-run.json"), b"{}").unwrap();
    let output = command(
      root,
      &["--profile", name, "pkg", "uninstall", "test/node", "1.0.0"],
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("active or interrupted owner run"));
    assert!(default_store.join("test/node/1.0.0/receipt.json").exists());
    let manifest = root.join("source-1.0.0/release.json");
    let asset = root.join("source-1.0.0/payload");
    let repair = command(
      root,
      &[
        "--profile",
        name,
        "pkg",
        "install",
        "--manifest",
        manifest.to_str().unwrap(),
        "--asset",
        asset.to_str().unwrap(),
        "--allow-unapproved",
        "--reinstall",
      ],
    );
    assert!(!repair.status.success());
    assert!(String::from_utf8_lossy(&repair.stderr).contains("active or interrupted owner run"));
    fs::remove_file(legacy_runtime.join("default.owner-run.json")).unwrap();
    success(command(
      root,
      &["--profile", name, "pkg", "uninstall", "test/node", "1.0.0"],
    ));
  }
}

#[test]
fn profile_can_own_its_store_and_use_registry_directory_without_locking_itself() {
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let home = root.join("portable");
  let nested = home.join("packages");
  success(command(
    root,
    &[
      "profile",
      "create",
      "portable",
      "--path",
      home.to_str().unwrap(),
      "--store",
      nested.to_str().unwrap(),
    ],
  ));
  assert!(nested.join(".profiles").exists());
  let registry = root.join("xdg-data/island/isos/profile-registry");
  success(command(
    root,
    &[
      "profile",
      "create",
      "registry-store",
      "--store",
      registry.to_str().unwrap(),
    ],
  ));
}

#[test]
fn package_graph_registry_imports_verified_draft_without_overwriting_edits() {
  use sha2::{Digest, Sha256};
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let profile = create(root, "graphs");
  let graph = graph(root, None);
  let bytes = fs::read(&graph).unwrap();
  let source = root.join("graph-package");
  fs::create_dir_all(source.join("graphs")).unwrap();
  fs::write(source.join("graphs/demo.nodes.json"), &bytes).unwrap();
  let manifest = json!({"contract":"isos.package@v1","schema_version":"0.2.3","id":"test/graphs","kind":"component","version":"1.0.0","source_commit":"a".repeat(40),"node_contributions":{},"graphs":[{"id":"demo","description":"Demo graph","path":"graphs/demo.nodes.json","sha256":format!("{:x}", Sha256::digest(&bytes))}],"assets":[{"os":std::env::consts::OS,"arch":std::env::consts::ARCH,"url":"https://github.com/test/graphs/releases/download/v1.0.0/asset.tar.gz","size_bytes":1,"sha256":"b".repeat(64)}]});
  fs::write(
    source.join("release.json"),
    serde_json::to_vec(&manifest).unwrap(),
  )
  .unwrap();
  success(command(
    root,
    &[
      "--profile",
      "graphs",
      "pkg",
      "link",
      "test/graphs",
      "1.0.0",
      source.to_str().unwrap(),
    ],
  ));
  let registry: Value = serde_json::from_slice(&success(command(
    root,
    &[
      "--profile",
      "graphs",
      "pkg",
      "graphs",
      "test/graphs",
      "1.0.0",
    ],
  )))
  .unwrap();
  assert_eq!(registry[0]["id"], "demo");
  success(command(
    root,
    &[
      "--profile",
      "graphs",
      "pkg",
      "install-graph",
      "test/graphs",
      "1.0.0",
      "demo",
      "--name",
      "imported",
    ],
  ));
  let destination =
    Path::new(profile["home"].as_str().unwrap()).join("config/graph-pool/imported.nodes.json");
  assert_eq!(fs::read(&destination).unwrap(), bytes);
  fs::write(&destination, b"user edits").unwrap();
  assert!(
    !command(
      root,
      &[
        "--profile",
        "graphs",
        "pkg",
        "install-graph",
        "test/graphs",
        "1.0.0",
        "demo",
        "--name",
        "imported"
      ]
    )
    .status
    .success()
  );
  assert_eq!(fs::read(destination).unwrap(), b"user edits");
}

fn source_checkout(checkout: &Path, id: &str, uuid: Option<&str>, payload: &str) {
  use std::os::unix::fs::PermissionsExt;
  fs::create_dir(checkout).unwrap();
  let script = r#"#!/usr/bin/env python3
import argparse,hashlib,json,pathlib,platform,tarfile
p=argparse.ArgumentParser(); p.add_argument('--output'); p.add_argument('--version',default='1.0.0'); a=p.parse_args()
r=pathlib.Path.cwd(); count=r/'build-count'; count.write_text(str(int(count.read_text())+1) if count.exists() else '1')
out=pathlib.Path(a.output); payload=out/'payload'; payload.write_text((r/'current').read_text()); archive=out/'payload.tar.gz'
id=(r/'package-id').read_text(); uuid=r/'package-uuid'; contracts=[]
with tarfile.open(archive,'w:gz') as tar:
  tar.add(payload,arcname='payload')
  if uuid.exists():
    lineage=out/'package-lineage.json'; contracts=['isos.package-lineage.v1']
    lineage.write_text(json.dumps({'contract':contracts[0],'id':id,'version':a.version,'uuid':uuid.read_text()}))
    tar.add(lineage,arcname='package-lineage.json')
release={'contract':'isos.package@v1','schema_version':'0.2.3','id':id,'kind':'component','version':a.version,'source_commit':'0'*40,'node_contributions':{},'contracts':contracts,'assets':[{'os':'linux','arch':platform.machine(),'url':f'https://github.com/{id}/releases/download/v{a.version}/payload.tar.gz','size_bytes':archive.stat().st_size,'sha256':hashlib.sha256(archive.read_bytes()).hexdigest()}]}
(out/'release.json').write_text(json.dumps(release))
"#;
  fs::write(checkout.join("build.sh"), script).unwrap();
  fs::set_permissions(checkout.join("build.sh"), fs::Permissions::from_mode(0o700)).unwrap();
  fs::write(checkout.join("package-id"), id).unwrap();
  if let Some(uuid) = uuid {
    fs::write(checkout.join("package-uuid"), uuid).unwrap();
  }
  fs::write(checkout.join("current"), payload).unwrap();
}

#[test]
fn private_source_move_requires_the_bound_path_and_verified_uuid() {
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let profile = create(root, "source");
  let home = Path::new(profile["home"].as_str().unwrap());
  let store = Path::new(profile["store"].as_str().unwrap());
  let registry = home.join("config/package-sources.json");
  let slot = store.join("test/node/source");
  let uuid = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";
  let original = root.join("original");
  let cloned = root.join("cloned");
  let duplicate_id = root.join("duplicate-id");
  source_checkout(&original, "test/node", Some(uuid), "original");
  source_checkout(&cloned, "test/node", Some(uuid), "replacement");
  source_checkout(&duplicate_id, "test/duplicate", Some(uuid), "duplicate");

  let add = |path: &Path, extra: &[&str]| {
    let mut args = vec![
      "--profile",
      "source",
      "pkg",
      "add-path",
      path.to_str().unwrap(),
      "--allow-source-build",
    ];
    args.extend_from_slice(extra);
    command(root, &args)
  };
  let reject = |output: Output, reason: &str| {
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(reason), "{stderr}");
  };
  let legacy_path = root.join("legacy");
  let claimed_path = root.join("claimed");
  let new_uuid = "18c78aec-ab04-4f05-a6b7-b5f193613f1a";
  source_checkout(&legacy_path, "test/legacy", None, "legacy");
  source_checkout(&claimed_path, "test/legacy", Some(new_uuid), "claimed");
  success(add(&legacy_path, &[]));
  let legacy_registry = fs::read(&registry).unwrap();
  reject(
    add(
      &claimed_path,
      &["--rebind-from", legacy_path.to_str().unwrap()],
    ),
    "must match the previous absolute checkout path of a lineaged package",
  );
  assert_eq!(fs::read(&registry).unwrap(), legacy_registry);
  fs::write(legacy_path.join("package-uuid"), new_uuid).unwrap();
  success(add(&legacy_path, &[]));
  success(add(
    &claimed_path,
    &["--rebind-from", legacy_path.to_str().unwrap()],
  ));

  success(add(&original, &[]));
  let initial = fs::read(&registry).unwrap();
  let bindings: Value = serde_json::from_slice(&initial).unwrap();
  assert_eq!(bindings["lineages"]["test/node"], uuid);
  reject(add(&cloned, &[]), "use --rebind-from to move it");
  reject(add(&duplicate_id, &[]), "already bound to test/node");
  assert!(!store.join("test/duplicate/source").exists());
  let old = original.to_str().unwrap();
  assert_eq!(
    fs::read_to_string(slot.join("payload")).unwrap(),
    "original"
  );
  assert_eq!(fs::read(&registry).unwrap(), initial);

  // A pre-upgrade source registration has the verified source slot as UUID evidence.
  let mut legacy = bindings;
  legacy.as_object_mut().unwrap().remove("lineages");
  fs::write(&registry, serde_json::to_vec(&legacy).unwrap()).unwrap();
  reject(add(&duplicate_id, &[]), "already bound to test/node");
  reject(add(&cloned, &[]), "use --rebind-from to move it");

  // The stored path is an authority record even after the old checkout moves.
  fs::rename(&original, root.join("moved-aside")).unwrap();
  success(add(&cloned, &["--rebind-from", old]));
  assert_eq!(
    fs::read_to_string(slot.join("payload")).unwrap(),
    "replacement"
  );
  let updated = fs::read(&registry).unwrap();
  let bindings: Value = serde_json::from_slice(&updated).unwrap();
  assert_eq!(bindings["sources"]["test/node"], json!(cloned));
  assert_eq!(bindings["lineages"]["test/node"], uuid);

  let moved_aside = root.join("moved-aside");
  reject(
    add(&moved_aside, &["--rebind-from", old]),
    "must match the previous absolute checkout path",
  );
  fs::write(
    cloned.join("package-uuid"),
    "17c78aec-ab04-4f05-a6b7-b5f193613f1a",
  )
  .unwrap();
  let graph_file = graph(root, Some("1.0.1"));
  let args = [
    "--profile",
    "source",
    "pkg",
    "sync",
    "--graph",
    graph_file.to_str().unwrap(),
  ];
  let preview = command(root, &args);
  let plan: Value = serde_json::from_slice(&preview.stdout)
    .unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&preview.stderr)));
  let approval = plan["approval"].as_str().unwrap();
  reject(
    command(
      root,
      &[args.as_slice(), &["--approve-plan", approval]].concat(),
    ),
    "source package lineage changed",
  );
  assert!(!store.join("test/node/1.0.1").exists());
  assert_eq!(
    fs::read_to_string(slot.join("payload")).unwrap(),
    "replacement"
  );
  assert_eq!(fs::read(&registry).unwrap(), updated);
}

#[test]
fn source_graph_reuses_installed_disk_until_explicit_source_install() {
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  create(root, "source");
  let checkout = root.join("checkout");
  source_checkout(&checkout, "test/node", None, "first disk state");
  success(command(
    root,
    &[
      "--profile",
      "source",
      "pkg",
      "install",
      "--source",
      checkout.to_str().unwrap(),
      "--version",
      "source",
      "--allow-source-build",
    ],
  ));
  assert_eq!(
    fs::read_to_string(checkout.join("build-count")).unwrap(),
    "1"
  );
  fs::write(checkout.join("current"), "edited disk state without Git").unwrap();
  let graph = graph(root, Some("source"));
  let args = [
    "--profile",
    "source",
    "pkg",
    "install",
    "--graph",
    graph.to_str().unwrap(),
  ];
  success(command(root, &args));
  assert_eq!(
    fs::read_to_string(checkout.join("build-count")).unwrap(),
    "1"
  );
  let rows: Value = serde_json::from_slice(&success(command(
    root,
    &["--profile", "source", "pkg", "list", "--json"],
  )))
  .unwrap();
  assert_eq!(rows[0]["version"], "source");
  assert_eq!(rows[0]["source_kind"], "local_source");
  success(command(
    root,
    &[
      "--profile",
      "source",
      "pkg",
      "install",
      "test/node",
      "--version",
      "source",
    ],
  ));
  assert_eq!(
    fs::read_to_string(checkout.join("build-count")).unwrap(),
    "1"
  );
  success(command(
    root,
    &[
      "--profile",
      "source",
      "pkg",
      "install",
      "--source",
      checkout.to_str().unwrap(),
      "--version",
      "source",
      "--allow-source-build",
    ],
  ));
  assert_eq!(
    fs::read_to_string(checkout.join("build-count")).unwrap(),
    "2"
  );
}

#[test]
fn verified_graph_lineage_binds_dependencies_and_rejects_a_different_release() {
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  create(root, "lineage");
  for (id, uuid, dependencies) in [
    (
      "test/base",
      "17ed24c7-fa43-49d5-9de4-90a74915966b",
      json!([]),
    ),
    (
      "test/node",
      "16ecf74b-ff53-4eb3-a849-1f49b2ead970",
      json!([{"id":"test/base","version":"1.0.0"}]),
    ),
  ] {
    let dir = root.join(id.replace('/', "-"));
    fs::create_dir(&dir).unwrap();
    let manifest = json!({
      "contract":"isos.package@v1","schema_version":"0.2.3","id":id,"kind":"component",
      "version":"1.0.0","source_commit":"a".repeat(40),"contracts":["isos.package-lineage.v1"],
      "dependencies":dependencies,"node_contributions":{},
      "assets":[{"os":std::env::consts::OS,"arch":std::env::consts::ARCH,"url":format!("https://github.com/{id}/releases/download/v1.0.0/asset.tgz"),"size_bytes":1,"sha256":"b".repeat(64)}]
    });
    fs::write(dir.join("release.json"), manifest.to_string()).unwrap();
    fs::write(
      dir.join("package-lineage.json"),
      json!({"contract":"isos.package-lineage.v1","id":id,"version":"1.0.0","uuid":uuid})
        .to_string(),
    )
    .unwrap();
    success(command(
      root,
      &[
        "--profile",
        "lineage",
        "pkg",
        "link",
        id,
        "1.0.0",
        dir.to_str().unwrap(),
      ],
    ));
  }
  let path = graph(root, Some("1.0.0"));
  let sync = [
    "--profile",
    "lineage",
    "pkg",
    "sync",
    "--graph",
    path.to_str().unwrap(),
  ];
  success(command(root, &sync));
  let initial = fs::read(&path).unwrap();
  let args = [
    "--profile",
    "lineage",
    "pkg",
    "bind-lineage",
    "--graph",
    path.to_str().unwrap(),
  ];
  let preview: Value = serde_json::from_slice(&success(command(root, &args))).unwrap();
  assert_eq!(preview["written"], false);
  assert!(preview["package_lineage"]["packages"]["test/base"]["uuid"].is_string());
  assert!(preview["package_lineage"]["packages"]["test/node"]["local_payload_sha256"].is_string());
  assert_eq!(fs::read(&path).unwrap(), initial);

  let mut write_args = args.to_vec();
  write_args.extend(["--revision", "stale"]);
  assert!(!command(root, &write_args).status.success());
  assert_eq!(fs::read(&path).unwrap(), initial);
  *write_args.last_mut().unwrap() = preview["previous_revision"].as_str().unwrap();
  success(command(root, &write_args));
  let mut saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
  assert!(saved["nodes"].is_object());
  assert!(saved.get("cores").is_none());
  success(command(root, &sync));

  saved["requirements"]["package_lineage"]["packages"]["test/base"]["release_sha256"] =
    json!("c".repeat(64));
  fs::write(&path, saved.to_string()).unwrap();
  let rejected = command(root, &sync);
  assert!(!rejected.status.success());
  assert!(String::from_utf8_lossy(&rejected.stderr).contains("lineage differs from graph binding"));
}
