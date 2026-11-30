//! Resolve the complete dependency closure before any payload download or source execution.
use super::*;

#[derive(Debug, Clone, Serialize)]
pub struct PlannedPackage {
  pub id: String,
  pub version: String,
  pub installed: bool,
  pub release: Option<Release>,
  pub source: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstallPlan {
  pub packages: Vec<PlannedPackage>,
  pub download_bytes: u64,
  pub installed_bytes: Option<u64>,
  pub peak_bytes: Option<u64>,
  pub approval: String,
}

impl InstallPlan {
  fn seal(&mut self) -> Result<()> {
    self.approval.clear();
    self.approval = digest(&canonical_json(&serde_json::to_value(&*self)?)?);
    Ok(())
  }
}

pub fn plan_graph(
  paths: &Paths,
  graph: &serde_json::Value,
  resolve: impl FnMut(&str, &str) -> Result<Release>,
) -> Result<InstallPlan> {
  plan_pins(paths, &collect_pins(graph)?, resolve)
}

pub fn plan_release(
  paths: &Paths,
  release: &Release,
  mut resolve: impl FnMut(&str, &str) -> Result<Release>,
) -> Result<InstallPlan> {
  let root = pin::PackagePin {
    id: release.id.clone(),
    version: release.version.clone(),
    path: String::new(),
  };
  plan_pins(paths, &[root], |id, version| {
    if id == release.id && version == release.version {
      Ok(release.clone())
    } else {
      resolve(id, version)
    }
  })
}

/// Explicit repair plans resolve supplied root metadata rather than trusting corrupted receipts.
pub fn plan_reinstall(
  paths: &Paths,
  release: &Release,
  mut resolve: impl FnMut(&str, &str) -> Result<Release>,
) -> Result<InstallPlan> {
  let home = tempfile::tempdir()?;
  let empty = Paths {
    config: home.path().join("config"),
    data: home.path().join("data"),
    runtime: paths.runtime.clone(),
  };
  plan_release(&empty, release, |id, version| {
    if package_path(paths, id, version)?.exists() {
      return Ok(verify(paths, id, version)?.release);
    }
    resolve(id, version)
  })
}

/// Plan a local archive while counting only dependency archives as network downloads.
pub fn plan_local(
  paths: &Paths,
  release: &Release,
  resolve: impl FnMut(&str, &str) -> Result<Release>,
) -> Result<InstallPlan> {
  let mut plan = plan_release(paths, release, resolve)?;
  if let Some(package) = plan
    .packages
    .iter()
    .find(|p| p.id == release.id && !p.installed)
  {
    let size = package
      .release
      .as_ref()
      .context("local release missing")?
      .select_asset(&release::Platform::current())?
      .size_bytes;
    plan.download_bytes = plan
      .download_bytes
      .checked_sub(size)
      .context("local plan size mismatch")?;
    // Staging still copies the local archive; peak storage retains that archive size.
    plan.seal()?;
  }
  Ok(plan)
}

pub fn plan_pins(
  paths: &Paths,
  roots: &[pin::PackagePin],
  mut resolve: impl FnMut(&str, &str) -> Result<Release>,
) -> Result<InstallPlan> {
  struct Resolver<'a, F> {
    paths: &'a Paths,
    resolve: F,
    selected: BTreeMap<String, String>,
    visiting: BTreeSet<String>,
    complete: BTreeSet<String>,
    packages: Vec<PlannedPackage>,
  }
  impl<F: FnMut(&str, &str) -> Result<Release>> Resolver<'_, F> {
    fn visit(&mut self, id: &str, version: &str) -> Result<()> {
      validate_identity(id, version)?;
      ensure!(
        self.selected.len() < 256 || self.selected.contains_key(id),
        "dependency closure exceeds 256 packages"
      );
      if let Some(previous) = self.selected.get(id) {
        ensure!(
          previous == version,
          "conflicting package versions for {id}: {previous} and {version}"
        );
      }
      self.selected.insert(id.to_owned(), version.to_owned());
      ensure!(
        !self.visiting.contains(id),
        "package dependency cycle at {id}"
      );
      if self.complete.contains(id) {
        return Ok(());
      }
      self.visiting.insert(id.to_owned());
      let installed = package_path(self.paths, id, version)?.exists();
      let verified = if installed {
        Some(verify(self.paths, id, version)?)
      } else {
        None
      };
      let installed_source = verified
        .as_ref()
        .filter(|package| package.receipt.source_kind.as_deref() == Some("local_source"));
      let source = installed_source
        .and_then(|package| package.receipt.source_checkout.clone())
        .or(sync::source_path(self.paths, id)?);
      if !installed && (version == "source" || source.is_some()) {
        let source = source
          .with_context(|| format!("register a local source for {id} before selecting source"))?;
        let built = verified.map(|package| package.release);
        if let Some(release) = &built {
          for dependency in &release.dependencies {
            self.visit(&dependency.id, &dependency.version)?;
          }
        }
        self.packages.push(PlannedPackage {
          id: id.into(),
          version: version.into(),
          installed: false,
          release: built,
          source: Some(source),
        });
      } else {
        let release = match verified {
          Some(package) => package.release,
          None => (self.resolve)(id, version)?,
        };
        if !installed {
          release.validate()?;
        }
        ensure!(
          release.id == id && release.version == version,
          "resolved package identity mismatch"
        );
        for dependency in &release.dependencies {
          self.visit(&dependency.id, &dependency.version)?;
        }
        self.packages.push(PlannedPackage {
          id: id.into(),
          version: version.into(),
          installed,
          release: Some(release),
          source: None,
        });
      }
      self.visiting.remove(id);
      self.complete.insert(id.into());
      Ok(())
    }
  }
  let mut resolver = Resolver {
    paths,
    resolve: &mut resolve,
    selected: BTreeMap::new(),
    visiting: BTreeSet::new(),
    complete: BTreeSet::new(),
    packages: Vec::new(),
  };
  for root in roots {
    resolver.visit(&root.id, &root.version)?;
  }
  let mut plan = InstallPlan {
    packages: resolver.packages,
    download_bytes: 0,
    installed_bytes: Some(0),
    peak_bytes: Some(0),
    approval: String::new(),
  };
  for package in &plan.packages {
    if package.installed {
      continue;
    }
    if package.source.is_some() {
      plan.installed_bytes = None;
      continue;
    }
    if let Some(release) = &package.release {
      let asset = release.select_asset(&release::Platform::current())?;
      plan.download_bytes = plan
        .download_bytes
        .checked_add(asset.size_bytes)
        .context("download size overflow")?;
      plan.installed_bytes = match (plan.installed_bytes, asset.unpacked_size_bytes) {
        (Some(a), Some(b)) => Some(a.checked_add(b).context("installed size overflow")?),
        _ => None,
      };
    } else {
      plan.installed_bytes = None;
    }
  }
  // Keep every compressed archive plus an additional staging copy of unpacked bytes.
  plan.peak_bytes = plan
    .installed_bytes
    .and_then(|size| size.checked_mul(2)?.checked_add(plan.download_bytes));
  plan.seal()?;
  Ok(plan)
}

