#[path = "eos_pool_route_qualification.rs"]
mod eos_pool_route_qualification;

#[path = "mixed_hardware_qualification.rs"]
mod mixed_hardware_qualification;

use super::{assert_success, fixture_archive_exact, seed_snapshot};
use serde_json::{Value, json};
use std::{
  env, fs,
  os::unix::fs::PermissionsExt,
  path::{Path, PathBuf},
  process::Command,
};

const CENTER: &str = "qualification";
const BASE: &str = "f4c5a9d1-b56e-4877-8802-216d69476dec";
const LIBRARY: &str = "18c78aec-ab04-4f05-a6b7-b5f193613f1a";
const VERSION: &str = "2.0.0";

fn read_json(path: impl AsRef<Path>) -> Value {
  let path = path.as_ref();
  serde_json::from_slice(&fs::read(path).unwrap_or_else(|err| panic!("{}: {err}", path.display())))
    .unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

fn write_executable(path: &Path, script: &str) {
  fs::write(path, script).unwrap();
  fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

fn seed_dependencies(home: &Path) -> (PathBuf, PathBuf) {
  let (base, base_archive) = fixture_archive_exact(home, "qual-base", VERSION, BASE);
  let (mut library, library_archive) =
    fixture_archive_exact(home, "qual-library", VERSION, LIBRARY);
  library["schema_version"] = json!("0.2.4");
  library["dependencies"] = json!([{"id":"lab/qual-base-old","version":VERSION,"uuid":BASE}]);
  let now = chrono::Utc::now().timestamp();
  let source = seed_snapshot(
    home,
    CENTER,
    json!({
      "schema_version":2,"source_id":CENTER,"revision":8,"generated_at":now-10,
      "expires_at":now+1800,"releases":[base,library],"package_names":[
        {"uuid":BASE,"current_id":"lab/qual-base","names":["lab/qual-base","lab/qual-base-old"],
         "releases":[{"id":"lab/qual-base","version":VERSION}]},
        {"uuid":LIBRARY,"current_id":"lab/qual-library","names":["lab/qual-library","lab/qual-library-old"],
         "releases":[{"id":"lab/qual-library","version":VERSION}]}
      ]
    }),
  );
  fs::create_dir(home.join("config")).unwrap();
  fs::write(home.join("config/package-centers.toml"), source).unwrap();
  (base_archive, library_archive)
}

fn create_candidate(root: &Path, fixture: &Path, dependencies: &Value) -> PathBuf {
  let manifest = fixture.join("data/release-template.json");
  let mut recipe = read_json(&manifest);
  let archive = recipe["assets"][0]["name"].as_str().unwrap().to_owned();
  recipe["dependencies"] = dependencies.clone();

  let source = root.join("source");
  fs::create_dir(&source).unwrap();
  fs::write(source.join("release-template.json"), recipe.to_string()).unwrap();
  let material = root.join("material");
  fs::create_dir(&material).unwrap();
  fs::copy(
    manifest.parent().unwrap().join(&archive),
    material.join(archive),
  )
  .unwrap();
  write_executable(
    &source.join("build.sh"),
    r#"#!/bin/sh
set -eu
[ "$#" -eq 4 ] && [ "$1" = --output ] && [ "$3" = --version ] && [ "$4" = 0.2.8 ]
cd "$(dirname "$0")"
python3 - "$2" "$(git rev-parse HEAD)" <<'PYTHON'
import json, shutil, sys
from pathlib import Path

output, commit = Path(sys.argv[1]), sys.argv[2]
manifest = json.loads(Path("release-template.json").read_text())
manifest["source_commit"] = commit
(output / "release.json").write_text(json.dumps(manifest) + "\n")
archive = manifest["assets"][0]["name"]
shutil.copyfile(Path("../material") / archive, output / archive)
PYTHON
"#,
  );
  let git = |args: &[&str]| {
    assert_success(
      Command::new("git")
        .current_dir(&source)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args([
          "-c",
          "user.name=Qualification Test",
          "-c",
          "user.email=qualification@example.invalid",
          "-c",
          "commit.gpgsign=false",
          "-c",
          "core.hooksPath=/dev/null",
        ])
        .args(args)
        .output()
        .unwrap(),
    );
  };
  git(&["init", "--quiet", "--template="]);
  git(&["add", "--", "."]);
  git(&[
    "commit",
    "--quiet",
    "-m",
    "Preserve historical dependency pin",
  ]);
  source
}

// Use the native MuJoCo qualification fixture with its release archive, graph,
// and package config. Run in a loopback-only network namespace with the
// IsOS product runtime environment configured for EOS and EI.
#[test]
#[ignore = "requires native MuJoCo qualification fixture and isolated product runtime"]
fn qualifies_historical_dependencies_and_replays_checked_release_offline() {
  let links = assert_success(Command::new("ip").args(["-j", "link"]).output().unwrap());
  let links: Vec<Value> = serde_json::from_slice(&links.stdout).unwrap();
  assert_eq!(links.len(), 1, "run in a loopback-only network namespace");
  assert_eq!(links[0]["ifname"], "lo");

  let fixture = PathBuf::from(
    env::var_os("ISOS_TEST_NATIVE_QUALIFICATION_FIXTURE")
      .expect("set ISOS_TEST_NATIVE_QUALIFICATION_FIXTURE to the native fixture directory"),
  )
  .canonicalize()
  .unwrap();
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let home = root.join("home");
  fs::create_dir(&home).unwrap();
  let (base_archive, library_archive) = seed_dependencies(&home);
  let preflight = root.join("preflight");
  let gh = root.join("reject-gh");
  write_executable(
    &gh,
    r#"#!/bin/sh
set -eu
[ "$1 $2" = "release list" ] || exit 92
printf '%s\n' "$1 $2" >> "$TEST_RELEASE_PREFLIGHT"
exit 91
"#,
  );
  let run = |args: &[&str]| {
    Command::new(env!("CARGO_BIN_EXE_isos"))
      .arg("pkg")
      .args(args)
      .current_dir(root)
      .env("ISOS_HOME", &home)
      .env_remove("ISOS_PROFILE")
      .env("ISOS_GH", &gh)
      .env("GIT_CONFIG_GLOBAL", "/dev/null")
      .env("GIT_CONFIG_NOSYSTEM", "1")
      .env("LIBGL_ALWAYS_SOFTWARE", "1")
      .env("TEST_RELEASE_PREFLIGHT", &preflight)
      .output()
      .unwrap()
  };
  for (id, archive) in [
    ("lab/qual-base@2.0.0", base_archive),
    ("lab/qual-library@2.0.0", library_archive),
  ] {
    let install = [
      "install",
      id,
      "--center",
      CENTER,
      "--uuid-store",
      "--asset",
      archive.to_str().unwrap(),
    ];
    let preview = run(&install);
    assert!(!preview.status.success());
    let plan: Value = serde_json::from_slice(&preview.stdout)
      .unwrap_or_else(|err| panic!("{err}: {}", String::from_utf8_lossy(&preview.stderr)));
    let approved = [
      install.as_slice(),
      &["--approve-plan", plan["approval"].as_str().unwrap()],
    ];
    assert_success(run(&approved.concat()));
  }

  let dependencies = json!([{"id":"lab/qual-library-old","version":VERSION,"uuid":LIBRARY}]);
  let source = create_candidate(root, &fixture, &dependencies);
  let checked = root.join("checked");
  assert_success(run(&[
    "check",
    "--source",
    source.to_str().unwrap(),
    "--output",
    checked.to_str().unwrap(),
    "--version",
    "0.2.8",
    "--center",
    CENTER,
    "--graph",
    fixture.join("graph.nodes.json").to_str().unwrap(),
    "--package-config",
    fixture.join("package.toml").to_str().unwrap(),
  ]));
  let report = read_json(checked.join("check.json"));
  assert_eq!(report["qualified"], true);
  assert_eq!(report["owner_validation"], "passed");
  assert_eq!(report["managed_replay"], "passed");
  assert_eq!(
    read_json(checked.join("release.json"))["dependencies"],
    dependencies
  );
  let qualification = read_json(checked.join("qualification.json"));
  assert_eq!(qualification["contract"], "isos.package-qualification@v3");
  assert_eq!(qualification["schema_version"], 3);
  let projection = &qualification["dependency_projection"];
  assert_eq!(projection["center"]["source"], CENTER);
  assert_eq!(projection["candidate"]["id"], "island/mujoco-sim");
  assert_eq!(
    projection["candidate_aliases"],
    json!({"lab/qual-library-old":"lab/qual-library"})
  );
  let projected_dependencies = projection["dependencies"].as_object().unwrap();
  assert_eq!(projected_dependencies.len(), 2);
  assert!(projected_dependencies.contains_key("lab/qual-base"));
  assert!(projected_dependencies.contains_key("lab/qual-library"));
  assert_eq!(
    read_json(checked.join("graph-0/managed-replay/stop.json"))["terminal"]["outcome"],
    "confirmed"
  );

  let store = checked.join("isolated-store/data/state/packages/.identity-v1");
  assert!(store.join(BASE).join("authority.json").is_file());
  assert!(store.join(LIBRARY).join("authority.json").is_file());
  let receipt = store.join(LIBRARY).join(VERSION).join("receipt.json");
  let original = fs::read(&receipt).unwrap();
  let mut tampered: Value = serde_json::from_slice(&original).unwrap();
  assert_eq!(
    tampered["dependency_aliases"],
    json!({"lab/qual-base-old":"lab/qual-base"})
  );
  tampered["dependency_aliases"] = json!({"lab/qual-base-old":"lab/incorrect"});
  fs::write(&receipt, tampered.to_string()).unwrap();
  fs::remove_file(home.join("config/package-centers.toml")).unwrap();
  fs::remove_dir_all(home.join("data/isos/package-indices")).unwrap();
  fs::remove_dir_all(home.join("data/isos/state/packages")).unwrap();

  let release = ["release", "--checked", checked.to_str().unwrap()];
  let rejected = run(&release);
  assert!(!rejected.status.success());
  assert!(
    !preflight.exists(),
    "altered dependency receipt reached preflight: {}",
    String::from_utf8_lossy(&rejected.stderr)
  );
  fs::write(receipt, original).unwrap();
  for attempt in 1..=2 {
    let replayed = run(&release);
    let error = String::from_utf8_lossy(&replayed.stderr);
    assert!(!replayed.status.success());
    assert!(error.contains("cannot inspect GitHub releases"), "{error}");
    assert_eq!(
      fs::read_to_string(&preflight).unwrap(),
      "release list\n".repeat(attempt)
    );
  }
}
