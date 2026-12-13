//! One launch directory shared by diagnostic producers; state stays owner-local.
use super::*;
use serde::{Deserialize, Serialize};
use std::os::unix::fs::symlink;

pub(crate) struct LaunchGuard(File);

impl Drop for LaunchGuard {
  fn drop(&mut self) {
    use std::os::fd::AsRawFd;
    unsafe {
      libc::flock(self.0.as_raw_fd(), libc::LOCK_UN);
    }
  }
}

pub(crate) fn launch_guard(paths: &Paths) -> Result<LaunchGuard> {
  use std::os::fd::AsRawFd;
  directory(&paths.runtime)?;
  let file = OpenOptions::new()
    .read(true)
    .write(true)
    .create(true)
    .truncate(false)
    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
    .mode(0o600)
    .open(paths.runtime.join("log-launch.lock"))?;
  let metadata = file.metadata()?;
  ensure!(
    metadata.is_file() && metadata.nlink() == 1 && metadata.uid() == unsafe { libc::geteuid() },
    "unsafe log launch lock"
  );
  ensure!(
    unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0,
    "another manager owns this log launch"
  );
  Ok(LaunchGuard(file))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
  directory: PathBuf,
  launch_id: String,
}

pub(super) fn inspect_directory(path: &Path) -> Result<()> {
  ensure!(
    path.is_absolute()
      && !path.components().any(|part| matches!(
        part,
        std::path::Component::ParentDir | std::path::Component::CurDir
      )),
    "log directory must be absolute without traversal"
  );
  for ancestor in path.ancestors() {
    if let Ok(metadata) = fs::symlink_metadata(ancestor) {
      ensure!(
        !metadata.file_type().is_symlink(),
        "log directory contains a symlink"
      );
    }
  }
  let metadata = match fs::symlink_metadata(path) {
    Ok(metadata) => metadata,
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
    Err(error) => return Err(error.into()),
  };
  ensure!(
    metadata.is_dir() && metadata.uid() == unsafe { libc::geteuid() },
    "log directory must be owned by the current user"
  );
  Ok(())
}

pub(super) fn directory(path: &Path) -> Result<()> {
  inspect_directory(path)?;
  fs::create_dir_all(path)?;
  inspect_directory(path)?;
  fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
  Ok(())
}

fn explicit() -> Result<Option<PathBuf>> {
  std::env::var_os("ISOS_LOG_DIR")
    .map(|value| {
      let path = PathBuf::from(value);
      ensure!(path.is_absolute(), "ISOS_LOG_DIR must be absolute");
      Ok(path)
    })
    .transpose()
}

fn selection_path(paths: &Paths, deployment: &str) -> PathBuf {
  paths.log_state(deployment).join("selection.json")
}

fn archive_name(name: &str) -> bool {
  name.len() >= 21
    && name.len() <= 48
    && name
      .bytes()
      .all(|b| b.is_ascii_digit() || b == b'-' || b == b'_')
    && name.as_bytes().get(4) == Some(&b'-')
    && name.as_bytes().get(7) == Some(&b'-')
    && name.as_bytes().get(10) == Some(&b'_')
}

pub(crate) fn selected(paths: &Paths, deployment: &str) -> Result<PathBuf> {
  let path = selected_path(paths, deployment)?;
  directory(&path)?;
  Ok(path)
}

pub(super) fn selected_path(paths: &Paths, deployment: &str) -> Result<PathBuf> {
  if let Some(path) = explicit()? {
    return Ok(path);
  }
  let path = selection_path(paths, deployment);
  let file = match OpenOptions::new()
    .read(true)
    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
    .open(&path)
  {
    Ok(file) => file,
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
      let base = paths.log_base();
      return Ok(base);
    }
    Err(error) => return Err(error.into()),
  };
  let metadata = file.metadata()?;
  ensure!(
    metadata.is_file()
      && metadata.nlink() == 1
      && metadata.uid() == unsafe { libc::geteuid() }
      && metadata.len() <= 4096,
    "unsafe log selection"
  );
  let selection: Selection = serde_json::from_reader(file.take(4097))?;
  let base = paths.log_base();
  ensure!(
    selection.directory == base
      || selection.directory.parent() == Some(base.as_path())
        && selection
          .directory
          .file_name()
          .and_then(|s| s.to_str())
          .is_some_and(archive_name),
    "log selection escapes its root"
  );
  Ok(selection.directory)
}

