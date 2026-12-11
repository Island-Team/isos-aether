//! Complete graph contributions are copied into a profile without activating them.
use super::{checked_file, digest, read_bounded, verify};
use crate::{app::config::Paths, domain::graph::graph_contract};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, io::Write, path::PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageGraph {
  pub id: String,
  pub description: String,
  pub path: String,
  pub sha256: String,
}

pub fn validate_registry(graphs: &[PackageGraph]) -> Result<()> {
  ensure!(
    graphs.len() <= 64,
    "package graph registry exceeds 64 entries"
  );
  let mut ids = BTreeSet::new();
  for graph in graphs {
    crate::runtime::process::validate_deployment_name(&graph.id)?;
    ensure!(ids.insert(&graph.id), "duplicate package graph ID");
    ensure!(
      graph.description.len() <= 1024,
      "package graph description exceeds 1024 bytes"
    );
    ensure!(
      !graph.path.is_empty()
        && !graph.path.starts_with('/')
        && graph
          .path
          .split('/')
          .all(|part| !matches!(part, "" | "." | "..")),
      "unsafe package graph path"
    );
    ensure!(
      graph.sha256.len() == 64 && graph.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()),
      "invalid package graph SHA-256"
    );
  }
  Ok(())
}

pub fn list(paths: &Paths, id: &str, version: &str) -> Result<Vec<PackageGraph>> {
  Ok(verify(paths, id, version)?.release.graphs)
}

/// Read only verified, bounded graph bytes. Dependency preparation belongs to the caller.
pub fn read(paths: &Paths, id: &str, version: &str, graph_id: &str) -> Result<Vec<u8>> {
  let package = verify(paths, id, version)?;
  let graph = package
    .release
    .graphs
    .iter()
    .find(|graph| graph.id == graph_id)
    .context("package graph not found")?;
  let bytes = read_graph(&package.root, graph)?;
  Ok(bytes)
}

fn read_graph(root: &std::path::Path, graph: &PackageGraph) -> Result<Vec<u8>> {
  let path = checked_file(root, &graph.path, false)?;
  let bytes = read_bounded(&path, graph_contract::MAX_GRAPH_BYTES as u64)?;
  ensure!(
    digest(&bytes).eq_ignore_ascii_case(&graph.sha256),
    "package graph digest mismatch"
  );
  validate_graph(&bytes)?;
  Ok(bytes)
}

pub(super) fn validate_payload(root: &std::path::Path, release: &super::Release) -> Result<()> {
  for graph in &release.graphs {
    read_graph(root, graph)?;
  }
  Ok(())
}

fn validate_graph(bytes: &[u8]) -> Result<()> {
  let saved = graph_contract::parse(bytes)?;
  ensure!(
    graph_contract::version_diagnostic(&saved.value).is_none(),
    "unsupported package graph version"
  );
  crate::domain::packages::collect_pins(&saved.value)?;
  if saved.value.get("requirements").is_some() {
    crate::domain::graph::requirements::validate(&saved.value)?;
  }
  Ok(())
}

/// Publish a new draft. Atomic no-clobber publication preserves existing user edits.
pub fn import(paths: &Paths, name: &str, bytes: &[u8]) -> Result<PathBuf> {
  crate::runtime::process::validate_deployment_name(name)?;
  validate_graph(bytes)?;
  let _lock = crate::runtime::lock::Lock::take(paths)?;
  let destination = paths.graph_pool_path(name);
  let parent = destination.parent().context("graph pool has no parent")?;
  fs::create_dir_all(parent)?;
  ensure!(
    fs::symlink_metadata(parent)?.file_type().is_dir(),
    "unsafe graph pool directory"
  );
  let mut staged = tempfile::NamedTempFile::new_in(parent)?;
  staged.write_all(bytes)?;
  staged.as_file().sync_all()?;
  staged
    .persist_noclobber(&destination)
    .context("graph pool name already exists or cannot be written")?;
  fs::File::open(parent)?.sync_all()?;
  Ok(destination)
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn imported_graph_preserves_existing_draft_and_rejects_invalid_input() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let bytes = br#"{"version":"0.2.1","nodes":{},"robots":{"robot":{"name":"Robot"}},"eos_instances":{"primary":{"robot_id":"robot"}},"requirements":{"isos_min_inclusive":"0.2.2","isos_max_exclusive":"0.2.3","packages":{}}}"#;
    let path = import(&paths, "demo", bytes).unwrap();
    fs::write(&path, b"user edits").unwrap();
    assert!(import(&paths, "demo", bytes).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"user edits");
    assert!(import(&paths, "../escape", bytes).is_err());
    assert!(import(&paths, "invalid", b"{}").is_err());
  }
  #[test]
  fn graph_payload_rejects_digest_mismatch_symlink_and_oversize() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("demo.json");
    fs::write(&path, b"{}").unwrap();
    let mut graph = PackageGraph {
      id: "demo".into(),
      description: String::new(),
      path: "demo.json".into(),
      sha256: "a".repeat(64),
    };
    assert!(
      read_graph(temp.path(), &graph)
        .unwrap_err()
        .to_string()
        .contains("digest mismatch")
    );
    graph.sha256 = digest(b"{}");
    assert!(read_graph(temp.path(), &graph).is_err());
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink("outside.json", &path).unwrap();
    assert!(
      read_graph(temp.path(), &graph)
        .unwrap_err()
        .to_string()
        .contains("symlink")
    );
    fs::remove_file(&path).unwrap();
    fs::write(&path, vec![b' '; graph_contract::MAX_GRAPH_BYTES + 1]).unwrap();
    assert!(
      read_graph(temp.path(), &graph)
        .unwrap_err()
        .to_string()
        .contains("too large")
    );
  }

  #[test]
  fn registry_rejects_duplicate_ids_and_unsafe_paths() {
    let graph = PackageGraph {
      id: "demo".into(),
      description: "Example".into(),
      path: "graphs/demo.nodes.json".into(),
      sha256: "a".repeat(64),
    };
    assert!(validate_registry(std::slice::from_ref(&graph)).is_ok());
    assert!(validate_registry(&[graph.clone(), graph.clone()]).is_err());
    for path in ["../escape", "/absolute", "graphs//demo", "graphs/./demo"] {
      assert!(
        validate_registry(&[PackageGraph {
          path: path.into(),
          ..graph.clone()
        }])
        .is_err()
      );
    }
  }
}
