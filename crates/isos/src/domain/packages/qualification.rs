//! Stage exact archived dependencies for package check and publication replay.

mod projection;
pub(crate) use projection::Projection;
use super::{Paths, Release, VerifiedPackage, checked_root, package_path, plan, release, verify};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
  fs, io,
  io::Read,
  os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
  path::Path,
  sync::Arc,
};

const MAX_STAGED_BYTES: u64 = 16_000_000_000;
const MAX_STAGED_ENTRIES: usize = 65_536;
const LEGACY_ATTESTATION: &str = "isos.package-qualification@v1";
const DEPENDENCY_ATTESTATION: &str = "isos.package-qualification@v2";
const SIGNED_ATTESTATION: &str = "isos.package-qualification@v3";

pub(super) enum Inputs {
  Named(Vec<DependencyProof>),
  Signed(Arc<Projection>),
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DependencyProof {
  id: String,
  version: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  uuid: Option<String>,
  manifest_sha256: String,
  asset_sha256: String,
  payload_sha256: String,
}

impl DependencyProof {
  fn verified(package: &VerifiedPackage) -> Result<Self> {
    let receipt = &package.receipt;
    ensure!(
      package.root == package.store
        && matches!(
          receipt.source_kind.as_deref(),
          Some("approved_catalog" | "local_candidate")
        ),
      "qualification requires an installed archive for {}@{}",
      package.release.id,
      package.release.version
    );
    Ok(Self {
      id: package.release.id.clone(),
      version: package.release.version.clone(),
      uuid: receipt.package_uuid.clone(),
      manifest_sha256: receipt
        .release_sha256
        .clone()
        .context("verified manifest digest missing")?,
      asset_sha256: receipt
        .asset_sha256
        .clone()
        .context("verified archive digest missing")?,
      payload_sha256: receipt
        .payload_sha256
        .clone()
        .context("verified payload digest missing")?,
    })
  }
}

fn uses_dependency_attestation(release: &Release) -> bool {
  release.schema_version == release::UUID_DEPENDENCY_SCHEMA && !release.dependencies.is_empty()
}

pub(super) fn add_inputs(attestation: &mut Value, inputs: Option<&Inputs>) -> Result<()> {
  match inputs {
    None => {}
    Some(Inputs::Named(proofs)) => {
      attestation["schema_version"] = 2.into();
      attestation["contract"] = DEPENDENCY_ATTESTATION.into();
      attestation["dependencies"] = serde_json::to_value(proofs)?;
    }
    Some(Inputs::Signed(projection)) => {
      attestation["schema_version"] = 3.into();
      attestation["contract"] = SIGNED_ATTESTATION.into();
      attestation["dependency_projection"] = serde_json::to_value(projection.as_ref())?;
    }
  }
  Ok(())
}

pub(super) fn attestation_limit(release: &Release) -> u64 {
  if uses_dependency_attestation(release) {
    1_048_576
  } else {
    65_536
  }
}

pub(super) fn read_inputs(release: &Release, attestation: &Value) -> Result<Option<Inputs>> {
  if uses_dependency_attestation(release) {
    if attestation["contract"] == SIGNED_ATTESTATION && attestation["schema_version"] == 3 {
      return Ok(Some(Inputs::Signed(Arc::new(serde_json::from_value(
        attestation["dependency_projection"].clone(),
      )?))));
    }
    ensure!(
      attestation["contract"] == DEPENDENCY_ATTESTATION && attestation["schema_version"] == 2,
      "UUID dependencies require a dependency-bound qualification attestation"
    );
    let proofs: Vec<DependencyProof> = serde_json::from_value(attestation["dependencies"].clone())?;
    ensure!(
      !proofs.is_empty() && proofs.len() <= super::MAX_DEPENDENCY_CLOSURE,
      "invalid qualification dependency closure size"
    );
    return Ok(Some(Inputs::Named(proofs)));
  }
  ensure!(
    attestation["contract"] == LEGACY_ATTESTATION && attestation["schema_version"] == 1,
    "unsupported qualification attestation"
  );
  Ok(None)
}

pub(super) fn check_dependencies(
  source: &Paths,
  target: &mut Paths,
  candidate: VerifiedPackage,
  center: Option<&str>,
) -> Result<Option<Inputs>> {
  if let Some(center) = center.filter(|_| uses_dependency_attestation(&candidate.release)) {
    let _lock = crate::domain::profiles::StoreLock::take(source)?;
    let (id, version) = (
      candidate.release.id.clone(),
      candidate.release.version.clone(),
    );
    let projection = Arc::new(Projection::select(source, candidate, center)?);
    let candidate = super::verify_named(target, &id, &version)?;
    projection.stage(source, target, candidate)?;
    target.qualification_projection = Some(projection.clone());
    return Ok(Some(Inputs::Signed(projection)));
  }
  Ok(stage_dependencies(source, target, candidate, None)?.map(Inputs::Named))
}

pub(super) fn replay_dependencies(
  source: &Paths,
  target: &mut Paths,
  candidate: VerifiedPackage,
  expected: Option<&Inputs>,
) -> Result<()> {
  match expected {
    Some(Inputs::Signed(projection)) => {
      let _lock = crate::domain::profiles::StoreLock::take(source)?;
      projection.stage(source, target, candidate)?;
      target.qualification_projection = Some(projection.clone());
    }
    Some(Inputs::Named(proofs)) => {
      stage_dependencies(source, target, candidate, Some(proofs))?;
    }
    None => {
      ensure!(
        !uses_dependency_attestation(&candidate.release),
        "missing checked dependency inputs"
      );
    }
  }
  Ok(())
}

struct CopyBudget {
  bytes: u64,
  entries: usize,
}

impl CopyBudget {
  fn account(&mut self, metadata: &fs::Metadata) -> Result<()> {
    self.entries = self
      .entries
      .checked_sub(1)
      .context("qualification dependency staging exceeds the entry limit")?;
    if metadata.is_file() {
      self.bytes = self
        .bytes
        .checked_sub(metadata.len())
        .context("qualification dependency staging exceeds the byte or free-space limit")?;
    }
    Ok(())
  }
}

fn copy_file(source: &Path, target: &Path, metadata: &fs::Metadata) -> Result<()> {
  let mut input = fs::OpenOptions::new()
    .read(true)
    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
    .open(source)?;
  let opened = input.metadata()?;
  ensure!(
    opened.is_file()
      && opened.dev() == metadata.dev()
      && opened.ino() == metadata.ino()
      && opened.len() == metadata.len(),
    "qualification dependency changed while staging"
  );
  let mode = if metadata.permissions().mode() & 0o111 == 0 {
    0o600
  } else {
    0o700
  };
  let mut output = fs::OpenOptions::new()
    .create_new(true)
    .write(true)
    .mode(mode)
    .open(target)?;
  ensure!(
    io::copy(&mut input.by_ref().take(metadata.len() + 1), &mut output)? == metadata.len(),
    "qualification dependency size changed while staging"
  );
  Ok(())
}

fn copy_tree(source: &Path, target: &Path, budget: &mut CopyBudget) -> Result<()> {
  fs::create_dir_all(target)?;
  let mut pending = vec![(source.to_path_buf(), target.to_path_buf())];
  while let Some((from, to)) = pending.pop() {
    checked_root(&from)?;
    for entry in fs::read_dir(&from)? {
      let entry = entry?;
      let path = entry.path();
      ensure!(
        path.strip_prefix(source)?.as_os_str().len() <= 4096,
        "qualification dependency path exceeds the package limit"
      );
      let metadata = fs::symlink_metadata(&path)?;
      ensure!(
        metadata.is_dir() || metadata.is_file(),
        "qualification dependency contains a symlink or special file"
      );
      budget.account(&metadata)?;
      let target = to.join(entry.file_name());
      if metadata.is_dir() {
        fs::create_dir(&target)?;
        pending.push((path, target));
      } else {
        copy_file(&path, &target, &metadata)?;
      }
    }
  }
  Ok(())
}

/// Copy a fully verified archive closure and compare a checked receipt before
/// copying any bytes. A partial copy never reaches the replay package store.
pub(super) fn stage_dependencies(
  source: &Paths,
  target: &Paths,
  candidate: VerifiedPackage,
  expected: Option<&[DependencyProof]>,
) -> Result<Option<Vec<DependencyProof>>> {
  if !uses_dependency_attestation(&candidate.release) {
    ensure!(
      expected.is_none(),
      "unexpected qualification dependency closure"
    );
    return Ok(None);
  }
  let store = crate::domain::profiles::store(source)?;
  checked_root(&store).context("qualification requires a verified local dependency store")?;
  let _lock = crate::domain::profiles::StoreLock::take(source)?;
  let packages = super::resolve_installed_dependencies(source, candidate)?;
  let proofs = packages
    .iter()
    .map(DependencyProof::verified)
    .collect::<Result<Vec<_>>>()?;
  ensure!(
    expected.is_none_or(|expected| expected == proofs),
    "qualification dependency closure differs from checked inputs"
  );
  let mut budget = CopyBudget {
    bytes: plan::available_bytes(target)?.min(MAX_STAGED_BYTES),
    entries: MAX_STAGED_ENTRIES,
  };
  let store = crate::domain::profiles::store(target)?;
  let temporary = tempfile::Builder::new()
    .prefix(".qualification-")
    .tempdir_in(store)?;
  let scratch = Paths {
    config: temporary.path().join("config"),
    data: temporary.path().join("data"),
    runtime: temporary.path().join("run"),
    qualification_projection: None,
  };
  for (package, proof) in packages.iter().zip(&proofs) {
    let path = package_path(&scratch, &proof.id, &proof.version)?;
    copy_tree(&package.store, &path, &mut budget)?;
    let copied = verify(&scratch, &proof.id, &proof.version)?;
    ensure!(
      DependencyProof::verified(&copied)? == *proof,
      "qualification dependency differs after staging"
    );
  }
  for proof in &proofs {
    let from = package_path(&scratch, &proof.id, &proof.version)?;
    let to = package_path(target, &proof.id, &proof.version)?;
    ensure!(
      !to.try_exists()?,
      "qualification dependency target already exists"
    );
    fs::create_dir_all(
      to.parent()
        .context("qualification dependency target parent missing")?,
    )?;
    fs::rename(from, to)?;
  }
  Ok(Some(proofs))
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::domain::packages::{digest, install_local, lineage, link_with_manifest};
  use flate2::{Compression, write::GzEncoder};
  use serde_json::json;
  use std::path::PathBuf;

  const CANDIDATE: &str = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";
  const LIBRARY: &str = "18c78aec-ab04-4f05-a6b7-b5f193613f1a";
  const BASE: &str = "f4c5a9d1-b56e-4877-8802-216d69476dec";

  fn paths(home: &Path) -> Paths {
    Paths {
      config: home.join("config"),
      data: home.join("data"),
      runtime: home.join("run"),
      qualification_projection: None,
    }
  }

  fn fixture(
    out: &Path,
    id: &str,
    uuid: Option<&str>,
    dependencies: Value,
    content: &[u8],
  ) -> (Release, PathBuf) {
    let name = id.split_once('/').unwrap().1;
    let mut archive = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::default()));
    let mut add = |path: &str, bytes: &[u8], mode: u32| {
      let mut header = tar::Header::new_gnu();
      header.set_size(bytes.len() as u64);
      header.set_mode(mode);
      header.set_cksum();
      archive.append_data(&mut header, path, bytes).unwrap();
    };
    add("bin/verify", content, 0o755);
    let contracts = if let Some(uuid) = uuid {
      let lineage = lineage::Lineage::new(id, "1.0.0", uuid).unwrap();
      add(lineage::PATH, &serde_json::to_vec(&lineage).unwrap(), 0o644);
      vec![
        lineage::CONTRACT.to_owned(),
        format!("{}{uuid}", lineage::UUID_PREFIX),
      ]
    } else {
      Vec::new()
    };
    let bytes = archive.into_inner().unwrap().finish().unwrap();
    let path = out.join(format!("{name}.tar.gz"));
    fs::write(&path, &bytes).unwrap();
    let schema = if dependencies
      .as_array()
      .unwrap()
      .iter()
      .any(|edge| edge.get("uuid").is_some())
    {
      "0.2.4"
    } else {
      "0.2.3"
    };
    let release = serde_json::from_value(json!({
      "contract":"isos.package@v1","schema_version":schema,"id":id,"version":"1.0.0",
      "kind":"component","source_commit":"a".repeat(40),"contracts":contracts,
      "dependencies":dependencies,"node_contributions":{},"assets":[{
        "os":std::env::consts::OS,"arch":std::env::consts::ARCH,
        "url":format!("https://github.com/{id}/releases/download/v1.0.0/{name}.tar.gz"),
        "size_bytes":bytes.len(),"sha256":digest(&bytes)
      }]
    }))
    .unwrap();
    (release, path)
  }

  fn signed_alias_index(source: &Paths, base: &Release, library: &Release) {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use ring::{
      rand::SystemRandom,
      signature::{Ed25519KeyPair, KeyPair},
    };
    let key = Ed25519KeyPair::from_pkcs8(
      Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
        .unwrap()
        .as_ref(),
    )
    .unwrap();
    let now = chrono::Utc::now().timestamp();
    let bytes = serde_json::to_vec(&json!({
      "schema_version":2,"source_id":"test","revision":1,"generated_at":now,"expires_at":now+1800,
      "releases":[base, library],
      "package_names":[
        {"uuid":BASE,"current_id":"test/base","names":["test/base","test/old-base"],
         "releases":[{"id":"test/base","version":"1.0.0"}]},
        {"uuid":LIBRARY,"current_id":"test/library","names":["test/library","test/old-library"],
         "releases":[{"id":"test/library","version":"1.0.0"}]}
      ]
    }))
    .unwrap();
    fs::create_dir_all(&source.config).unwrap();
    fs::write(source.config.join("package-centers.toml"), format!(
      "[[sources]]\nid = \"test\"\nurl = \"https://fixture.invalid\"\npublic_key = \"{}\"\nnamespaces = [\"test\"]\nindex_schema = 2\n",
      hex::encode(key.public_key()),
    )).unwrap();
    let cache = source.data.join("package-indices");
    fs::create_dir_all(&cache).unwrap();
    fs::write(
      cache.join("test.v2.json"),
      json!({"success":true,"data":{
        "algorithm":"ed25519","key_id":digest(key.public_key().as_ref()),
        "payload":STANDARD.encode(&bytes),"signature":STANDARD.encode(key.sign(&bytes))
      }})
      .to_string(),
    )
    .unwrap();
  }

  #[test]
  fn signed_qualification_replays_aliases_and_original_uuid_receipts_offline() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let source = paths(&root.join("source"));
    let mut checked = paths(&root.join("checked"));
    let mut retry = paths(&root.join("retry"));
    let mut downloaded = paths(&root.join("downloaded"));
    let (base, base_asset) = fixture(root, "test/base", Some(BASE), json!([]), b"base");
    let (library, library_asset) = fixture(
      root,
      "test/library",
      Some(LIBRARY),
      json!([{"id":"test/old-base","version":"1.0.0","uuid":BASE}]),
      b"library",
    );
    signed_alias_index(&source, &base, &library);
    for (release, asset) in [(&base, &base_asset), (&library, &library_asset)] {
      let plan =
        plan::plan_center_store(&source, &release.id, "1.0.0", "test", true, true).unwrap();
      plan::execute_center(&source, &release.id, &plan, &plan.approval, Some(asset)).unwrap();
    }
    let (release, asset) = fixture(
      root,
      "test/candidate",
      Some(CANDIDATE),
      json!([{"id":"test/old-library","version":"1.0.0","uuid":LIBRARY}]),
      b"candidate",
    );
    let candidate = |paths: &Paths| {
      install_local(paths, &release, &asset).unwrap();
      super::super::verify_named(paths, &release.id, &release.version).unwrap()
    };
    let raw = candidate(&checked);
    let inputs = check_dependencies(&source, &mut checked, raw, Some("test")).unwrap();
    let mut attestation = json!({});
    add_inputs(&mut attestation, inputs.as_ref()).unwrap();
    assert_eq!(attestation["contract"], SIGNED_ATTESTATION);
    assert_eq!(
      attestation["dependency_projection"]["candidate_aliases"]["test/old-library"],
      "test/library"
    );
    let assert_aliases = |paths: &Paths| {
      let candidate = verify(paths, &release.id, &release.version).unwrap();
      assert_eq!(candidate.release.dependencies[0].id, "test/old-library");
      assert_eq!(
        candidate.receipt.dependency_name("test/old-library"),
        "test/library"
      );
      let child = verify(paths, "test/library", "1.0.0").unwrap();
      assert_eq!(child.store_uuid(), Some(LIBRARY));
      assert_eq!(child.receipt.dependency_name("test/old-base"), "test/base");
      assert_eq!(
        verify(paths, "test/base", "1.0.0").unwrap().store_uuid(),
        Some(BASE)
      );
      assert!(super::super::verify_named(paths, "test/library", "1.0.0").is_err());
      assert!(
        super::super::verify_named(paths, &release.id, &release.version)
          .unwrap()
          .receipt
          .dependency_aliases
          .is_empty()
      );
    };
    assert_aliases(&checked);
    fs::remove_dir_all(&source.data).unwrap();
    fs::remove_dir_all(&source.config).unwrap();
    let inputs = read_inputs(&release, &attestation).unwrap();
    let raw = candidate(&retry);
    replay_dependencies(&checked, &mut retry, raw, inputs.as_ref()).unwrap();
    assert_aliases(&retry);
    let raw = candidate(&downloaded);
    replay_dependencies(&retry, &mut downloaded, raw, inputs.as_ref()).unwrap();
    assert_aliases(&downloaded);

    let store = super::super::identity_store::path(&checked, LIBRARY, "1.0.0").unwrap();
    let receipt = store.join("receipt.json");
    let mut edited: Value = serde_json::from_slice(&fs::read(&receipt).unwrap()).unwrap();
    edited["center"]["revision"] = json!(42);
    fs::write(&receipt, edited.to_string()).unwrap();
    let mut rejected = paths(&root.join("rejected"));
    let raw = candidate(&rejected);
    let error = replay_dependencies(&checked, &mut rejected, raw, inputs.as_ref()).unwrap_err();
    assert!(
      error.to_string().contains("differs from checked inputs"),
      "{error:#}"
    );
    assert!(rejected.qualification_projection.is_none());
  }

  #[test]
  fn check_and_release_stage_exact_verified_archive_closures() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let source = paths(&root.join("source"));
    let check = paths(&root.join("check"));
    let rerun = paths(&root.join("rerun"));
    let download = paths(&root.join("download"));

    let (helper, helper_asset) = fixture(root, "test/helper", None, json!([]), b"helper");
    let (base, base_asset) = fixture(
      root,
      "test/base",
      Some(BASE),
      json!([{"id":"test/helper","version":"1.0.0"}]),
      b"base",
    );
    let (library, library_asset) = fixture(
      root,
      "test/library",
      Some(LIBRARY),
      json!([{"id":"test/base","version":"1.0.0","uuid":BASE}]),
      b"library",
    );
    for (release, archive) in [
      (&helper, &helper_asset),
      (&base, &base_asset),
      (&library, &library_asset),
    ] {
      install_local(&source, release, archive).unwrap();
    }
    let (root_release, asset) = fixture(
      root,
      "test/candidate",
      Some(CANDIDATE),
      json!([{"id":"test/library","version":"1.0.0","uuid":LIBRARY}]),
      b"candidate",
    );
    let candidate = |paths: &Paths| {
      install_local(paths, &root_release, &asset).unwrap();
      verify(paths, &root_release.id, &root_release.version).unwrap()
    };

    let proofs = stage_dependencies(&source, &check, candidate(&check), None)
      .unwrap()
      .unwrap();
    assert_eq!(proofs.len(), 3);
    assert_eq!(
      proofs.iter().map(|p| p.uuid.as_deref()).collect::<Vec<_>>(),
      vec![Some(BASE), None, Some(LIBRARY)]
    );
    let mut attestation = json!({"contract":LEGACY_ATTESTATION,"schema_version":1});
    assert!(read_inputs(&root_release, &attestation).is_err());
    let inputs = Inputs::Named(proofs);
    add_inputs(&mut attestation, Some(&inputs)).unwrap();
    let Inputs::Named(expected) = read_inputs(&root_release, &attestation).unwrap().unwrap() else {
      panic!("named qualification changed its input protocol");
    };
    let Inputs::Named(proofs) = inputs else {
      unreachable!()
    };
    assert_eq!(expected, proofs);
    assert_eq!(
      stage_dependencies(&check, &rerun, candidate(&rerun), Some(&expected))
        .unwrap()
        .unwrap(),
      expected
    );
    assert_eq!(
      stage_dependencies(&rerun, &download, candidate(&download), Some(&expected))
        .unwrap()
        .unwrap(),
      expected
    );

    // A verified replacement with the same UUID cannot substitute for the checked bytes.
    let base_path = package_path(&check, &base.id, &base.version).unwrap();
    fs::remove_dir_all(&base_path).unwrap();
    let (replacement, replacement_asset) = fixture(
      root,
      &base.id,
      Some(BASE),
      json!([{"id":"test/helper","version":"1.0.0"}]),
      b"changed bytes",
    );
    install_local(&check, &replacement, &replacement_asset).unwrap();
    let rejected = paths(&root.join("rejected"));
    let error =
      stage_dependencies(&check, &rejected, candidate(&rejected), Some(&expected)).unwrap_err();
    assert!(
      error.to_string().contains("differs from checked inputs"),
      "{error:#}"
    );
    assert!(
      !package_path(&rejected, &base.id, &base.version)
        .unwrap()
        .exists()
    );
  }

  #[test]
  fn qualification_rejects_linked_and_wrong_uuid_dependencies() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let source = paths(&root.join("source"));
    let target = paths(&root.join("check"));
    let (root_release, asset) = fixture(
      root,
      "test/candidate",
      Some(CANDIDATE),
      json!([{"id":"test/library","version":"1.0.0","uuid":LIBRARY}]),
      b"candidate",
    );
    install_local(&target, &root_release, &asset).unwrap();
    let candidate = || verify(&target, &root_release.id, &root_release.version).unwrap();
    let (wrong, wrong_asset) = fixture(root, "test/library", Some(BASE), json!([]), b"wrong");
    let source_path = install_local(&source, &wrong, &wrong_asset).unwrap();
    assert!(stage_dependencies(&source, &target, candidate(), None).is_err());
    fs::remove_dir_all(source_path).unwrap();

    let (right, _) = fixture(root, "test/library", Some(LIBRARY), json!([]), b"library");
    let linked = root.join("linked");
    fs::create_dir(&linked).unwrap();
    let lineage = lineage::Lineage::new(&right.id, &right.version, LIBRARY).unwrap();
    fs::write(
      linked.join(lineage::PATH),
      serde_json::to_vec(&lineage).unwrap(),
    )
    .unwrap();
    let manifest = root.join("link.json");
    fs::write(&manifest, serde_json::to_vec(&right).unwrap()).unwrap();
    link_with_manifest(&source, &right.id, &right.version, &linked, Some(&manifest)).unwrap();
    let error = stage_dependencies(&source, &target, candidate(), None).unwrap_err();
    assert!(
      error.to_string().contains("requires an installed archive"),
      "{error:#}"
    );
    assert!(
      !package_path(&target, &right.id, &right.version)
        .unwrap()
        .exists()
    );
  }
}