fn number(name: &str, default: u64) -> Result<u64> {
  std::env::var(name)
    .ok()
    .map(|raw| raw.parse().with_context(|| format!("invalid {name}")))
    .unwrap_or(Ok(default))
}

fn log_file(name: &str) -> bool {
  let Some((stem, suffix)) = name.split_once('.') else {
    return false;
  };
  !stem.is_empty()
    && stem.len() <= 64
    && stem
      .bytes()
      .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    && (matches!(suffix, "log" | "jsonl")
      || suffix
        .strip_prefix("log.")
        .or_else(|| suffix.strip_prefix("jsonl."))
        .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())))
}

fn clear_logs(root: &Path) -> Result<()> {
  let mut files = Vec::new();
  for entry in fs::read_dir(root)? {
    let entry = entry?;
    if !log_file(&entry.file_name().to_string_lossy()) {
      continue;
    }
    let metadata = fs::symlink_metadata(entry.path())?;
    ensure!(
      metadata.is_file() && metadata.nlink() == 1 && metadata.uid() == unsafe { libc::geteuid() },
      "unsafe log replacement target"
    );
    files.push(entry.path());
  }
  for path in files {
    fs::remove_file(path)?;
  }
  Ok(())
}

pub(super) fn clear_legacy_pool(state: &Path) -> Result<()> {
  let pool = state.join("owner-pool");
  if !pool.try_exists()? {
    return Ok(());
  }
  inspect_directory(&pool)?;
  clear_logs(&pool)?;
  for entry in fs::read_dir(&pool)? {
    let entry = entry?;
    let name = entry.file_name();
    if !name.to_str().is_some_and(|name| {
      name.strip_suffix(".cursor").is_some_and(valid_source)
        || name.strip_suffix(".lock").is_some_and(log_file)
    }) {
      continue;
    }
    let meta = fs::symlink_metadata(entry.path())?;
    ensure!(
      meta.is_file() && meta.nlink() == 1 && meta.uid() == unsafe { libc::geteuid() },
      "unsafe legacy log state"
    );
    fs::remove_file(entry.path())?;
  }
  if fs::read_dir(&pool)?.next().is_none() {
    fs::remove_dir(pool)?;
  }
  Ok(())
}

