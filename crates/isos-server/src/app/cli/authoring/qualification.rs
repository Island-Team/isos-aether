//! Write and stage author-supplied probe files without changing their bytes.

use crate::domain::packages::{SOFTWARE_PROBE_MAX_BYTES, checked_file};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
  fs::{self, File},
  io::{ErrorKind, Read, Write},
  os::unix::fs::OpenOptionsExt,
  path::Path,
};

pub(super) fn write_scaffold_probe(source: &Path, relative: &str, case: Value) -> Result<()> {
  let path = source.join(relative);
  fs::create_dir(
    path
      .parent()
      .context("qualification directory is missing")?,
  )?;
  serde_json::to_writer_pretty(
    File::create(path)?,
    &json!({"schema_version": 1, "cases": [case]}),
  )?;
  Ok(())
}

pub(super) fn append_probe(
  source: &Path,
  relative: &str,
  archive: &mut tar::Builder<impl Write>,
) -> Result<()> {
  let path = match checked_file(source, relative, false) {
    Ok(path) => path,
    Err(error)
      if error
        .downcast_ref::<std::io::Error>()
        .is_some_and(|error| error.kind() == ErrorKind::NotFound) =>
    {
      return Ok(());
    }
    Err(error) => {
      return Err(error).with_context(|| format!("verify qualification probe {relative}"));
    }
  };
  let file = fs::OpenOptions::new()
    .read(true)
    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
    .open(path)
    .with_context(|| format!("open qualification probe {relative}"))?;
  let limit = SOFTWARE_PROBE_MAX_BYTES;
  let metadata = file.metadata()?;
  ensure!(
    metadata.is_file() && metadata.len() <= limit,
    "qualification probe {relative} must be a regular file within its byte limit"
  );
  let mut bytes = Vec::new();
  file.take(limit + 1).read_to_end(&mut bytes)?;
  ensure!(
    bytes.len() as u64 <= limit,
    "qualification probe {relative} exceeds its byte limit"
  );
  serde_json::from_slice::<Value>(&bytes)
    .with_context(|| format!("decode qualification probe {relative}"))?;
  let mut header = tar::Header::new_gnu();
  header.set_size(bytes.len() as u64);
  header.set_mode(0o644);
  archive.append_data(&mut header, relative, bytes.as_slice())?;
  Ok(())
}
