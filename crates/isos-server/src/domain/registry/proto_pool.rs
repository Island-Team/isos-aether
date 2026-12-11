//! Immutable source objects and per-build Protobuf import trees.

use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
  collections::BTreeMap,
  fs,
  io::{ErrorKind, Write},
  os::unix::fs::PermissionsExt,
  path::{Path, PathBuf},
};

const MAX_SOURCE_BYTES: u64 = 1024 * 1024;

pub(crate) fn collect_canonical(
  root: &Path,
  inputs: &mut BTreeMap<PathBuf, Vec<u8>>,
) -> Result<()> {
  fn collect(root: &Path, directory: &Path, inputs: &mut BTreeMap<PathBuf, Vec<u8>>) -> Result<()> {
    for entry in fs::read_dir(directory)? {
      let entry = entry?;
      let path = entry.path();
      let kind = entry.file_type()?;
      if kind.is_dir() {
        collect(root, &path, inputs)?;
      } else if path
        .extension()
        .is_some_and(|extension| extension == "proto")
      {
        ensure!(
          kind.is_file(),
          "canonical Protobuf source must be a regular file"
        );
        let bytes = crate::domain::packages::read_bounded(&path, MAX_SOURCE_BYTES)?;
        inputs.insert(path.strip_prefix(root)?.to_owned(), bytes);
      }
    }
    Ok(())
  }

  collect(root, root, inputs).context("stage canonical Protobuf sources")
}

fn verify_file(path: &Path, expected: &[u8], limit: u64) -> Result<()> {
  let metadata = fs::symlink_metadata(path)?;
  ensure!(
    metadata.is_file()
      && metadata.permissions().readonly()
      && crate::domain::packages::read_bounded(path, limit)? == expected,
    "invalid contract pool file at {}",
    path.display()
  );
  Ok(())
}

fn verify_tree(
  root: &Path,
  directory: &Path,
  inputs: &BTreeMap<PathBuf, Vec<u8>>,
) -> Result<usize> {
  ensure!(
    fs::symlink_metadata(directory)?.is_dir(),
    "invalid Protobuf snapshot directory"
  );
  let mut count = 0;
  for entry in fs::read_dir(directory)? {
    let entry = entry?;
    let path = entry.path();
    if entry.file_type()?.is_dir() {
      count += verify_tree(root, &path, inputs)?;
    } else {
      let expected = inputs
        .get(path.strip_prefix(root)?)
        .context("unexpected file in Protobuf snapshot")?;
      verify_file(&path, expected, MAX_SOURCE_BYTES)?;
      count += 1;
    }
  }
  Ok(count)
}

pub(crate) fn snapshot(root: &Path, inputs: &BTreeMap<PathBuf, Vec<u8>>) -> Result<PathBuf> {
  let objects = root.join("sources/sha256");
  let snapshots = root.join("snapshots");
  fs::create_dir_all(&objects)?;
  fs::create_dir_all(&snapshots)?;

  let mut index = BTreeMap::new();
  for (relative, bytes) in inputs {
    let digest = hex::encode(Sha256::digest(bytes));
    let object = objects.join(&digest);
    if !object.exists() {
      let mut staged = tempfile::NamedTempFile::new_in(&objects)?;
      staged.write_all(bytes)?;
      staged
        .as_file()
        .set_permissions(fs::Permissions::from_mode(0o444))?;
      match staged.persist_noclobber(&object) {
        Ok(_) => (),
        Err(error) if error.error.kind() == ErrorKind::AlreadyExists => (),
        Err(error) => return Err(error.error).context("publish Protobuf source object"),
      }
    }
    verify_file(&object, bytes, MAX_SOURCE_BYTES)?;
    index.insert(relative, digest);
  }

  let manifest = serde_json::to_vec(&index)?;
  let directory = snapshots.join(hex::encode(Sha256::digest(&manifest)));
  let proto = directory.join("proto");
  if !directory.exists() {
    let stage = tempfile::tempdir_in(&snapshots)?;
    let stage_proto = stage.path().join("proto");
    fs::create_dir(&stage_proto)?;
    for (relative, digest) in &index {
      let destination = stage_proto.join(relative);
      fs::create_dir_all(
        destination
          .parent()
          .context("locate staged import directory")?,
      )?;
      let object = objects.join(digest);
      if fs::hard_link(&object, &destination).is_err() {
        fs::copy(object, destination)?;
      }
    }
    let index_path = stage.path().join("inputs.json");
    fs::write(&index_path, &manifest)?;
    fs::set_permissions(index_path, fs::Permissions::from_mode(0o444))?;
    if let Err(error) = fs::rename(stage.path(), &directory) {
      if !directory.is_dir() {
        return Err(error).context("publish Protobuf snapshot");
      }
    }
  }

  verify_file(
    &directory.join("inputs.json"),
    &manifest,
    manifest.len() as u64,
  )?;
  ensure!(
    verify_tree(&proto, &proto, inputs)? == inputs.len(),
    "incomplete Protobuf snapshot"
  );
  Ok(proto)
}