/// Stop fences retired workers before maintenance. Preserve setup records in
/// each producer pair and use the producer's locks to exclude idle-owner writes.
pub(super) fn replace_runtime(
  root: &Path,
  policy: &island_foundation::logging::LogPolicy,
) -> Result<()> {
  use island_foundation::logging::{render_readable, should_write_readable, with_log_lock};
  use std::collections::BTreeMap;
  let mut groups = BTreeMap::<String, std::collections::BTreeSet<String>>::new();
  for entry in fs::read_dir(root)? {
    let entry = entry?;
    let name = entry.file_name();
    let Some((stem, suffix)) = name.to_str().and_then(|name| name.split_once('.')) else {
      continue;
    };
    if !log_file(&name.to_string_lossy())
      || !(matches!(stem, "isos" | "ei" | "eos") || stem.starts_with("eos-"))
    {
      continue;
    }
    if let Some(backup) = suffix
      .strip_prefix("jsonl")
      .or_else(|| suffix.strip_prefix("log"))
    {
      groups.entry(stem.into()).or_default().insert(backup.into());
    }
  }
  for (stem, files) in groups {
    with_log_lock(&root.join(format!("{stem}.jsonl")), || {
      with_log_lock(&root.join(format!("{stem}.log")), || {
        for backup in &files {
          let path = root.join(format!("{stem}.jsonl{backup}"));
          let text = root.join(format!("{stem}.log{backup}"));
          let input = match OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&path)
          {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
              write_replaced_log(&text, &[])?;
              continue;
            }
            Err(error) => return Err(error),
          };
          let meta = input.metadata()?;
          if !meta.is_file()
            || meta.nlink() != 1
            || meta.uid() != unsafe { libc::geteuid() }
            || meta.len() > 100_000_000
          {
            return Err(std::io::Error::other("unsafe diagnostic replacement input"));
          }
          let mut jsonl = Vec::new();
          let mut readable = String::new();
          for line in BufReader::new(input).split(b'\n') {
            let line = line?;
            let Ok(event) = serde_json::from_slice::<Value>(&line) else {
              continue;
            };
            if event["run_id"]
              .as_str()
              .is_some_and(|id| id.starts_with('r'))
            {
              continue;
            }
            jsonl.extend_from_slice(&line);
            jsonl.push(b'\n');
            if should_write_readable(&event, policy)
              && let Ok(line) = render_readable(&event)
            {
              readable.push_str(&line);
              readable.push('\n');
            }
          }
          if jsonl.len() as u64 != meta.len() {
            write_replaced_log(&path, &jsonl)?;
          }
          write_replaced_log(&text, readable.as_bytes())?;
        }
        Ok(())
      })
    })?;
  }
  Ok(())
}

fn write_replaced_log(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
  match fs::symlink_metadata(path) {
    Ok(meta)
      if !meta.is_file() || meta.nlink() != 1 || meta.uid() != unsafe { libc::geteuid() } =>
    {
      return Err(std::io::Error::other(
        "unsafe diagnostic replacement target",
      ));
    }
    Ok(_) => {}
    Err(error) if error.kind() == std::io::ErrorKind::NotFound && bytes.is_empty() => return Ok(()),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
    Err(error) => return Err(error),
  }
  crate::app::config::atomic_write(path, bytes).map_err(std::io::Error::other)
}

fn latest(base: &Path, name: Option<&str>) -> Result<()> {
  let link = base.join("latest");
  if let Ok(metadata) = fs::symlink_metadata(&link) {
    ensure!(
      metadata.file_type().is_symlink(),
      "log/latest must be a managed symlink"
    );
    let target = fs::read_link(&link)?;
    ensure!(
      target.components().count() == 1 && target.to_str().is_some_and(archive_name),
      "unsafe latest log target"
    );
    if name.is_none() {
      fs::remove_file(link)?;
      return Ok(());
    }
  }
  if let Some(name) = name {
    let temporary = base.join(format!(".latest-{}", std::process::id()));
    symlink(name, &temporary)?;
    if let Err(error) = fs::rename(&temporary, &link) {
      let _ = fs::remove_file(temporary);
      return Err(error.into());
    }
  }
  Ok(())
}

fn prune(base: &Path, current: &Path, keep: usize, budget: u64) -> Result<()> {
  let mut archives = Vec::new();
  for entry in fs::read_dir(base)? {
    let entry = entry?;
    if !entry.file_name().to_str().is_some_and(archive_name) {
      continue;
    }
    let metadata = fs::symlink_metadata(entry.path())?;
    ensure!(
      metadata.is_dir()
        && !metadata.file_type().is_symlink()
        && metadata.uid() == unsafe { libc::geteuid() },
      "unsafe archived log directory"
    );
    let mut bytes = 0_u64;
    let mut diagnostic_only = true;
    for file in fs::read_dir(entry.path())? {
      let file = file?;
      let name = file.file_name().to_string_lossy().into_owned();
      if !log_file(&name) && !name.strip_suffix(".lock").is_some_and(log_file) {
        diagnostic_only = false;
      }
      let metadata = fs::symlink_metadata(file.path())?;
      ensure!(
        metadata.is_file() && metadata.nlink() == 1 && metadata.uid() == unsafe { libc::geteuid() },
        "unsafe archived log file"
      );
      bytes = bytes.saturating_add(metadata.len());
    }
    if diagnostic_only {
      archives.push((entry.path(), bytes));
    }
  }
  archives.sort_by(|a, b| a.0.cmp(&b.0));
  let mut count = archives.len();
  let mut total = archives
    .iter()
    .map(|(_, n)| *n)
    .fold(0_u64, u64::saturating_add);
  for (path, bytes) in archives {
    if count <= keep && total <= budget {
      break;
    }
    if path == current {
      continue;
    }
    fs::remove_dir_all(&path)?;
    count -= 1;
    total = total.saturating_sub(bytes);
  }
  Ok(())
}

