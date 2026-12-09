//! Durable profile-wide selection and graph binding cutover.

use super::{ProfileSelections, selection_path};
use crate::{
  app::config::{self, Paths},
  domain::{graph::graph_contract::revision, packages},
  runtime::process::validate_deployment_name,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
  collections::{BTreeMap, BTreeSet},
  fs,
  io::{ErrorKind, Read, Write},
  os::unix::fs::{MetadataExt, OpenOptionsExt},
  path::{Path, PathBuf},
};

const SCHEMA_VERSION: u32 = 1;
const MAX_RECORD_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Binding {
  pub deployment: String,
  pub pool: String,
  pub revision: String,
  pub generation: String,
  pub before_sha256: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Journal {
  pub approval: String,
  pub selection_before_sha256: String,
  pub selection_after: String,
  pub bindings: Vec<Binding>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
  schema_version: u32,
  profile_scope_sha256: String,
  intent_sha256: String,
  intent: Journal,
}

struct WriteTarget {
  path: PathBuf,
  before_sha256: Option<String>,
  after: Vec<u8>,
  fault_stage: &'static str,
}

pub(crate) fn path(paths: &Paths) -> PathBuf {
  paths.config.join("profile-cutover.json")
}

pub(crate) fn ensure_idle(paths: &Paths) -> Result<()> {
  match fs::symlink_metadata(path(paths)) {
    Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
    Ok(_) => anyhow::bail!(
      "profile cutover recovery is pending; retry graph cutover with the same approval"
    ),
    Err(error) => Err(error).context("inspect profile cutover journal"),
  }
}

pub(crate) fn selection_digest(paths: &Paths) -> Result<String> {
  digest_file(&selection_path(paths))?.context("profile package selection missing")
}

pub(crate) fn binding_digest(paths: &Paths, deployment: &str) -> Result<Option<String>> {
  let binding = checked_binding_path(paths, deployment)?;
  digest_file(&binding)
}

pub(crate) fn read(paths: &Paths) -> Result<Option<Journal>> {
  let Some(bytes) = read_regular(&path(paths))? else {
    return Ok(None);
  };
  let record: Record = serde_json::from_slice(&bytes).context("invalid profile cutover journal")?;
  ensure!(
    record.schema_version == SCHEMA_VERSION && record.profile_scope_sha256 == scope(paths)?,
    "profile cutover journal belongs to a different home or schema"
  );
  ensure!(
    record.intent_sha256 == revision(&serde_json::to_vec(&record.intent)?),
    "profile cutover journal intent digest mismatch"
  );
  targets(paths, &record.intent)?;
  Ok(Some(record.intent))
}

/// Persist intent before replacing selections or graph bindings. The caller holds
/// both the manager and store locks until it completes or returns an error.
pub(crate) fn begin(paths: &Paths, journal: &Journal) -> Result<()> {
  ensure_idle(paths)?;
  let writes = targets(paths, journal)?;
  for write in &writes {
    ensure!(
      digest_file(&write.path)? == write.before_sha256,
      "profile cutover input changed: {}",
      write.path.display()
    );
  }
  let original =
    read_regular(&selection_path(paths))?.context("profile package selection missing")?;
  ensure_same_pins(&original, &journal.selection_after)?;
  let encoded = serde_json::to_vec(&Record {
    schema_version: SCHEMA_VERSION,
    profile_scope_sha256: scope(paths)?,
    intent_sha256: revision(&serde_json::to_vec(journal)?),
    intent: journal.clone(),
  })?;
  ensure!(
    encoded.len() as u64 <= MAX_RECORD_BYTES,
    "profile cutover journal is too large"
  );
  let mut staged = tempfile::NamedTempFile::new_in(&paths.config)?;
  staged.write_all(&encoded)?;
  staged.as_file().sync_all()?;
  staged
    .persist_noclobber(path(paths))
    .context("publish profile cutover journal")?;
  sync_dir(&paths.config).context("sync profile cutover intent before activation")
}

/// Roll forward the exact approved intent. Before calling this under both locks,
/// revalidate the staged graph generations recorded in the journal.
pub(crate) fn finish(paths: &Paths, journal: &Journal, approval: &str) -> Result<()> {
  finish_with(paths, journal, approval, |target| {
    #[cfg(debug_assertions)]
    ensure!(
      !crate::domain::graph::generated::test_fail_parent_sync(&target.path, target.fault_stage),
      "profile cutover activation uncertain; retry the same approval"
    );
    sync_target_parent(&target.path)
      .with_context(|| format!("sync profile cutover {}", target.fault_stage))
  })
}

fn finish_with(
  paths: &Paths,
  journal: &Journal,
  approval: &str,
  mut sync_after_write: impl FnMut(&WriteTarget) -> Result<()>,
) -> Result<()> {
  ensure!(
    approval == journal.approval && read(paths)?.as_ref() == Some(journal),
    "profile cutover approval does not match pending intent"
  );
  let writes = targets(paths, journal)?;
  // Refuse an external edit before modifying even the first target.
  for target in &writes {
    target.already_applied()?;
  }
  for binding in &journal.bindings {
    paths.preflight_graph_binding(&binding.deployment)?;
  }
  // Also make a journal durable when resuming an interrupted initial sync.
  sync_dir(&paths.config).context("sync profile cutover intent before activation")?;
  for target in &writes {
    if target.already_applied()? {
      sync_target_parent(&target.path)?;
    } else {
      config::atomic_write(&target.path, &target.after)?;
      sync_after_write(target)?;
    }
  }
  for target in &writes {
    ensure!(
      target.already_applied()?,
      "profile cutover target changed during activation: {}",
      target.path.display()
    );
  }
  fs::remove_file(path(paths)).context("remove completed profile cutover journal")?;
  sync_dir(&paths.config).context("sync completed profile cutover")
}

impl WriteTarget {
  fn already_applied(&self) -> Result<bool> {
    let current = digest_file(&self.path)?;
    let after_sha256 = revision(&self.after);
    if current.as_deref() == Some(&after_sha256) {
      return Ok(true);
    }
    ensure!(
      current == self.before_sha256,
      "profile cutover input changed: {}",
      self.path.display()
    );
    Ok(false)
  }
}

fn targets(paths: &Paths, journal: &Journal) -> Result<Vec<WriteTarget>> {
  ensure!(
    valid_digest(&journal.approval) && valid_digest(&journal.selection_before_sha256),
    "invalid profile cutover digest"
  );
  desired_selections(&journal.selection_after)?;
  ensure!(
    !journal.bindings.is_empty(),
    "profile cutover has no target deployments"
  );
  let mut writes = Vec::with_capacity(1 + journal.bindings.len());
  writes.push(WriteTarget {
    path: selection_path(paths),
    before_sha256: Some(journal.selection_before_sha256.clone()),
    after: journal.selection_after.as_bytes().to_vec(),
    fault_stage: "profile-selection",
  });
  let mut deployment_names = BTreeSet::new();
  for binding in &journal.bindings {
    ensure!(
      deployment_names.insert(binding.deployment.as_str())
        && valid_digest(&binding.revision)
        && valid_digest(&binding.generation)
        && binding.before_sha256.as_deref().is_none_or(valid_digest),
      "invalid or duplicate profile cutover binding"
    );
    validate_deployment_name(&binding.pool)?;
    writes.push(WriteTarget {
      path: checked_binding_path(paths, &binding.deployment)?,
      before_sha256: binding.before_sha256.clone(),
      after: serde_json::to_vec(&serde_json::json!({
        "pool_name": binding.pool,
        "revision": binding.revision,
        "cutover_approval": journal.approval,
      }))?,
      fault_stage: "graph",
    });
  }
  Ok(writes)
}

fn desired_selections(after: &str) -> Result<BTreeMap<String, String>> {
  let ProfileSelections::Uuid(selection) = serde_json::from_str(after)? else {
    anyhow::bail!("profile cutover target must select UUID archive slots");
  };
  ensure!(
    selection.schema_version == 1 && !selection.packages.is_empty(),
    "invalid profile cutover UUID selection"
  );
  let mut pins = BTreeMap::new();
  let mut uuids = BTreeSet::new();
  for (id, package) in selection.packages {
    packages::validate_identity(&id, &package.version)?;
    packages::lineage::validate_uuid(&package.uuid)?;
    ensure!(
      uuids.insert(package.uuid) && valid_digest(&package.receipt_sha256),
      "invalid or duplicate profile cutover UUID slot"
    );
    pins.insert(id, package.version);
  }
  Ok(pins)
}

fn ensure_same_pins(before: &[u8], after: &str) -> Result<()> {
  let ProfileSelections::Named(previous) = serde_json::from_slice(before)? else {
    anyhow::bail!("profile cutover source must use named archive slots");
  };
  ensure!(
    previous == desired_selections(after)?,
    "profile cutover must preserve every selected package ID and version"
  );
  Ok(())
}

fn checked_binding_path(paths: &Paths, deployment: &str) -> Result<PathBuf> {
  validate_deployment_name(deployment)?;
  let binding = paths.graph_binding_path(deployment);
  let directory = binding.parent().context("deployment directory missing")?;
  match fs::symlink_metadata(directory) {
    Ok(metadata) => ensure!(
      metadata.is_dir(),
      "unsafe profile cutover binding directory"
    ),
    Err(error) if error.kind() == ErrorKind::NotFound => {}
    Err(error) => return Err(error.into()),
  }
  Ok(binding)
}

fn scope(paths: &Paths) -> Result<String> {
  ensure!(
    fs::symlink_metadata(&paths.config)?.is_dir(),
    "unsafe profile cutover configuration directory"
  );
  Ok(revision(
    fs::canonicalize(&paths.config)?
      .as_os_str()
      .as_encoded_bytes(),
  ))
}

fn read_regular(path: &Path) -> Result<Option<Vec<u8>>> {
  let file = match fs::OpenOptions::new()
    .read(true)
    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
    .open(path)
  {
    Ok(file) => file,
    Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
    Err(error) => return Err(error.into()),
  };
  let metadata = file.metadata()?;
  ensure!(
    metadata.is_file() && metadata.nlink() == 1 && metadata.len() <= MAX_RECORD_BYTES,
    "unsafe or oversized profile cutover state"
  );
  let mut bytes = Vec::new();
  file.take(MAX_RECORD_BYTES + 1).read_to_end(&mut bytes)?;
  ensure!(
    bytes.len() as u64 <= MAX_RECORD_BYTES,
    "oversized profile cutover state"
  );
  Ok(Some(bytes))
}

fn digest_file(path: &Path) -> Result<Option<String>> {
  Ok(read_regular(path)?.as_deref().map(revision))
}

fn valid_digest(value: &str) -> bool {
  value.len() == 64
    && value
      .bytes()
      .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn sync_dir(directory: &Path) -> Result<()> {
  fs::File::open(directory)?.sync_all()?;
  Ok(())
}

fn sync_target_parent(path: &Path) -> Result<()> {
  sync_dir(
    path
      .parent()
      .context("profile cutover target parent missing")?,
  )
  .context("profile cutover activation uncertain; retry the same approval")
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  fn fixture() -> (tempfile::TempDir, Paths, Journal) {
    let home = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(home.path()).unwrap();
    fs::create_dir_all(&paths.config).unwrap();
    config::atomic_write(&selection_path(&paths), br#"{"example/camera":"1.2.3"}"#).unwrap();
    let first = paths.graph_binding_path("default");
    config::atomic_write(&first, br#"{"pool_name":"named"}"#).unwrap();
    let make_binding = |deployment: &str, pool: &str| Binding {
      deployment: deployment.into(),
      pool: pool.into(),
      revision: revision(pool.as_bytes()),
      generation: revision(deployment.as_bytes()),
      before_sha256: binding_digest(&paths, deployment).unwrap(),
    };
    let journal = Journal {
      approval: "a".repeat(64),
      selection_before_sha256: selection_digest(&paths).unwrap(),
      selection_after: json!({
        "schema_version": 1,
        "packages": {
          "example/camera": {
            "version": "1.2.3",
            "uuid": "9b2c44dc-50a2-425b-b752-b9e212b42615",
            "receipt_sha256": "b".repeat(64)
          }
        }
      })
      .to_string(),
      bindings: vec![
        make_binding("default", "uuid-main"),
        make_binding("optional", "uuid-spare"),
      ],
    };
    (home, paths, journal)
  }

  #[test]
  fn recovers_after_selection_and_binding_activation_interruptions() {
    let (_home, paths, journal) = fixture();
    begin(&paths, &journal).unwrap();
    assert_eq!(read(&paths).unwrap().as_ref(), Some(&journal));
    assert_eq!(
      selection_digest(&paths).unwrap(),
      journal.selection_before_sha256
    );
    assert!(!paths.graph_binding_path("optional").exists());
    assert!(ensure_idle(&paths).is_err());
    assert!(finish(&paths, &journal, "wrong approval").is_err());

    let failed = finish_with(&paths, &journal, &journal.approval, |target| {
      ensure!(
        target.fault_stage != "profile-selection",
        "selection sync interrupted"
      );
      sync_target_parent(&target.path)
    })
    .unwrap_err();
    assert!(failed.to_string().contains("selection sync interrupted"));
    assert_eq!(
      selection_digest(&paths).unwrap(),
      revision(journal.selection_after.as_bytes())
    );
    assert_eq!(paths.bound_graph_name("default"), "named");
    assert!(ensure_idle(&paths).is_err());

    let pending = read(&paths).unwrap().unwrap();
    let failed = finish_with(&paths, &pending, &journal.approval, |target| {
      ensure!(target.fault_stage != "graph", "binding sync interrupted");
      sync_target_parent(&target.path)
    })
    .unwrap_err();
    assert!(failed.to_string().contains("binding sync interrupted"));
    assert_eq!(paths.bound_graph_name("default"), "uuid-main");
    assert!(!paths.graph_binding_path("optional").exists());
    assert!(ensure_idle(&paths).is_err());

    let pending = read(&paths).unwrap().unwrap();
    finish(&paths, &pending, &journal.approval).unwrap();
    ensure_idle(&paths).unwrap();
    assert_eq!(paths.bound_graph_name("default"), "uuid-main");
    assert_eq!(paths.bound_graph_name("optional"), "uuid-spare");
    assert_eq!(
      serde_json::from_slice::<serde_json::Value>(
        &fs::read(paths.graph_binding_path("default")).unwrap()
      )
      .unwrap()["cutover_approval"],
      journal.approval
    );
  }

  #[test]
  fn refuses_external_edits_before_replacing_any_state() {
    let (_home, paths, journal) = fixture();
    begin(&paths, &journal).unwrap();
    config::atomic_write(
      &paths.graph_binding_path("optional"),
      br#"{"pool_name":"unrelated"}"#,
    )
    .unwrap();
    assert!(finish(&paths, &journal, &journal.approval).is_err());
    assert_eq!(
      selection_digest(&paths).unwrap(),
      journal.selection_before_sha256
    );
    assert_eq!(paths.bound_graph_name("default"), "named");
    assert_eq!(paths.bound_graph_name("optional"), "unrelated");
    assert!(ensure_idle(&paths).is_err());
  }

  #[test]
  fn damaged_intent_keeps_recovery_guard_closed() {
    let (_home, paths, journal) = fixture();
    begin(&paths, &journal).unwrap();
    let mut corrupted: serde_json::Value =
      serde_json::from_slice(&fs::read(path(&paths)).unwrap()).unwrap();
    corrupted["intent"]["bindings"][0]["pool"] = json!("valid-but-different");
    config::atomic_write(&path(&paths), &serde_json::to_vec(&corrupted).unwrap()).unwrap();
    let error = read(&paths).unwrap_err();
    assert!(error.to_string().contains("intent digest mismatch"));
    assert!(finish(&paths, &journal, &journal.approval).is_err());
    assert_eq!(
      selection_digest(&paths).unwrap(),
      journal.selection_before_sha256
    );
    assert_eq!(paths.bound_graph_name("default"), "named");
    assert!(ensure_idle(&paths).is_err());
  }

  #[test]
  fn begin_preserves_selected_package_ids_and_versions() {
    let (_home, paths, mut journal) = fixture();
    journal.selection_after = journal.selection_after.replace("1.2.3", "2.0.0");
    assert!(begin(&paths, &journal).is_err());
    assert_eq!(
      selection_digest(&paths).unwrap(),
      journal.selection_before_sha256
    );
    ensure_idle(&paths).unwrap();
  }
}
