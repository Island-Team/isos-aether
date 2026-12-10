//! Shared source metadata fixture for the three package authoring front ends.
use serde_json::Value;
use std::{fs, path::Path, process::Command};

const REPOSITORY: &str = "https://github.com/fixture/package-authoring";
const DESCRIPTION: &str = "Verified package authoring fixture";

pub fn declare(checkout: &Path, compatibility: &str) {
  let path = checkout.join("isos-package.json");
  let mut source: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
  let package = source["package"].as_object_mut().unwrap();
  for (field, value) in [
    ("kind", "example".to_owned()),
    ("description", DESCRIPTION.to_owned()),
    ("license", "Apache-2.0".to_owned()),
    ("source_url", format!("{REPOSITORY}.git")),
  ] {
    package.insert(field.into(), Value::String(value));
  }
  let extra: toml::Table = toml::from_str(compatibility).unwrap();
  for (key, value) in extra {
    source[key] = serde_json::to_value(value).unwrap();
  }
  fs::write(path, serde_json::to_vec_pretty(&source).unwrap()).unwrap();
}

pub fn commit(checkout: &Path) -> String {
  let git = |args: &[&str]| {
    let output = Command::new("git")
      .current_dir(checkout)
      .args(args)
      .output()
      .unwrap();
    assert!(
      output.status.success(),
      "{args:?}: {}",
      String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
  };
  git(&["init", "--quiet", "--template="]);
  git(&["add", "."]);
  git(&[
    "-c",
    "user.name=SDK Fixture",
    "-c",
    "user.email=sdk-fixture@example.com",
    "-c",
    "commit.gpgsign=false",
    "-c",
    "core.hooksPath=/dev/null",
    "commit",
    "--quiet",
    "-m",
    "Build public SDK package fixture",
  ]);
  git(&["rev-parse", "HEAD"]).trim().into()
}

pub fn assert_metadata(release: &Value, version: &str, source_commit: &str) {
  assert_eq!(release["kind"], "example");
  assert_eq!(release["description"], DESCRIPTION);
  assert_eq!(release["license"], "Apache-2.0");
  assert_eq!(release["version"], version);
  assert_eq!(release["source_commit"], source_commit);
  assert_eq!(release["source_url"], REPOSITORY);
  assert_eq!(
    release["release_url"],
    format!("{REPOSITORY}/releases/tag/v{version}")
  );
  assert_eq!(
    release["assets"][0]["url"],
    format!("{REPOSITORY}/releases/download/v{version}/payload.tar.gz")
  );
}