fn bootstrap_records(base: &Path, launch_id: Option<&str>) -> Result<Vec<Value>> {
  let Some(launch_id) = launch_id.filter(|id| token_valid(id, 64)) else {
    return Ok(Vec::new());
  };
  let path = base.join("launcher.jsonl");
  let mut file = match OpenOptions::new()
    .read(true)
    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
    .open(path)
  {
    Ok(file) => file,
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
    Err(error) => return Err(error.into()),
  };
  let metadata = file.metadata()?;
  ensure!(
    metadata.is_file() && metadata.nlink() == 1 && metadata.uid() == unsafe { libc::geteuid() },
    "unsafe pending launcher records"
  );
  let start = metadata.len().saturating_sub(65_536);
  file.seek(SeekFrom::Start(start))?;
  let mut bytes = Vec::new();
  file.take(65_536).read_to_end(&mut bytes)?;
  Ok(
    bytes
      .split(|b| *b == b'\n')
      .filter_map(|line| serde_json::from_slice::<Value>(line).ok())
      .filter(|record| {
        record["source"] == "isos.launcher@aether-v0.2.2"
          && record["fields"]["launch_id"] == launch_id
      })
      .collect(),
  )
}

fn write_bootstrap(
  root: &Path,
  records: &[Value],
  rotation: island_foundation::logging::WriteConfig,
  policy: &island_foundation::logging::LogPolicy,
) -> Result<()> {
  for record in records {
    island_foundation::logging::append_record(root, "launcher", record, rotation, policy)?;
  }
  Ok(())
}

pub(super) fn adopt_bootstrap(paths: &Paths, store: &LogStore) -> Result<()> {
  let root = store.root();
  let base = paths.log_base();
  if base != root {
    let launch_id = std::env::var("ISOS_LAUNCH_ID").ok();
    write_bootstrap(
      root,
      &bootstrap_records(&base, launch_id.as_deref())?,
      island_foundation::logging::WriteConfig {
        max_bytes: store.max_bytes,
        backups: store.backups,
      },
      &store.policy,
    )?;
  }
  Ok(())
}

pub(super) struct LaunchSettings {
  explicit: Option<PathBuf>,
  replace: bool,
  keep: usize,
  budget: u64,
}

impl LaunchSettings {
  pub(super) fn replaces(&self) -> bool {
    self.explicit.is_none() && self.replace
  }
}

pub(super) fn settings() -> Result<LaunchSettings> {
  let keep = number("ISOS_LOG_KEEP_LAUNCHES", 20)?;
  let budget = number("ISOS_LOG_MAX_TOTAL_BYTES", 1_073_741_824)?;
  ensure!(
    (1..=1000).contains(&keep) && (65_536..=1_099_511_627_776).contains(&budget),
    "invalid log archive retention bounds"
  );
  let replace = std::env::var("ISOS_LOG_REPLACE")
    .unwrap_or_else(|_| "true".into())
    .parse::<bool>()
    .context("ISOS_LOG_REPLACE must be true or false")?;
  Ok(LaunchSettings {
    explicit: explicit()?,
    replace,
    keep: keep as usize,
    budget,
  })
}

