//! Snapshot explicitly declared checker files without exposing host paths.

use anyhow::{Context, Result, ensure};
use island_node_sdk::package_check::{InputFile, MAX_INPUTS, valid_input_id};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
  collections::BTreeMap,
  fmt, fs,
  io::{Read, Write},
  os::unix::fs::{MetadataExt, OpenOptionsExt},
  path::Path,
};

const MAX_INPUT_BYTES: u64 = 8 * 1_048_576;
const MAX_TOTAL_BYTES: u64 = 32 * 1_048_576;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InputDeclaration {
  pub id: String,
  pub section: String,
  pub field: String,
}

#[derive(Debug)]
pub(crate) struct CheckInputError {
  pub section: String,
  pub field: String,
  id: String,
  reason: &'static str,
}

impl fmt::Display for CheckInputError {
  fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(fmt, "Package checker input '{}' {}", self.id, self.reason)
  }
}

impl std::error::Error for CheckInputError {}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct CheckInputStamp {
  id: String,
  sha256: String,
}

struct Snapshot {
  sha256: String,
  bytes: Vec<u8>,
}

#[derive(Default)]
pub(crate) struct CheckInputs(BTreeMap<String, Snapshot>);

impl CheckInputs {
  pub(super) fn capture(
    declarations: &[InputDeclaration],
    config: &toml::Value,
    selected: Option<&[String]>,
  ) -> Result<Self> {
    Self::read(declarations, config, selected, true)
  }

  pub(super) fn fingerprint(
    declarations: &[InputDeclaration],
    config: &toml::Value,
    selected: Option<&[String]>,
  ) -> Result<Vec<CheckInputStamp>> {
    Ok(Self::read(declarations, config, selected, false)?.stamps())
  }

  fn read(
    declarations: &[InputDeclaration],
    config: &toml::Value,
    selected: Option<&[String]>,
    retain_bytes: bool,
  ) -> Result<Self> {
    ensure!(
      declarations.len() <= MAX_INPUTS,
      "too many package checker inputs"
    );
    let mut captured = BTreeMap::new();
    let mut remaining = MAX_TOTAL_BYTES;
    for declared in declarations {
      ensure!(
        valid_input_id(&declared.id),
        "invalid package checker input ID"
      );
      let Some(field) = declared.active_field(config, selected)? else {
        continue;
      };
      let (size, snapshot) = snapshot(
        Path::new(field),
        remaining.min(MAX_INPUT_BYTES),
        retain_bytes,
      )
      .with_context(|| {
        declared.error("must name a readable, stable regular file within the size limits")
      })?;
      remaining -= size;
      ensure!(
        captured.insert(declared.id.clone(), snapshot).is_none(),
        "duplicate package checker input ID"
      );
    }
    Ok(Self(captured))
  }

  pub(crate) fn stamps(&self) -> Vec<CheckInputStamp> {
    self
      .0
      .iter()
      .map(|(id, file)| CheckInputStamp {
        id: id.clone(),
        sha256: file.sha256.clone(),
      })
      .collect()
  }

  pub(super) fn protocol_files(&self) -> BTreeMap<String, InputFile> {
    self
      .0
      .iter()
      .map(|(id, file)| {
        (
          id.clone(),
          InputFile {
            path: format!("/inputs/{id}"),
            sha256: file.sha256.clone(),
          },
        )
      })
      .collect()
  }

  pub(super) fn stage(&self, directory: &Path) -> Result<bool> {
    if self.0.is_empty() {
      return Ok(false);
    }
    fs::create_dir(directory)?;
    for (id, snapshot) in &self.0 {
      let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o400)
        .open(directory.join(id))?;
      file.write_all(&snapshot.bytes)?;
    }
    Ok(true)
  }
}

impl InputDeclaration {
  fn error(&self, reason: &'static str) -> CheckInputError {
    CheckInputError {
      section: self.section.clone(),
      field: self.field.clone(),
      id: self.id.clone(),
      reason,
    }
  }

  fn active_field<'a>(
    &self,
    config: &'a toml::Value,
    selected: Option<&[String]>,
  ) -> Result<Option<&'a str>> {
    let section = if self.section == "host" {
      config.get("host")
    } else {
      let name = self
        .section
        .strip_prefix("services.")
        .context("invalid package checker input section")?;
      let section = config.get("services").and_then(|rows| rows.get(name));
      let active = selected.map_or(section.is_some(), |names| names.iter().any(|id| id == name));
      if !active {
        return Ok(None);
      }
      section
    };
    let path = section
      .and_then(|section| section.get(&self.field))
      .and_then(toml::Value::as_str)
      .filter(|path| !path.is_empty())
      .ok_or_else(|| self.error("requires a configured file path"))?;
    Ok(Some(path))
  }
}