/// Available bytes on the filesystem containing the package store, without creating it.
pub fn available_bytes(paths: &Paths) -> Result<u64> {
  use std::os::unix::ffi::OsStrExt;
  let store = crate::domain::profiles::store(paths)?;
  let mut target = store.as_path();
  while !target.exists() {
    target = target
      .parent()
      .context("package store has no existing parent")?;
  }
  let path = std::ffi::CString::new(target.as_os_str().as_bytes())?;
  let mut stats = std::mem::MaybeUninit::<libc::statvfs>::uninit();
  // statvfs initializes the structure on success; the CString remains alive for the call.
  ensure!(
    unsafe { libc::statvfs(path.as_ptr(), stats.as_mut_ptr()) } == 0,
    "cannot inspect package store disk space: {}",
    std::io::Error::last_os_error()
  );
  let stats = unsafe { stats.assume_init() };
  stats
    .f_bavail
    .checked_mul(stats.f_frsize)
    .context("available disk size overflow")
}

fn preflight_space(paths: &Paths, plan: &InstallPlan) -> Result<()> {
  if let Some(required) = plan.peak_bytes {
    let available = available_bytes(paths)?;
    ensure!(
      required <= available,
      "insufficient package disk space: need {required} bytes, available {available} bytes"
    );
  }
  Ok(())
}

/// Approval covers the full plan. Source manifests may reveal dependencies only after a build;
/// in that case stop and require a new plan rather than silently acquiring those dependencies.
pub fn execute(paths: &Paths, plan: &InstallPlan, approval: &str) -> Result<()> {
  execute_inner(paths, plan, approval, None)
}