/// Called only after the manager has established a new, non-reattached launch.
pub(super) fn begin(
  paths: &Paths,
  deployment: &str,
  settings: LaunchSettings,
  rotation: island_foundation::logging::WriteConfig,
  policy: &island_foundation::logging::LogPolicy,
) -> Result<PathBuf> {
  if let Some(root) = settings.explicit {
    directory(&root)?;
    return Ok(root);
  }
  let bootstrap = bootstrap_records(
    &paths.log_base(),
    std::env::var("ISOS_LAUNCH_ID").ok().as_deref(),
  )?;
  let root = begin_with(
    paths,
    deployment,
    &paths.log_base(),
    settings.replace,
    settings.keep,
    settings.budget,
  )?;
  write_bootstrap(&root, &bootstrap, rotation, policy)?;
  Ok(root)
}

fn begin_with(
  paths: &Paths,
  deployment: &str,
  base: &Path,
  replace: bool,
  keep: usize,
  budget: u64,
) -> Result<PathBuf> {
  ensure!(
    (1..=1000).contains(&keep) && (65_536..=1_099_511_627_776).contains(&budget),
    "invalid log archive retention bounds"
  );
  directory(base)?;
  directory(&paths.log_state(deployment))?;
  let mut launch_id = chrono::Utc::now().format("%Y-%m-%d_%H%M%S-%3f").to_string();
  let root = if replace {
    latest(base, None)?;
    clear_logs(base)?;
    base.to_path_buf()
  } else {
    let first = launch_id.clone();
    let mut suffix = 0_u32;
    let root = loop {
      let root = base.join(&launch_id);
      match fs::create_dir(&root) {
        Ok(()) => break root,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
          suffix += 1;
          launch_id = format!("{first}-{suffix}");
        }
        Err(error) => return Err(error.into()),
      }
    };
    directory(&root)?;
    latest(base, Some(&launch_id))?;
    root
  };
  crate::app::config::atomic_write(
    &selection_path(paths, deployment),
    &serde_json::to_vec(&Selection {
      directory: root.clone(),
      launch_id,
    })?,
  )?;
  prune(base, &root, keep, budget)?;
  Ok(root)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn paths(root: &Path) -> Paths {
    Paths {
      config: root.join("config"),
      data: root.join("data/isos"),
      runtime: root.join("run"),
      qualification_projection: None,
    }
  }

  #[test]
  fn default_replaces_only_diagnostic_files_at_flat_depth() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths(temp.path());
    let base = paths.log_base();
    directory(&base).unwrap();
    fs::write(base.join("isos.log"), "old").unwrap();
    fs::write(base.join("ei.jsonl.1"), "old").unwrap();
    fs::write(base.join("notes.txt"), "keep").unwrap();
    fs::write(base.join("isos.log.lock"), "").unwrap();
    let root = begin_with(&paths, "default", &base, true, 20, 1_073_741_824).unwrap();
    assert_eq!(root, base);
    assert!(!base.join("isos.log").exists());
    assert!(!base.join("ei.jsonl.1").exists());
    assert_eq!(fs::read_to_string(base.join("notes.txt")).unwrap(), "keep");
    assert!(base.join("isos.log.lock").exists());
    assert!(!base.join("latest").exists());
    assert_eq!(selected(&paths, "default").unwrap(), base);
    assert!(paths.log_state("default").join("selection.json").is_file());
    assert!(!base.join("selection.json").exists());
  }

  #[test]
  fn archives_have_one_timestamp_level_and_a_relative_latest_link() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths(temp.path());
    let base = paths.log_base();
    let first = begin_with(&paths, "default", &base, false, 2, 1_073_741_824).unwrap();
    fs::write(first.join("isos.log"), "first").unwrap();
    let second = begin_with(&paths, "default", &base, false, 2, 1_073_741_824).unwrap();
    fs::write(second.join("isos.log"), "second").unwrap();
    let third = begin_with(&paths, "default", &base, false, 2, 1_073_741_824).unwrap();
    assert_ne!(first, second);
    assert_ne!(second, third);
    assert_eq!(third.parent(), Some(base.as_path()));
    assert!(!first.exists());
    assert!(second.exists());
    assert!(third.exists());
    assert_eq!(
      fs::read_link(base.join("latest")).unwrap(),
      PathBuf::from(third.file_name().unwrap())
    );
    assert_eq!(selected(&paths, "default").unwrap(), third);
    let flat = begin_with(&paths, "default", &base, true, 20, 1_073_741_824).unwrap();
    assert_eq!(flat, base);
    assert!(third.exists());
    assert!(fs::symlink_metadata(base.join("latest")).is_err());
  }

  #[test]
  fn archive_size_budget_prunes_closed_launches_and_preserves_active_directory() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths(temp.path());
    let base = paths.log_base();
    let first = begin_with(&paths, "default", &base, false, 20, 65_536).unwrap();
    fs::write(first.join("isos.jsonl"), vec![b'x'; 70_000]).unwrap();
    let active = begin_with(&paths, "default", &base, false, 20, 65_536).unwrap();
    assert!(!first.exists());
    assert!(active.is_dir());
  }

  #[test]
  fn invalid_retention_or_symlink_targets_do_not_replace_logs() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths(temp.path());
    let base = paths.log_base();
    directory(&base).unwrap();
    fs::write(base.join("isos.log"), "keep").unwrap();
    assert!(begin_with(&paths, "default", &base, true, 0, 65_536).is_err());
    let outside = temp.path().join("outside");
    fs::write(&outside, "outside").unwrap();
    symlink(&outside, base.join("ei.log")).unwrap();
    assert!(begin_with(&paths, "default", &base, true, 20, 65_536).is_err());
    assert_eq!(fs::read_to_string(base.join("isos.log")).unwrap(), "keep");
    assert_eq!(fs::read_to_string(outside).unwrap(), "outside");
  }
}

