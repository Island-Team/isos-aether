//! Explicit, offline migration of the default configuration tree.
use super::{Paths, config_directory_exists};
use anyhow::{Context, Result, ensure};
use std::{
  ffi::CString,
  fs,
  io::{self, ErrorKind},
  os::{
    fd::AsRawFd,
    unix::{
      ffi::OsStrExt,
      fs::{MetadataExt, OpenOptionsExt},
      net::UnixStream,
    },
  },
  path::{Path, PathBuf},
};

pub(crate) fn migrate_default_config() -> Result<PathBuf> {
  ensure!(
    std::env::var_os("ISOS_HOME").is_none()
      && std::env::var("ISLAND_MODE").as_deref() != Ok("system")
      && crate::domain::profiles::selected_home()?.is_none(),
    "configuration migration applies only to the default user or workspace home"
  );
  let target = Paths::discover()?;
  if config_directory_exists(&target.config)? {
    return Ok(target.config);
  }
  let source = previous_default_root()?;
  if !config_directory_exists(&source)? {
    return Ok(target.config);
  }
  fs::create_dir_all(&target.runtime)?;
  let lock = fs::OpenOptions::new()
    .create(true)
    .read(true)
    .write(true)
    .truncate(false)
    .mode(0o600)
    .custom_flags(libc::O_NOFOLLOW)
    .open(target.runtime.join("manager.lock"))?;
  ensure!(
    lock.metadata()?.is_file() && lock.metadata()?.nlink() == 1,
    "unsafe IsOS manager lock"
  );
  ensure!(
    unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0,
    "IsOS is busy. Stop the deployment and manager before migrating configuration"
  );
  match UnixStream::connect(target.socket()) {
    Err(error)
      if matches!(
        error.kind(),
        ErrorKind::NotFound | ErrorKind::ConnectionRefused
      ) => {}
    _ => anyhow::bail!("Stop the IsOS deployment and manager before migrating configuration"),
  }
  let legacy_paths = Paths {
    config: source.clone(),
    ..target.clone()
  };
  crate::domain::profiles::ensure_no_cutover(&legacy_paths)?;
  migrate_tree(&source, &target.config)?;
  Ok(target.config)
}

fn previous_default_root() -> Result<PathBuf> {
  if let Some(root) = Paths::workspace_root() {
    return Ok(root.join("config"));
  }
  let root = std::env::var_os("XDG_CONFIG_HOME")
    .map(PathBuf::from)
    .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
    .context("HOME is required")?;
  Ok(root.join("isos"))
}

fn migrate_tree(source: &Path, target: &Path) -> Result<()> {
  let parent = target
    .parent()
    .context("configuration root requires a parent")?;
  fs::create_dir_all(parent)?;
  let stage = tempfile::Builder::new()
    .prefix(".config-migration-")
    .tempdir_in(parent)?;
  copy_directory(source, stage.path())?;
  publish_directory(stage.path(), target)?;
  fs::File::open(parent)?.sync_all()?;
  Ok(())
}

fn copy_directory(source: &Path, target: &Path) -> Result<()> {
  ensure!(
    source.symlink_metadata()?.is_dir(),
    "unsafe configuration directory: {}",
    source.display()
  );
  for entry in fs::read_dir(source)? {
    let entry = entry?;
    let path = entry.path();
    let output = target.join(entry.file_name());
    let metadata = path.symlink_metadata()?;
    if metadata.is_dir() {
      fs::DirBuilder::new().mode(0o700).create(&output)?;
      copy_directory(&path, &output)?;
    } else {
      ensure!(
        metadata.is_file() && metadata.nlink() == 1,
        "unsafe configuration file: {}",
        path.display()
      );
      let mut input = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&path)?;
      let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&output)?;
      io::copy(&mut input, &mut file)?;
      file.sync_all()?;
    }
  }
  fs::File::open(target)?.sync_all()?;
  Ok(())
}

use std::os::unix::fs::DirBuilderExt;

#[cfg(target_os = "linux")]
fn publish_directory(source: &Path, target: &Path) -> Result<()> {
  let source = CString::new(source.as_os_str().as_bytes())?;
  let target = CString::new(target.as_os_str().as_bytes())?;
  if unsafe {
    libc::renameat2(
      libc::AT_FDCWD,
      source.as_ptr(),
      libc::AT_FDCWD,
      target.as_ptr(),
      libc::RENAME_NOREPLACE,
    )
  } != 0
  {
    return Err(io::Error::last_os_error())
      .context("publish migrated configuration without replacement");
  }
  Ok(())
}

#[cfg(not(target_os = "linux"))]
fn publish_directory(_source: &Path, _target: &Path) -> Result<()> {
  anyhow::bail!("atomic configuration migration requires Linux")
}