pub fn execute_reinstall(
  paths: &Paths,
  plan: &InstallPlan,
  approval: &str,
  id: &str,
  version: &str,
) -> Result<()> {
  let mut checked = plan.clone();
  checked.seal()?;
  ensure!(
    checked.approval == plan.approval && approval == plan.approval,
    "package install plan approval required or stale"
  );
  preflight_space(paths, plan)?;
  for package in &plan.packages {
    let release = package
      .release
      .as_ref()
      .context("repair requires release package")?;
    install_approved_with_reinstall(
      paths,
      release,
      &download_preview(release)?.approval,
      package.id == id && package.version == version,
    )?;
  }
  Ok(())
}

pub fn execute_with_local(
  paths: &Paths,
  plan: &InstallPlan,
  approval: &str,
  id: &str,
  version: &str,
  asset: &Path,
  reinstall: bool,
) -> Result<()> {
  execute_inner(paths, plan, approval, Some((id, version, asset, reinstall)))
}

fn execute_inner(
  paths: &Paths,
  plan: &InstallPlan,
  approval: &str,
  local: Option<(&str, &str, &Path, bool)>,
) -> Result<()> {
  let mut checked = plan.clone();
  checked.seal()?;
  ensure!(
    checked.approval == plan.approval && approval == plan.approval,
    "package install plan approval required or stale"
  );
  preflight_space(paths, plan)?;
  for package in &plan.packages {
    if let Some((id, version, asset, reinstall)) = local
      && package.id == id
      && package.version == version
    {
      install_local_with_reinstall(
        paths,
        package.release.as_ref().context("local release missing")?,
        asset,
        reinstall,
      )?;
      continue;
    }
    if package.installed {
      verify(paths, &package.id, &package.version)?;
      continue;
    }
    if let Some(source) = &package.source {
      install_source(paths, source, Some(&package.id), Some(&package.version))?;
      let built = verify(paths, &package.id, &package.version)?;
      for dependency in &built.release.dependencies {
        ensure!(
          plan
            .packages
            .iter()
            .any(|p| p.id == dependency.id && p.version == dependency.version),
          "source build declares new dependency {}@{}; review a new install plan before fetching dependencies",
          dependency.id,
          dependency.version
        );
      }
    } else {
      let release = package
        .release
        .as_ref()
        .context("planned release missing")?;
      install_approved(paths, release, &download_preview(release)?.approval)?;
    }
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  fn release(id: &str, dependencies: serde_json::Value) -> Release {
    serde_json::from_value(serde_json::json!({"contract":"isos.package@v1","schema_version":"0.2.3","id":id,"kind":"component","version":"1.0.0","source_commit":"a".repeat(40),"node_contributions":{},"dependencies":dependencies,"assets":[{"os":release::Platform::current().os,"arch":release::Platform::current().arch,"url":"https://github.com/vendor/pkg/releases/download/v1.0.0/pkg.tar.gz","size_bytes":10,"unpacked_size_bytes":100,"sha256":"b".repeat(64)}]})).unwrap()
  }
  fn paths(root: &Path) -> Paths {
    Paths {
      config: root.join("config"),
      data: root.join("data"),
      runtime: root.join("runtime"),
    }
  }
  #[test]
  fn resolves_diamond_once_in_dependency_order_and_binds_full_metadata() {
    let home = tempfile::tempdir().unwrap();
    let root = release(
      "vendor/root",
      serde_json::json!([{"id":"vendor/left","version":"1.0.0"},{"id":"vendor/right","version":"1.0.0"}]),
    );
    let mut calls = Vec::new();
    let plan = plan_release(&paths(home.path()), &root, |id, _| {
      calls.push(id.to_owned());
      Ok(release(
        id,
        if id == "vendor/shared" {
          serde_json::json!([])
        } else {
          serde_json::json!([{"id":"vendor/shared","version":"1.0.0"}])
        },
      ))
    })
    .unwrap();
    assert_eq!(calls, ["vendor/left", "vendor/shared", "vendor/right"]);
    assert_eq!(
      plan
        .packages
        .iter()
        .map(|p| p.id.as_str())
        .collect::<Vec<_>>(),
      [
        "vendor/shared",
        "vendor/left",
        "vendor/right",
        "vendor/root"
      ]
    );
    assert_eq!(
      (plan.download_bytes, plan.installed_bytes, plan.peak_bytes),
      (40, Some(400), Some(840))
    );
    let mut changed = plan.clone();
    changed.packages[0].release.as_mut().unwrap().description = Some("changed".into());
    assert!(
      execute(&paths(home.path()), &changed, &plan.approval)
        .unwrap_err()
        .to_string()
        .contains("approval")
    );
    assert!(!home.path().join("data").exists());
  }
  #[test]
  fn rejects_cycle_and_conflicting_versions_without_installation() {
    let home = tempfile::tempdir().unwrap();
    let root = release(
      "vendor/root",
      serde_json::json!([{"id":"vendor/child","version":"1.0.0"}]),
    );
    let error = plan_release(&paths(home.path()), &root, |id, _| {
      Ok(release(
        id,
        serde_json::json!([{"id":"vendor/root","version":"1.0.0"}]),
      ))
    })
    .unwrap_err();
    assert!(error.to_string().contains("cycle"));
    let error = plan_release(&paths(home.path()), &root, |id, _| {
      Ok(release(
        id,
        serde_json::json!([{"id":"vendor/root","version":"2.0.0"}]),
      ))
    })
    .unwrap_err();
    assert!(error.to_string().contains("conflicting"));
    assert!(!home.path().join("data").exists());
  }
  #[test]
  fn explicit_repair_plan_does_not_read_corrupt_root_receipt() {
    let home = tempfile::tempdir().unwrap();
    let paths = paths(home.path());
    let release = release("vendor/root", serde_json::json!([]));
    let root = package_path(&paths, &release.id, &release.version).unwrap();
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("receipt.json"), "corrupt").unwrap();
    assert!(plan_release(&paths, &release, |_, _| unreachable!()).is_err());
    let plan = plan_reinstall(&paths, &release, |_, _| unreachable!()).unwrap();
    assert!(!plan.packages[0].installed);
    assert_eq!(plan.download_bytes, 10);
  }

  fn local_archive(root: &Path, release: &mut Release) -> PathBuf {
    let archive = root.join("root.tar.gz");
    let encoder = flate2::write::GzEncoder::new(
      fs::File::create(&archive).unwrap(),
      flate2::Compression::default(),
    );
    let mut tar = tar::Builder::new(encoder);
    let mut header = tar::Header::new_gnu();
    header.set_size(4);
    header.set_mode(0o600);
    header.set_cksum();
    tar
      .append_data(&mut header, "payload.txt", &b"root"[..])
      .unwrap();
    tar.into_inner().unwrap().finish().unwrap();
    release.assets[0].size_bytes = fs::metadata(&archive).unwrap().len();
    release.assets[0].sha256 = digest(&fs::read(&archive).unwrap());
    archive
  }

  #[test]
  fn offline_local_root_and_source_dependency_require_aggregate_consent_and_select_closure() {
    let home = tempfile::tempdir().unwrap();
    let paths = paths(home.path());
    let source = home.path().join("dependency");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("build.sh"),r#"#!/usr/bin/env python3
import argparse, hashlib, json, pathlib, platform, tarfile
p=argparse.ArgumentParser(); p.add_argument('--output',required=True); p.add_argument('--version',default='1.0.0'); a=p.parse_args()
root=pathlib.Path.cwd(); count=root/'build-count'; count.write_text(str(int(count.read_text())+1) if count.exists() else '1')
out=pathlib.Path(a.output); payload=out/'payload.txt'; payload.write_text('dependency')
archive=out/'payload.tar.gz'
with tarfile.open(archive,'w:gz') as tar: tar.add(payload,arcname='payload.txt')
release={'contract':'isos.package@v1','schema_version':'0.2.3','id':'vendor/child','kind':'component','version':a.version,'source_commit':'0'*40,'node_contributions':{},'assets':[{'os':'linux','arch':platform.machine(),'url':'https://github.com/vendor/child/releases/download/v1.0.0/payload.tar.gz','size_bytes':archive.stat().st_size,'sha256':hashlib.sha256(archive.read_bytes()).hexdigest()}]}
(out/'release.json').write_text(json.dumps(release))
"#).unwrap();
    fs::set_permissions(source.join("build.sh"), fs::Permissions::from_mode(0o700)).unwrap();
    sync::register_source(&paths, "vendor/child", &source).unwrap();
    let mut root = release(
      "vendor/root",
      serde_json::json!([{"id":"vendor/child","version":"1.0.0"}]),
    );
    let archive = local_archive(home.path(), &mut root);
    let plan = plan_local(&paths, &root, |_, _| panic!("all inputs are offline")).unwrap();
    assert_eq!(
      plan
        .packages
        .iter()
        .map(|p| p.id.as_str())
        .collect::<Vec<_>>(),
      ["vendor/child", "vendor/root"]
    );
    assert_eq!(plan.download_bytes, 0);
    assert_eq!((plan.installed_bytes, plan.peak_bytes), (None, None));
    assert!(
      execute_with_local(
        &paths,
        &plan,
        "wrong",
        &root.id,
        &root.version,
        &archive,
        false
      )
      .is_err()
    );
    assert!(!source.join("build-count").exists());
    assert!(
      !package_path(&paths, &root.id, &root.version)
        .unwrap()
        .exists()
    );
    execute_with_local(
      &paths,
      &plan,
      &plan.approval,
      &root.id,
      &root.version,
      &archive,
      false,
    )
    .unwrap();
    assert_eq!(fs::read_to_string(source.join("build-count")).unwrap(), "1");
    verify(&paths, "vendor/child", "1.0.0").unwrap();
    verify(&paths, "vendor/root", "1.0.0").unwrap();
    fs::write(source.join("untracked-edit"), "development content").unwrap();
    sync::register_source(&paths, "vendor/root", &source).unwrap();
    let refresh = plan_local(&paths, &root, |_, _| panic!("offline refresh")).unwrap();
    assert!(
      refresh
        .packages
        .iter()
        .find(|p| p.id == "vendor/root")
        .unwrap()
        .source
        .is_none()
    );
    assert_eq!(
      refresh
        .packages
        .iter()
        .filter(|p| p.source.is_some() && !p.installed)
        .count(),
      0
    );
    assert!(
      execute_with_local(
        &paths,
        &refresh,
        "stale",
        &root.id,
        &root.version,
        &archive,
        false
      )
      .is_err()
    );
    assert_eq!(fs::read_to_string(source.join("build-count")).unwrap(), "1");
    execute_with_local(
      &paths,
      &refresh,
      &refresh.approval,
      &root.id,
      &root.version,
      &archive,
      false,
    )
    .unwrap();
    assert_eq!(fs::read_to_string(source.join("build-count")).unwrap(), "1");
    let profile = crate::domain::profiles::Profile {
      name: "offline".into(),
      home: home.path().join("profile"),
      store: paths.data.join("state/packages"),
    };
    fs::write(
      paths.config.join("profile.json"),
      serde_json::to_vec(&profile).unwrap(),
    )
    .unwrap();
    fs::write(paths.config.join("package-selections.json"), "{}").unwrap();
    let graph = serde_json::json!({"cores":{"isos":{"layers":{"process":{"groups":{"test":{"nodes":{"root":{"package":{"id":"vendor/root","version":"1.0.0"}}}}}}}}}});
    crate::domain::profiles::commit(&paths, &graph).unwrap();
    let selected = crate::domain::profiles::selections(&paths)
      .unwrap()
      .unwrap();
    assert_eq!(selected.get("vendor/root").unwrap(), "1.0.0");
    assert_eq!(selected.get("vendor/child").unwrap(), "1.0.0");
    crate::domain::packages::verify_graph_packages(&paths, &graph).unwrap();
  }

  #[test]
  fn declared_unpacked_bound_rejects_entry_before_writing_and_preserves_store() {
    let home = tempfile::tempdir().unwrap();
    let paths = paths(home.path());
    let mut root = release("vendor/root", serde_json::json!([]));
    let archive = local_archive(home.path(), &mut root);
    root.assets[0].unpacked_size_bytes = Some(3);
    let plan = plan_local(&paths, &root, |_, _| unreachable!()).unwrap();
    assert!(
      execute_with_local(
        &paths,
        &plan,
        &plan.approval,
        &root.id,
        &root.version,
        &archive,
        false
      )
      .is_err()
    );
    assert!(
      !package_path(&paths, &root.id, &root.version)
        .unwrap()
        .exists()
    );
    let destination = home.path().join("unpack");
    fs::create_dir(&destination).unwrap();
    assert!(
      unpack_archive_bounded(&archive, &destination, Some(3))
        .unwrap_err()
        .to_string()
        .contains("declared unpacked size")
    );
    assert!(!destination.join("payload.txt").exists());
  }

  #[test]
  fn legacy_archive_size_does_not_claim_unpacked_bound() {
    let home = tempfile::tempdir().unwrap();
    let mut root = release("vendor/root", serde_json::json!([]));
    root.assets[0].unpacked_size_bytes = None;
    let plan = plan_release(&paths(home.path()), &root, |_, _| unreachable!()).unwrap();
    assert_eq!(plan.download_bytes, 10);
    assert_eq!((plan.installed_bytes, plan.peak_bytes), (None, None));
  }
}