#[cfg(test)]
mod lifecycle_tests {
  use super::*;

  #[test]
  fn readers_and_owner_reattachment_never_replace_current_logs() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data/isos"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let store = LogStore::new(&paths, "default").unwrap();
    store
      .append_event("isos", "info", "started", "Process started")
      .unwrap();
    let original = fs::read(store.root().join("isos.jsonl")).unwrap();
    let reopened = LogStore::new(&paths, "default").unwrap();
    assert_eq!(
      fs::read(reopened.root().join("isos.jsonl")).unwrap(),
      original
    );
    let listener = std::os::unix::net::UnixListener::bind(
      crate::runtime::owners::owner_services::socket(&paths, "ei"),
    )
    .unwrap();
    let attached = LogStore::begin_launch(&paths, "default").unwrap();
    assert_eq!(attached.root(), store.root());
    assert_eq!(
      fs::read(attached.root().join("isos.jsonl")).unwrap(),
      original
    );
    assert!(store.state_root().join("cursor-state.json").exists());
    assert!(!store.root().join("cursor-state.json").exists());
    drop(listener);
  }

  #[test]
  fn replaces_runtime_records_and_backups_but_retains_manager_initialization() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    directory(root).unwrap();
    let policy = island_foundation::logging::LogPolicy::default();
    for stem in ["isos", "ei", "eos-primary"] {
      let core = stem.split('-').next().unwrap();
      let init = json!({"timestamp":"2026-11-09T09:00:00Z","level":"info",
        "source":format!("{core}.setup@aether-v0.2.2"),"message":"server initialization",
        "event_code":"setup_started","run_id":"mcurrent"});
      let runtime = json!({"run_id":"rprevious","message":"old runtime"});
      fs::write(
        root.join(format!("{stem}.jsonl")),
        format!("{init}\n{runtime}\n"),
      )
      .unwrap();
      fs::write(root.join(format!("{stem}.jsonl.1")), format!("{runtime}\n")).unwrap();
      fs::write(root.join(format!("{stem}.log.2")), "old runtime").unwrap();
      fs::write(root.join(format!("{stem}.log")), "old runtime").unwrap();
    }
    replace_runtime(root, &policy).unwrap();
    for stem in ["isos", "ei", "eos-primary"] {
      for ext in ["jsonl", "log"] {
        let text = fs::read_to_string(root.join(format!("{stem}.{ext}"))).unwrap();
        assert!(text.contains("server initialization"));
        assert!(!text.contains("old runtime"));
      }
      assert_eq!(
        fs::metadata(root.join(format!("{stem}.jsonl.1")))
          .unwrap()
          .len(),
        0
      );
      assert_eq!(
        fs::metadata(root.join(format!("{stem}.log.2")))
          .unwrap()
          .len(),
        0
      );
    }
  }

  #[test]
  fn one_manager_owns_the_log_launch_until_its_guard_is_released() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data/isos"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let first = launch_guard(&paths).unwrap();
    assert!(launch_guard(&paths).is_err());
    drop(first);
    assert!(launch_guard(&paths).is_ok());
  }

  #[test]
  fn default_policy_discards_routine_debug_and_keeps_detail_errors_out_of_readable_logs() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data/isos"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let store = LogStore::new(&paths, "default").unwrap();
    store
      .append_event("isos", "debug", "http_request", "Routine HTTP request")
      .unwrap();
    store
      .append_diagnostic("error", "failure_details", "Detailed cause token=private")
      .unwrap();
    store
      .append_event("isos", "error", "failed", "Process failed")
      .unwrap();
    let jsonl = fs::read_to_string(store.root().join("isos.jsonl")).unwrap();
    let text = fs::read_to_string(store.root().join("isos.log")).unwrap();
    assert!(!jsonl.contains("http_request"));
    assert!(jsonl.contains("failure_details"));
    assert!(!jsonl.contains("token=private"));
    assert!(!text.contains("Detailed cause"));
    assert_eq!(text.lines().count(), 1);
    assert!(text.starts_with("isos.runtime.isos.event@IsOS-aether-v0.2.2[ERROR]["));
    assert!(!text.contains('\u{1b}'));
  }
}