fn snapshot(path: &Path, limit: u64, retain_bytes: bool) -> Result<(u64, Snapshot)> {
  ensure!(path.is_absolute(), "checker file path must be absolute");
  let mut file = open_regular(path)?;
  let before = file.metadata()?;
  ensure!(
    before.len() <= limit,
    "checker input exceeds its size limit"
  );
  let mut reader = (&mut file).take(limit + 1);
  let mut digest = Sha256::new();
  let mut bytes = Vec::new();
  let count = if retain_bytes {
    let count = reader.read_to_end(&mut bytes)? as u64;
    digest.update(&bytes);
    count
  } else {
    std::io::copy(&mut reader, &mut digest)?
  };
  ensure!(count <= limit, "checker input exceeds its size limit");
  let after = file.metadata()?;
  ensure!(
    count == before.len()
      && before.len() == after.len()
      && before.mtime() == after.mtime()
      && before.mtime_nsec() == after.mtime_nsec()
      && before.ctime() == after.ctime()
      && before.ctime_nsec() == after.ctime_nsec(),
    "checker input changed while being read"
  );
  Ok((
    count,
    Snapshot {
      sha256: hex::encode(digest.finalize()),
      bytes,
    },
  ))
}

#[cfg(target_os = "linux")]
fn open_regular(path: &Path) -> Result<fs::File> {
  use std::os::fd::AsRawFd;

  // Pin the inode for inspection without opening its data. A device, FIFO or
  // final-component link must never be opened for reading.
  let pinned = fs::OpenOptions::new()
    .read(true)
    .custom_flags(libc::O_PATH | libc::O_NOFOLLOW | libc::O_CLOEXEC)
    .open(path)?;
  let before = pinned.metadata()?;
  ensure!(before.is_file(), "checker input must be a regular file");
  let file = fs::OpenOptions::new()
    .read(true)
    .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
    .open(format!("/proc/self/fd/{}", pinned.as_raw_fd()))?;
  let opened = file.metadata()?;
  ensure!(
    opened.is_file() && opened.ino() == before.ino() && opened.dev() == before.dev(),
    "checker input changed while opening"
  );
  Ok(file)
}

#[cfg(not(target_os = "linux"))]
fn open_regular(_: &Path) -> Result<fs::File> {
  anyhow::bail!("package checker files require Linux")
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
  use super::*;
  use std::os::unix::fs::symlink;

  fn declaration(id: &str, section: &str) -> InputDeclaration {
    InputDeclaration {
      id: id.into(),
      section: section.into(),
      field: "calibration".into(),
    }
  }

  #[test]
  fn captures_only_active_files_and_stamps_frozen_contents() {
    let temp = tempfile::tempdir().unwrap();
    let calibration = temp.path().join("camera-calibration");
    fs::write(&calibration, b"first").unwrap();
    let config = toml::from_str(&format!(
      "[host]\ncalibration = {calibration:?}\n[services.camera]\ncalibration = {calibration:?}"
    ))
    .unwrap();
    let declarations = [
      declaration("unused", "services.other"),
      declaration("camera", "services.camera"),
      declaration("shared", "host"),
    ];
    let draft = CheckInputs::capture(&declarations, &config, None).unwrap();
    assert_eq!(
      CheckInputs::fingerprint(&declarations, &config, None).unwrap(),
      draft.stamps()
    );
    assert_eq!(
      draft
        .stamps()
        .iter()
        .map(|stamp| stamp.id.as_str())
        .collect::<Vec<_>>(),
      ["camera", "shared"]
    );
    let selected = CheckInputs::capture(&declarations, &config, Some(&[])).unwrap();
    assert_eq!(selected.stamps()[0].id, "shared");
    assert_eq!(selected.stamps().len(), 1);
    assert!(CheckInputs::capture(&declarations, &config, Some(&["other".into()])).is_err());
    fs::write(&calibration, b"second").unwrap();
    let edited = CheckInputs::capture(&declarations, &config, None).unwrap();
    assert_ne!(draft.stamps(), edited.stamps());
    assert_eq!(draft.0["camera"].bytes, b"first");
  }

  #[test]
  fn snapshots_refuse_links_directories_and_over_limit_files() {
    use std::ffi::CString;

    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("input");
    fs::write(&file, b"data").unwrap();
    let link = temp.path().join("link");
    symlink(&file, &link).unwrap();
    assert!(snapshot(&link, 4, true).is_err());
    assert!(snapshot(temp.path(), 4, true).is_err());
    let fifo = temp.path().join("pipe");
    let name = CString::new(fifo.as_os_str().as_encoded_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
    assert!(snapshot(&fifo, 4, true).is_err());
    assert!(snapshot(Path::new("relative"), 4, true).is_err());
    assert!(snapshot(&file, 3, false).is_err());
    let (size, captured) = snapshot(&file, 4, true).unwrap();
    let (_, fingerprinted) = snapshot(&file, 4, false).unwrap();
    assert_eq!(size, 4);
    assert_eq!(captured.bytes, b"data");
    assert!(fingerprinted.bytes.is_empty());
    assert_eq!(captured.sha256, fingerprinted.sha256);
  }
}
