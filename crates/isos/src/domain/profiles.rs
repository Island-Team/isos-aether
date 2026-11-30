//! Local launch homes and exact package selections over a shared verified store.
use crate::{
  app::config::{self, Paths},
  domain::packages,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
  collections::BTreeMap,
  fs,
  os::fd::AsRawFd,
  path::{Path, PathBuf},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
  pub name: String,
  pub home: PathBuf,
  pub store: PathBuf,
}
struct HomeReservation {
  path: PathBuf,
  committed: bool,
}
impl Drop for HomeReservation {
  fn drop(&mut self) {
    if !self.committed {
      let _ = fs::remove_dir_all(&self.path);
    }
  }
}
type Selections = BTreeMap<String, String>;

fn data_root() -> Result<PathBuf> {
  let base = match std::env::var_os("XDG_DATA_HOME") {
    Some(path) => PathBuf::from(path),
    None => {
      PathBuf::from(std::env::var_os("HOME").context("HOME is required")?).join(".local/share")
    }
  };
  ensure!(base.is_absolute(), "XDG data directory must be absolute");
  Ok(base.join("island/isos"))
}
fn valid_name(name: &str) -> Result<()> {
  ensure!(
    !name.is_empty()
      && name.len() <= 48
      && name
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'),
    "invalid profile name"
  );
  Ok(())
}
fn registry(name: &str) -> Result<PathBuf> {
  valid_name(name)?;
  Ok(
    data_root()?
      .join("profile-registry")
      .join(format!("{name}.json")),
  )
}
pub fn show(name: &str) -> Result<Profile> {
  let profile: Profile = serde_json::from_slice(
    &fs::read(registry(name)?).with_context(|| format!("read profile {name}"))?,
  )?;
  ensure!(
    profile.name == name && profile.home.is_absolute() && profile.store.is_absolute(),
    "invalid profile metadata"
  );
  Ok(profile)
}
pub fn list() -> Result<Vec<Profile>> {
  let root = data_root()?.join("profile-registry");
  if !root.exists() {
    return Ok(Vec::new());
  }
  let mut profiles = Vec::new();
  for entry in fs::read_dir(root)? {
    let entry = entry?;
    if entry.path().extension().and_then(|v| v.to_str()) == Some("json") {
      let name = entry
        .path()
        .file_stem()
        .unwrap()
        .to_string_lossy()
        .into_owned();
      profiles.push(show(&name)?);
    }
  }
  profiles.sort_by(|a, b| a.name.cmp(&b.name));
  Ok(profiles)
}
pub fn create(
  name: &str,
  path: Option<&Path>,
  store: Option<&Path>,
  graph: Option<&Path>,
) -> Result<Profile> {
  let registry = registry(name)?;
  // One registry lock covers names and homes even when creators select different stores.
  let _registry_lock = StoreLock::take_file(
    &registry
      .parent()
      .context("profile registry parent missing")?
      .join(".registry.lock"),
  )?;
  ensure!(!registry.exists(), "profile already exists: {name}");
  let root = data_root()?;
  let mut profile = Profile {
    name: name.to_owned(),
    home: path
      .map(Path::to_path_buf)
      .unwrap_or_else(|| root.join("profiles").join(name)),
    store: store
      .map(Path::to_path_buf)
      .unwrap_or_else(|| root.join("state/packages")),
  };
  ensure!(
    profile.home.is_absolute() && profile.store.is_absolute(),
    "profile and store paths must be absolute"
  );
  ensure!(!profile.home.exists(), "profile home already exists");
  let graph_bytes = graph.map(fs::read).transpose()?;
  let selections = graph_bytes
    .as_ref()
    .map(|bytes| -> Result<Selections> {
      let value = crate::domain::graph::graph_contract::parse(bytes)?.value;
      crate::domain::graph::requirements::check_isos(&value, env!("CARGO_PKG_VERSION"))?;
      Ok(
        packages::collect_pins(&value)?
          .into_iter()
          .map(|pin| (pin.id, pin.version))
          .collect(),
      )
    })
    .transpose()?
    .unwrap_or_default();
  let home_parent = profile
    .home
    .parent()
    .context("profile home parent missing")?;
  fs::create_dir_all(home_parent)?;
  profile.home = fs::canonicalize(home_parent)?.join(
    profile
      .home
      .file_name()
      .context("profile home must name a directory")?,
  );
  // Fail atomically if another program claimed the home while input was inspected.
  fs::create_dir(&profile.home).context("profile home already exists or cannot be created")?;
  let mut reservation = HomeReservation {
    path: profile.home.clone(),
    committed: false,
  };
  fs::create_dir_all(&profile.store)?;
  profile.store = fs::canonicalize(&profile.store)?;
  let paths = Paths::from_home(&profile.home)?;
  let _lock = StoreLock::take_at(&profile.store)?;
  fs::create_dir_all(&paths.config)?;
  config::atomic_write(
    &paths.config.join("profile.json"),
    &serde_json::to_vec_pretty(&profile)?,
  )?;
  config::atomic_write(
    &selection_path(&paths),
    &serde_json::to_vec_pretty(&selections)?,
  )?;
  if let Some(bytes) = graph_bytes {
    config::atomic_write(&paths.graph_pool_path("profile"), &bytes)?;
    paths.bind_graph("default", "profile")?;
  }
  config::atomic_write(
    &profile.store.join(".profiles").join(format!(
      "{}.json",
      hex::encode(sha2::Sha256::digest(
        profile.home.as_os_str().as_encoded_bytes()
      ))
    )),
    &serde_json::to_vec(&profile)?,
  )?;
  config::atomic_write(&registry, &serde_json::to_vec_pretty(&profile)?)?;
  reservation.committed = true;
  Ok(profile)
}
use sha2::Digest;
/// Called once at process entry, before threads or child processes exist.
pub fn select(name: &str) -> Result<()> {
  ensure!(
    std::env::var_os("ISOS_HOME").is_none(),
    "--profile conflicts with ISOS_HOME"
  );
  let profile = show(name)?;
  unsafe {
    std::env::set_var("ISOS_PROFILE", name);
    std::env::set_var("ISOS_HOME", &profile.home);
  }
  Ok(())
}
pub fn selected_home() -> Result<Option<PathBuf>> {
  std::env::var("ISOS_PROFILE")
    .ok()
    .map(|name| show(&name).map(|p| p.home))
    .transpose()
}
pub fn metadata(paths: &Paths) -> Result<Option<Profile>> {
  let file = paths.config.join("profile.json");
  match fs::read(file) {
    Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
    Err(error) => Err(error.into()),
  }
}
pub fn store(paths: &Paths) -> Result<PathBuf> {
  Ok(
    metadata(paths)?
      .map(|p| p.store)
      .unwrap_or_else(|| paths.data.join("state/packages")),
  )
}
fn selection_path(paths: &Paths) -> PathBuf {
  paths.config.join("package-selections.json")
}
pub fn selections(paths: &Paths) -> Result<Option<Selections>> {
  if metadata(paths)?.is_none() {
    return Ok(None);
  }
  Ok(Some(serde_json::from_slice(&fs::read(selection_path(
    paths,
  ))?)?))
}
pub fn ensure_selected(paths: &Paths, id: &str, version: &str) -> Result<()> {
  if let Some(selected) = selections(paths)? {
    ensure!(
      selected.get(id).is_some_and(|v| v == version),
      "package {id}@{version} is not selected by this profile; install graph requirements first"
    );
  }
  Ok(())
}
/// Check profile and deployment conflicts against an already resolved closure.
pub(crate) fn check_graph_pins(paths: &Paths, pins: &[packages::PackagePin]) -> Result<()> {
  for pin in pins {
    ensure_selected(paths, &pin.id, &pin.version)?;
  }
  if metadata(paths)?.is_none() {
    if !pins.is_empty() {
      for (deployment, id, version) in active_packages(paths)? {
        if let Some(pin) = pins.iter().find(|pin| pin.id == id) {
          ensure!(
            pin.version == version,
            "package {id} version {} conflicts with active deployment {deployment} version {version}; use a separate profile",
            pin.version
          );
        }
      }
    }
    let generated = paths.data.join("state/generated");
    if generated.exists() {
      for entry in fs::read_dir(generated)? {
        let root = entry?.path();
        let selection = root.join("selection.json");
        if !selection.exists() {
          continue;
        }
        let deployment = root
          .file_name()
          .and_then(|v| v.to_str())
          .context("invalid deployment directory")?;
        let bytes = fs::read(paths.node_graph_path(deployment))?;
        let revision = crate::domain::graph::graph_contract::revision(&bytes);
        let selection: serde_json::Value = serde_json::from_slice(&fs::read(selection)?)?;
        if selection["entries"].get(&revision).is_none() {
          continue;
        }
        let applied = crate::domain::graph::graph_contract::parse(&bytes)?.value;
        for existing in packages::required_pins(paths, &applied)? {
          if let Some(pin) = pins.iter().find(|pin| pin.id == existing.id) {
            ensure!(
              pin.version == existing.version,
              "package {} version {} conflicts with applied deployment {deployment} version {}; use a separate profile",
              pin.id,
              pin.version,
              existing.version
            );
          }
        }
      }
    }
  }
  Ok(())
}
pub fn commit(paths: &Paths, graph: &serde_json::Value) -> Result<()> {
  if metadata(paths)?.is_none() {
    return Ok(());
  }
  let desired: Selections = packages::required_pins(paths, graph)?
    .into_iter()
    .map(|p| (p.id, p.version))
    .collect();
  let _manager_lock = crate::runtime::lock::Lock::take(paths)?;
  let _lock = StoreLock::take(paths)?;
  if selections(paths)?.as_ref() == Some(&desired) {
    return Ok(());
  }
  ensure_stopped(paths)?;
  for (id, version) in &desired {
    packages::verify(paths, id, version)?;
  }
  // Retire the selected generation maps, leaving immutable snapshots for evidence.
  let generated = paths.data.join("state/generated");
  if generated.exists() {
    for entry in fs::read_dir(generated)? {
      let selection = entry?.path().join("selection.json");
      match fs::remove_file(selection) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
      }
    }
  }
  config::atomic_write(
    &selection_path(paths),
    &serde_json::to_vec_pretty(&desired)?,
  )
}
pub fn ensure_unreferenced(paths: &Paths, id: &str, version: &str) -> Result<()> {
  ensure_default_home_unreferenced(paths, id, version)?;
  let root = store(paths)?.join(".profiles");
  if !root.exists() {
    return Ok(());
  }
  for entry in fs::read_dir(root)? {
    let profile: Profile = serde_json::from_slice(&fs::read(entry?.path())?)?;
    let other = Paths::from_home(&profile.home)?;
    let actual = metadata(&other)?.context("registered profile metadata is missing")?;
    ensure!(
      actual.name == profile.name
        && actual.home == profile.home
        && actual.store == profile.store
        && fs::canonicalize(&profile.store)? == fs::canonicalize(store(paths)?)?,
      "registered profile metadata changed"
    );
    let selected = selections(&other)?.context("registered profile metadata is missing")?;
    ensure!(
      !selected.get(id).is_some_and(|v| v == version),
      "package {id}@{version} is selected by profile {}; change its requirements before uninstalling",
      profile.name
    );
    packages::ensure_local_unreferenced(&other, id, version)?;
  }
  Ok(())
}
pub fn ensure_source_refresh_safe(paths: &Paths, id: &str, version: &str) -> Result<()> {
  ensure_default_home_unreferenced(paths, id, version)?;
  ensure_stopped(paths)?;
  let current = metadata(paths)?;
  let root = store(paths)?.join(".profiles");
  if !root.exists() {
    return Ok(());
  }
  for entry in fs::read_dir(root)? {
    let other: Profile = serde_json::from_slice(&fs::read(entry?.path())?)?;
    let other_paths = Paths::from_home(&other.home)?;
    let actual = metadata(&other_paths)?.context("profile metadata missing")?;
    ensure!(
      actual.name == other.name
        && actual.home == other.home
        && actual.store == other.store
        && fs::canonicalize(&other.store)? == fs::canonicalize(store(paths)?)?,
      "registered profile metadata changed"
    );
    if current
      .as_ref()
      .is_some_and(|current| other.home == current.home)
    {
      continue;
    }
    let selected = selections(&other_paths)?.context("profile metadata missing")?;
    ensure!(
      !selected.get(id).is_some_and(|v| v == version),
      "source refresh would change package bytes selected by another profile"
    );
    packages::ensure_local_unreferenced(&other_paths, id, version)?;
  }
  Ok(())
}
fn ensure_default_home_unreferenced(paths: &Paths, id: &str, version: &str) -> Result<()> {
  let data = data_root()?;
  let default_store = match fs::canonicalize(data.join("state/packages")) {
    Ok(path) => path,
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
    Err(error) => return Err(error).context("resolve default package store"),
  };
  if fs::canonicalize(store(paths)?).context("resolve selected package store")? != default_store
    || (metadata(paths)?.is_none() && fs::canonicalize(&paths.data)? == fs::canonicalize(&data)?)
  {
    return Ok(());
  }
  let home = PathBuf::from(std::env::var_os("HOME").context("HOME is required")?);
  let config = std::env::var_os("XDG_CONFIG_HOME")
    .map(PathBuf::from)
    .unwrap_or_else(|| home.join(".config"))
    .join("isos");
  let runtime = std::env::var_os("XDG_RUNTIME_DIR")
    .map(PathBuf::from)
    .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() })))
    .join("isos");
  packages::ensure_local_unreferenced(
    &Paths {
      config,
      data,
      runtime,
    },
    id,
    version,
  )
}
/// Read the durable run's original inventory, independent of an edited saved graph.
fn active_packages(paths: &Paths) -> Result<Vec<(String, String, String)>> {
  (|| {
    let mut packages = Vec::new();
    if !paths.runtime.exists() {
      return Ok(packages);
    }
    for entry in fs::read_dir(&paths.runtime)? {
      let entry = entry?;
      let filename = entry.file_name().to_string_lossy().into_owned();
      let Some(deployment) = filename.strip_suffix(".owner-run.json") else {
        continue;
      };
      let state: serde_json::Value = serde_json::from_slice(&fs::read(entry.path())?)?;
      let revision = state["revision"]
        .as_str()
        .context("active run revision missing")?;
      let root = paths.generated(deployment);
      let selection: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("selection.json"))?)?;
      let generation = selection["entries"][revision]["generation"]
        .as_str()
        .context("active run generation missing")?;
      let valid_hash = |s: &str| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit());
      ensure!(
        valid_hash(revision) && valid_hash(generation),
        "invalid active run generation identity"
      );
      let manifest: serde_json::Value = serde_json::from_slice(&fs::read(
        root
          .join("v2")
          .join(revision)
          .join(generation)
          .join("manifest.json"),
      )?)?;
      for package in manifest["packages"]
        .as_array()
        .context("active run package inventory missing")?
      {
        let id = package["id"]
          .as_str()
          .context("active package ID missing")?;
        let version = package["version"]
          .as_str()
          .context("active package version missing")?;
        packages.push((deployment.to_owned(), id.to_owned(), version.to_owned()));
      }
    }
    Ok(packages)
  })()
  .context("active or interrupted owner run inventory unavailable")
}
pub(crate) fn ensure_active_unreferenced(paths: &Paths, id: &str, version: &str) -> Result<()> {
  for (deployment, active_id, active_version) in active_packages(paths)? {
    ensure!(
      active_id != id || active_version != version,
      "package {id}@{version} is referenced by active or interrupted deployment {deployment}; complete Stop before uninstalling"
    );
  }
  Ok(())
}
pub(crate) fn ensure_stopped(paths: &Paths) -> Result<()> {
  if !paths.runtime.exists() {
    return Ok(());
  }
  for entry in fs::read_dir(&paths.runtime)? {
    let entry = entry?;
    ensure!(
      !entry
        .file_name()
        .to_string_lossy()
        .ends_with(".owner-run.json"),
      "profile has an active or interrupted owner run; complete Stop before changing package installations"
    );
  }
  Ok(())
}
pub struct StoreLock(fs::File);
impl StoreLock {
  pub fn take(paths: &Paths) -> Result<Self> {
    Self::take_at(&store(paths)?)
  }
  fn take_at(store: &Path) -> Result<Self> {
    Self::take_file(&store.join(".store.lock"))
  }
  fn take_file(path: &Path) -> Result<Self> {
    fs::create_dir_all(path.parent().context("lock parent missing")?)?;
    let file = fs::OpenOptions::new()
      .create(true)
      .truncate(false)
      .write(true)
      .open(path)?;
    ensure!(
      unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } == 0,
      "cannot lock package store"
    );
    Ok(Self(file))
  }
}
impl Drop for StoreLock {
  fn drop(&mut self) {
    unsafe {
      libc::flock(self.0.as_raw_fd(), libc::LOCK_UN);
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  fn fixture() -> (tempfile::TempDir, Paths) {
    let temp = tempfile::tempdir().unwrap();
    let profile = Profile {
      name: "test".into(),
      home: temp.path().join("home"),
      store: temp.path().join("store"),
    };
    let paths = Paths::from_home(&profile.home).unwrap();
    config::atomic_write(
      &paths.config.join("profile.json"),
      &serde_json::to_vec(&profile).unwrap(),
    )
    .unwrap();
    config::atomic_write(&selection_path(&paths), br#"{"test/node":"1.0.0"}"#).unwrap();
    (temp, paths)
  }
  #[test]
  fn selection_changes_invalidate_apply_and_require_stop() {
    let (_temp, paths) = fixture();
    config::atomic_write(&paths.generated("default").join("selection.json"), b"{}").unwrap();
    config::atomic_write(&paths.runtime.join("default.owner-run.json"), b"{}").unwrap();
    assert!(commit(&paths, &serde_json::json!({"cores":{}})).is_err());
    assert!(paths.generated("default").join("selection.json").exists());
    assert_eq!(selections(&paths).unwrap().unwrap()["test/node"], "1.0.0");
    fs::remove_file(paths.runtime.join("default.owner-run.json")).unwrap();
    commit(&paths, &serde_json::json!({"cores":{}})).unwrap();
    assert!(selections(&paths).unwrap().unwrap().is_empty());
    assert!(!paths.generated("default").join("selection.json").exists());
  }
  #[test]
  fn failed_selection_verification_preserves_previous_selection() {
    let (_temp, paths) = fixture();
    let graph = serde_json::json!({"cores":{"isos":{"layers":{"process":{"groups":{"service":{"nodes":{"one":{"package":{"id":"test/node","version":"2.0.0"}}}}}}}}}});
    assert!(commit(&paths, &graph).is_err());
    assert_eq!(selections(&paths).unwrap().unwrap()["test/node"], "1.0.0");
  }
  #[test]
  fn source_refresh_from_nonprofile_home_respects_shared_profile_pins() {
    let (temp, other) = fixture();
    let profile = metadata(&other).unwrap().unwrap();
    let default = Paths {
      config: temp.path().join("default-config"),
      data: temp.path().join("default-data"),
      runtime: temp.path().join("default-run"),
    };
    // A portable/default home may share an explicitly selected store path.
    let profile = Profile {
      store: default.data.join("state/packages"),
      ..profile
    };
    config::atomic_write(
      &other.config.join("profile.json"),
      &serde_json::to_vec(&profile).unwrap(),
    )
    .unwrap();
    config::atomic_write(
      &profile.store.join(".profiles/test.json"),
      &serde_json::to_vec(&profile).unwrap(),
    )
    .unwrap();
    assert!(ensure_source_refresh_safe(&default, "test/node", "1.0.0").is_err());
    assert!(ensure_source_refresh_safe(&default, "test/node", "2.0.0").is_ok());
    config::atomic_write(&default.runtime.join("default.owner-run.json"), b"{}").unwrap();
    assert!(ensure_source_refresh_safe(&default, "test/node", "2.0.0").is_err());
  }
  #[test]
  fn implicit_home_checks_running_generation_when_saved_graph_was_edited() {
    let (_temp, paths) = fixture();
    fs::remove_file(paths.config.join("profile.json")).unwrap();
    let package = paths.data.join("fixture-package");
    fs::create_dir_all(&package).unwrap();
    let platform = crate::domain::registry::release::Platform::current();
    fs::write(
      package.join("release.json"),
      serde_json::to_vec(&serde_json::json!({
        "contract":"isos.package@v1", "schema_version":"0.2.3",
        "id":"test/node", "kind":"skill", "version":"1.0.0",
        "node_contributions":{},
        "source_commit":"a".repeat(40),
        "assets":[{"os":platform.os,"arch":platform.arch,
          "url":"https://github.com/test/node/releases/download/v1.0.0/bundle.tar.gz",
          "size_bytes":1,"sha256":"b".repeat(64)}]
      }))
      .unwrap(),
    )
    .unwrap();
    packages::link_with_manifest(&paths, "test/node", "1.0.0", &package, None).unwrap();
    let revision = "a".repeat(64);
    let generation = "b".repeat(64);
    config::atomic_write(
      &paths.runtime.join("default.owner-run.json"),
      &serde_json::to_vec(&serde_json::json!({"revision":revision})).unwrap(),
    )
    .unwrap();
    let mut entries = serde_json::Map::new();
    entries.insert(
      revision.clone(),
      serde_json::json!({"kind":"v2","generation":generation}),
    );
    config::atomic_write(
      &paths.generated("default").join("selection.json"),
      &serde_json::to_vec(&serde_json::json!({"entries":entries})).unwrap(),
    )
    .unwrap();
    config::atomic_write(
      &paths
        .generated("default")
        .join("v2")
        .join(&revision)
        .join(&generation)
        .join("manifest.json"),
      br#"{"packages":[{"id":"test/node","version":"1.0.0"}]}"#,
    )
    .unwrap();
    config::atomic_write(&paths.node_graph_path("default"), b"edited draft").unwrap();
    let mut graph = serde_json::json!({"cores":{"isos":{"layers":{"process":{"groups":{"service":{"nodes":{"one":{"package":{"id":"test/node","version":"2.0.0"}}}}}}}}}});
    assert!(packages::verify_graph_packages(&paths, &graph).is_err());
    graph["cores"]["isos"]["layers"]["process"]["groups"]["service"]["nodes"]["one"]["package"]["version"] =
      serde_json::json!("1.0.0");
    packages::verify_graph_packages(&paths, &graph).unwrap();
  }
  #[test]
  fn active_profile_only_blocks_its_exact_package_version() {
    let (_temp, paths) = fixture();
    let profile = metadata(&paths).unwrap().unwrap();
    config::atomic_write(
      &profile.store.join(".profiles/test.json"),
      &serde_json::to_vec(&profile).unwrap(),
    )
    .unwrap();
    let revision = "a".repeat(64);
    let generation = "b".repeat(64);
    config::atomic_write(
      &paths.runtime.join("default.owner-run.json"),
      &serde_json::to_vec(&serde_json::json!({"revision":revision})).unwrap(),
    )
    .unwrap();
    let mut entries = serde_json::Map::new();
    entries.insert(
      revision.clone(),
      serde_json::json!({"kind":"v2","generation":generation}),
    );
    config::atomic_write(
      &paths.generated("default").join("selection.json"),
      &serde_json::to_vec(&serde_json::json!({"entries":entries})).unwrap(),
    )
    .unwrap();
    config::atomic_write(
      &paths
        .generated("default")
        .join("v2")
        .join(&revision)
        .join(&generation)
        .join("manifest.json"),
      br#"{"packages":[{"id":"test/node","version":"1.0.0"}]}"#,
    )
    .unwrap();
    config::atomic_write(&paths.node_graph_path("default"), b"edited draft").unwrap();
    assert!(ensure_unreferenced(&paths, "test/node", "2.0.0").is_ok());
    assert!(packages::ensure_local_unreferenced(&paths, "test/node", "2.0.0").is_ok());
    assert!(ensure_unreferenced(&paths, "test/node", "1.0.0").is_err());
    assert!(packages::ensure_local_unreferenced(&paths, "test/node", "1.0.0").is_err());
    fs::write(paths.generated("default").join("selection.json"), b"broken").unwrap();
    assert!(ensure_unreferenced(&paths, "test/node", "2.0.0").is_err());
  }
  #[test]
  fn profile_selections_enforce_exact_versions_and_removal_references() {
    let temp = tempfile::tempdir().unwrap();
    let profile = Profile {
      name: "test".into(),
      home: temp.path().join("home"),
      store: temp.path().join("store"),
    };
    let paths = Paths::from_home(&profile.home).unwrap();
    config::atomic_write(
      &paths.config.join("profile.json"),
      &serde_json::to_vec(&profile).unwrap(),
    )
    .unwrap();
    config::atomic_write(&selection_path(&paths), br#"{"test/node":"1.0.0"}"#).unwrap();
    assert!(ensure_selected(&paths, "test/node", "1.0.0").is_ok());
    assert!(ensure_selected(&paths, "test/node", "2.0.0").is_err());
    config::atomic_write(
      &profile.store.join(".profiles/test.json"),
      &serde_json::to_vec(&profile).unwrap(),
    )
    .unwrap();
    assert!(ensure_unreferenced(&paths, "test/node", "1.0.0").is_err());
    assert!(ensure_unreferenced(&paths, "test/node", "2.0.0").is_ok());
    fs::remove_file(selection_path(&paths)).unwrap();
    assert!(ensure_unreferenced(&paths, "test/node", "2.0.0").is_err());
  }
}