#[cfg(test)]
mod bootstrap_tests {
  use super::*;

  #[test]
  fn replacement_preserves_only_the_current_launch_bootstrap_records() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data/isos"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let base = paths.log_base();
    directory(&base).unwrap();
    for id in ["lold", "lcurrent"] {
      let event = json!({"timestamp":"2026-11-29T10:00:00Z","level":"info","source":"isos.launcher@aether-v0.2.2","event_code":"diagnostic_message","message":format!("{id} starting"),"fields":{"launch_id":id}});
      island_foundation::logging::append_record(
        &base,
        "launcher",
        &event,
        Default::default(),
        &Default::default(),
      )
      .unwrap();
    }
    let records = bootstrap_records(&base, Some("lcurrent")).unwrap();
    assert_eq!(records.len(), 1);
    let root = begin_with(&paths, "default", &base, true, 20, 1_073_741_824).unwrap();
    write_bootstrap(&root, &records, Default::default(), &Default::default()).unwrap();
    let jsonl = fs::read_to_string(root.join("launcher.jsonl")).unwrap();
    let text = fs::read_to_string(root.join("launcher.log")).unwrap();
    assert!(jsonl.contains("lcurrent starting"));
    assert!(!jsonl.contains("lold starting"));
    assert_eq!(text.lines().count(), 1);
    assert!(text.contains("@IsOS-aether-v0.2.2[INFO]["));
  }

  #[test]
  fn retention_preserves_timestamp_directories_containing_unrelated_files() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data/isos"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let base = paths.log_base();
    directory(&base).unwrap();
    let unrelated = base.join("2026-01-01_000000-000");
    directory(&unrelated).unwrap();
    fs::write(unrelated.join("calibration.json"), "keep").unwrap();
    begin_with(&paths, "default", &base, false, 1, 65_536).unwrap();
    begin_with(&paths, "default", &base, false, 1, 65_536).unwrap();
    assert_eq!(
      fs::read_to_string(unrelated.join("calibration.json")).unwrap(),
      "keep"
    );
  }
}
