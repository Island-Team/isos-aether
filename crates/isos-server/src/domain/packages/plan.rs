//! Resolve the complete dependency closure before any payload download or source execution.
use super::*;
use crate::domain::graph::requirements::UuidStoreBinding;
pub(crate) mod batch;

#[derive(Debug, Clone, Serialize)]
pub struct PlannedPackage {
  pub id: String,
  pub version: String,
  pub installed: bool,
  pub release: Option<Release>,
  pub source: Option<PathBuf>,
  #[serde(skip_serializing_if = "Option::is_none")]
  payload_sha256: Option<String>,
  #[serde(skip_serializing_if = "BTreeMap::is_empty")]
  dependency_aliases: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstallPlan {
  #[serde(skip_serializing_if = "Option::is_none")]
  pub center: Option<catalog_index::InstallOrigin>,
  #[serde(skip_serializing_if = "std::ops::Not::not")]
  pub uuid_store: bool,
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

#[derive(Clone, Copy)]
enum Slots<'a> {
  Named,
  SignedUuid,
  BoundUuid(&'a BTreeMap<String, UuidStoreBinding>),
}

impl Slots<'_> {
  fn uuid_store(&self) -> bool {
    !matches!(self, Self::Named)
  }
}

pub fn plan_graph(
  paths: &Paths,
  graph: &serde_json::Value,
  resolve: impl FnMut(&str, &str) -> Result<Release>,
) -> Result<InstallPlan> {
  let pins = collect_pins(graph)?;
  let bindings = crate::domain::graph::requirements::uuid_store_bindings(graph)?;
  let slots = bindings.as_ref().map_or(Slots::Named, Slots::BoundUuid);
  let plan = if let Some(center) =
    crate::domain::graph::requirements::center_for_lineage_sync(paths, graph)?
  {
    let index = catalog_index::for_install(paths, &center.source)?;
    ensure!(
      index.origin.key_id == center.key_id,
      "configured Center key differs from saved graph binding"
    );
    plan_pins_with(
      paths,
      &pins,
      |id, version| {
        if slots.uuid_store() {
          index.resolve_for_uuid_store(id, version)
        } else {
          index.resolve(id, version)
        }
      },
      Some(index.origin.clone()),
      None,
      slots,
      slots.uuid_store().then_some(&index),
    )?
  } else {
    plan_pins_with(paths, &pins, resolve, None, None, slots, None)?
  };
  crate::domain::graph::requirements::check_package_lineage_plan(paths, graph, &plan)?;
  Ok(plan)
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

/// Resolve an exact release and every dependency from one authenticated snapshot.
pub fn plan_center_store(
  paths: &Paths,
  id: &str,
  version: &str,
  source: &str,
  use_local_archive: bool,
  uuid_store: bool,
) -> Result<InstallPlan> {
  let index = catalog_index::for_install(paths, source)?;
  let id = index.id_for_selector(id, version)?;
  let root = PackagePin {
    id: id.into(),
    version: version.into(),
    path: String::new(),
  };
  let mut plan = plan_pins_with(
    paths,
    &[root],
    |id, version| {
      if uuid_store {
        index.resolve_attested(id, version)
      } else {
        index.resolve(id, version)
      }
    },
    Some(index.origin.clone()),
    None,
    if uuid_store {
      Slots::SignedUuid
    } else {
      Slots::Named
    },
    uuid_store.then_some(&index),
  )?;
  if use_local_archive {
    count_local_root(&mut plan, id)?;
  }
  Ok(plan)
}

/// Explicit repair plans resolve supplied root metadata rather than trusting corrupted receipts.
pub fn plan_reinstall(
  paths: &Paths,
  release: &Release,
  resolve: impl FnMut(&str, &str) -> Result<Release>,
) -> Result<InstallPlan> {
  let root = PackagePin {
    id: release.id.clone(),
    version: release.version.clone(),
    path: String::new(),
  };
  plan_pins_with(
    paths,
    &[root],
    resolve,
    None,
    Some(ExplicitRelease::Repair(release)),
    Slots::Named,
    None,
  )
}

/// Plan a local archive while counting only dependency archives as network downloads.
pub fn plan_local(
  paths: &Paths,
  release: &Release,
  resolve: impl FnMut(&str, &str) -> Result<Release>,
) -> Result<InstallPlan> {
  let root = PackagePin {
    id: release.id.clone(),
    version: release.version.clone(),
    path: String::new(),
  };
  let mut plan = plan_pins_with(
    paths,
    &[root],
    resolve,
    None,
    Some(ExplicitRelease::Archive(release)),
    Slots::Named,
    None,
  )?;
  count_local_root(&mut plan, &release.id)?;
  Ok(plan)
}

fn count_local_root(plan: &mut InstallPlan, id: &str) -> Result<()> {
  if let Some(package) = plan.packages.iter().find(|p| p.id == id && !p.installed) {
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
  Ok(())
}

pub fn plan_pins(
  paths: &Paths,
  roots: &[pin::PackagePin],
  resolve: impl FnMut(&str, &str) -> Result<Release>,
) -> Result<InstallPlan> {
  plan_pins_with(paths, roots, resolve, None, None, Slots::Named, None)
}

#[derive(Clone, Copy)]
enum ExplicitRelease<'a> {
  Repair(&'a Release),
  Archive(&'a Release),
}

fn plan_pins_with(
  paths: &Paths,
  roots: &[pin::PackagePin],
  mut resolve: impl FnMut(&str, &str) -> Result<Release>,
  center: Option<catalog_index::InstallOrigin>,
  explicit_release: Option<ExplicitRelease<'_>>,
  slots: Slots<'_>,
  index: Option<&catalog_index::InstallIndex>,
) -> Result<InstallPlan> {
  struct Resolver<'a, F> {
    paths: &'a Paths,
    resolve: F,
    center: Option<&'a catalog_index::InstallOrigin>,
    slots: Slots<'a>,
    index: Option<&'a catalog_index::InstallIndex>,
    explicit_release: Option<ExplicitRelease<'a>>,
    selected: BTreeMap<String, String>,
    visiting: BTreeSet<String>,
    complete: BTreeMap<String, Option<String>>,
    packages: Vec<PlannedPackage>,
  }
  impl<F: FnMut(&str, &str) -> Result<Release>> Resolver<'_, F> {
    fn visit(&mut self, id: &str, version: &str, expected_uuid: Option<&str>) -> Result<()> {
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
      if let Some(uuid) = self.complete.get(id) {
        return lineage::require_dependency_uuid(id, version, expected_uuid, uuid.as_deref());
      }
      self.visiting.insert(id.to_owned());
      let (mut package, uuid) = self.select(id, version, expected_uuid)?;
      lineage::require_dependency_uuid(id, version, expected_uuid, uuid.as_deref())?;
      if let Some(release) = &package.release {
        ensure!(
          release.id == id && release.version == version,
          "resolved package identity mismatch"
        );
        let mut aliases = BTreeMap::new();
        for dependency in &release.dependencies {
          let name = match (self.index, dependency.uuid.as_deref()) {
            (Some(index), Some(uuid)) => {
              index.dependency_name(&dependency.id, &dependency.version, uuid)?
            }
            _ => package
              .dependency_aliases
              .get(&dependency.id)
              .map_or(dependency.id.as_str(), String::as_str),
          };
          if name != dependency.id {
            aliases.insert(dependency.id.clone(), name.to_owned());
          }
          self.visit(name, &dependency.version, dependency.uuid.as_deref())?;
        }
        ensure!(
          !package.installed || package.dependency_aliases == aliases,
          "installed dependency aliases differ from the signed plan for {id}@{version}"
        );
        package.dependency_aliases = aliases;
      }
      self.packages.push(package);
      self.visiting.remove(id);
      self.complete.insert(id.into(), uuid);
      Ok(())
    }

    fn select(
      &mut self,
      id: &str,
      version: &str,
      expected_uuid: Option<&str>,
    ) -> Result<(PlannedPackage, Option<String>)> {
      let binding = match self.slots {
        Slots::BoundUuid(bindings) => Some(
          bindings
            .get(id)
            .with_context(|| format!("package {id}@{version} has no saved UUID binding"))?,
        ),
        _ => None,
      };
      let action = |release: Option<Release>, installed, source| PlannedPackage {
        id: id.into(),
        version: version.into(),
        installed,
        release,
        source,
        payload_sha256: binding.map(|binding| binding.payload_sha256.clone()),
        dependency_aliases: BTreeMap::new(),
      };
      if let Some(ExplicitRelease::Repair(release)) = self.explicit_release
        && release.id == id
        && release.version == version
      {
        release.validate()?;
        let uuid = lineage::declared_uuid(release)?.map(str::to_owned);
        return Ok((action(Some(release.clone()), false, None), uuid));
      }
      if let Some(center) = self.center {
        let release = (self.resolve)(id, version)?;
        let declared_uuid = lineage::declared_uuid(&release)?;
        let installed = signed_slot(self.paths, center, &release, self.slots.uuid_store())?;
        let uuid = declared_uuid
          .or_else(|| installed.as_ref().and_then(VerifiedPackage::store_uuid))
          .map(str::to_owned);
        if let Some(bound) = binding {
          ensure!(
            uuid.is_some(),
            "restore reviewed historical package {id}@{version} using pkg identity adopt"
          );
          lineage::require_dependency_uuid(id, version, Some(&bound.uuid), uuid.as_deref())?;
        }
        let mut package = action(Some(release), installed.is_some(), None);
        if let Some(installed) = installed {
          package.dependency_aliases = installed.receipt.dependency_aliases;
        }
        return Ok((package, uuid));
      }
      if let Some(bound) = binding {
        let verified = identity_store::verify(self.paths, &bound.uuid, version)?;
        let mut package = action(Some(verified.release), true, None);
        package.dependency_aliases = verified.receipt.dependency_aliases;
        return Ok((package, verified.receipt.package_uuid));
      }
      let installed = package_path(self.paths, id, version)?.exists();
      let verified = if installed {
        Some(verify(self.paths, id, version)?)
      } else {
        None
      };
      if let Some(verified) = verified {
        return Ok((
          action(Some(verified.release), true, None),
          verified.receipt.package_uuid,
        ));
      }
      ensure!(
        expected_uuid.is_none(),
        "package dependency {id}@{version} with UUID {} requires a verified local install or a signed Center plan",
        expected_uuid.unwrap_or_default()
      );
      if let Some(ExplicitRelease::Archive(release)) = self.explicit_release
        && release.id == id
        && release.version == version
      {
        release.validate()?;
        return Ok((
          action(Some(release.clone()), false, None),
          lineage::declared_uuid(release)?.map(str::to_owned),
        ));
      }
      let source = if !matches!(self.explicit_release, Some(ExplicitRelease::Repair(_))) {
        sync::source_path(self.paths, id)?
      } else {
        None
      };
      if version == "source" || source.is_some() {
        let source = source
          .with_context(|| format!("register a local source for {id} before selecting source"))?;
        return Ok((action(None, false, Some(source)), None));
      }
      let release = (self.resolve)(id, version)?;
      release.validate()?;
      Ok((action(Some(release), false, None), None))
    }
  }
  let mut resolver = Resolver {
    paths,
    resolve: &mut resolve,
    center: center.as_ref(),
    slots,
    index,
    explicit_release,
    selected: BTreeMap::new(),
    visiting: BTreeSet::new(),
    complete: BTreeMap::new(),
    packages: Vec::new(),
  };
  for root in roots {
    resolver.visit(&root.id, &root.version, None)?;
  }
  if slots.uuid_store() {
    let mut uuids = BTreeSet::new();
    for (id, uuid) in &resolver.complete {
      let uuid = uuid
        .as_deref()
        .context("UUID store requires an advertised package UUID")?;
      ensure!(
        uuids.insert(uuid),
        "UUID store plan selects more than one pin for package UUID {uuid}, including {id}"
      );
    }
  }
  lineage::verify_dependency_closure(resolver.packages.iter().filter_map(|package| {
    let release = package.release.as_ref()?;
    Some((release, resolver.complete[&package.id].as_deref()))
  }))?;
  let packages = resolver.packages;
  let mut plan = InstallPlan {
    center,
    uuid_store: slots.uuid_store(),
    packages,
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

pub(super) fn signed_slot(
  paths: &Paths,
  center: &catalog_index::InstallOrigin,
  release: &Release,
  uuid_store: bool,
) -> Result<Option<VerifiedPackage>> {
  let package = if uuid_store {
    let Some(uuid) = lineage::declared_uuid(release)? else {
      return historical_adoption::installed_for_index(paths, center, release);
    };
    let slot = identity_store::destination(
      paths,
      uuid,
      &release.version,
      center,
      &digest(&canonical_json(release)?),
    )?;
    if !slot.target.try_exists()? {
      return Ok(None);
    }
    identity_store::verify(paths, uuid, &release.version)?
  } else {
    if !package_path(paths, &release.id, &release.version)?.exists() {
      return Ok(None);
    }
    verify(paths, &release.id, &release.version)?
  };
  verify_center_match(&package, release)?;
  Ok(Some(package))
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

/// Recheck the signed source and its whole plan before opening any archive.
pub fn execute_center(
  paths: &Paths,
  selector: &str,
  plan: &InstallPlan,
  approval: &str,
  archive: Option<&Path>,
) -> Result<()> {
  let center = plan
    .center
    .as_ref()
    .context("missing signed Package Center source")?;
  let root = plan.packages.last().context("missing package plan root")?;
  let current = plan_center_store(
    paths,
    selector,
    &root.version,
    &center.source,
    archive.is_some(),
    plan.uuid_store,
  )?;
  execute_verified_center(
    paths,
    plan,
    &current,
    approval,
    archive.map(|path| (root.id.as_str(), path)),
  )
}

pub fn execute_graph(
  paths: &Paths,
  graph: &serde_json::Value,
  plan: &InstallPlan,
  approval: &str,
) -> Result<()> {
  if plan.center.is_none() && !plan.uuid_store {
    return execute(paths, plan, approval);
  }
  let current = plan_graph(paths, graph, |_, _| {
    anyhow::bail!("signed graph acquisition requires its bound Center")
  })?;
  if current.uuid_store && current.center.is_none() {
    ensure!(
      current.approval == plan.approval
        && approval == plan.approval
        && current.packages.iter().all(|package| package.installed),
      "UUID graph plan changed; review the new plan"
    );
    return Ok(());
  }
  execute_verified_center(paths, plan, &current, approval, None)?;
  if current.uuid_store {
    resolve_verified_graph_packages(paths, graph)?;
  }
  Ok(())
}

fn execute_verified_center(
  paths: &Paths,
  plan: &InstallPlan,
  current: &InstallPlan,
  approval: &str,
  local_archive: Option<(&str, &Path)>,
) -> Result<()> {
  let root = plan.packages.last().context("missing package plan root")?;
  if current.approval != plan.approval || approval != plan.approval {
    return Err(failure(
      &root.id,
      &root.version,
      "package_download_unapproved",
      "approval",
    ))
    .context("signed Package Center install plan approval is stale; review the new plan");
  }
  let verified_center = current
    .center
    .as_ref()
    .context("missing verified Package Center")?;
  preflight_space(paths, current)?;
  let exact: BTreeMap<_, _> = current
    .packages
    .iter()
    .map(|package| ((package.id.as_str(), package.version.as_str()), package))
    .collect();
  for package in &current.packages {
    let release = package
      .release
      .as_ref()
      .context("signed plan release missing")?;
    if current.uuid_store {
      for dependency in &release.dependencies {
        let name = package
          .dependency_aliases
          .get(&dependency.id)
          .map_or(dependency.id.as_str(), String::as_str);
        let required = exact
          .get(&(name, dependency.version.as_str()))
          .and_then(|package| package.release.as_ref())
          .context("signed UUID dependency manifest missing")?;
        ensure!(
          signed_slot(paths, verified_center, required, true)?.is_some(),
          "verified UUID dependency is missing: {}@{}",
          dependency.id,
          dependency.version
        );
      }
    } else {
      verify_installed_dependency_uuids(paths, release)?;
    }
    if package.installed {
      let installed = signed_slot(paths, verified_center, release, current.uuid_store)?
        .context("approved installed package disappeared")?;
      ensure!(
        installed.receipt.dependency_aliases == package.dependency_aliases,
        "installed dependency aliases changed after approval"
      );
      continue;
    }
    let archive = local_archive
      .filter(|(id, _)| *id == package.id)
      .map(|(_, path)| path);
    install_archive(
      paths,
      release,
      if current.uuid_store {
        ArchiveSource::SignedIdentity(
          verified_center,
          archive,
          package.payload_sha256.as_deref(),
          &package.dependency_aliases,
        )
      } else {
        ArchiveSource::Signed(verified_center, archive)
      },
      false,
    )?;
  }
  Ok(())
}

pub fn execute_reinstall(
  paths: &Paths,
  plan: &InstallPlan,
  approval: &str,
  id: &str,
  version: &str,
) -> Result<()> {
  ensure!(
    plan.center.is_none(),
    "signed Package Center plans require signed execution"
  );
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
    verify_installed_dependency_uuids(paths, release)?;
    if package.installed {
      verify_installed_action(paths, package)?;
      continue;
    }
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
  ensure!(
    plan.center.is_none() && !plan.uuid_store,
    "signed Package Center plans require signed execution"
  );
  let mut checked = plan.clone();
  checked.seal()?;
  ensure!(
    checked.approval == plan.approval && approval == plan.approval,
    "package install plan approval required or stale"
  );
  preflight_space(paths, plan)?;
  for package in &plan.packages {
    if let Some(release) = &package.release {
      verify_installed_dependency_uuids(paths, release)?;
    }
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
      verify_installed_action(paths, package)?;
      continue;
    }
    if let Some(source) = &package.source {
      install_registered_source(paths, source, &package.id, &package.version, |built| {
        for dependency in &built.dependencies {
          let approved = plan
            .packages
            .iter()
            .any(|p| p.id == dependency.id && p.version == dependency.version);
          ensure!(
            approved,
            "source build declares new dependency {}@{}; review a new install plan before fetching dependencies",
            dependency.id,
            dependency.version
          );
        }
        Ok(())
      })?;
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

fn verify_installed_action(paths: &Paths, package: &PlannedPackage) -> Result<()> {
  let current = verify(paths, &package.id, &package.version)?;
  let approved = package
    .release
    .as_ref()
    .context("approved installed release missing")?;
  ensure!(
    canonical_json(&current.release)? == canonical_json(approved)?,
    "installed package {}@{} changed after approval; review a new plan",
    package.id,
    package.version
  );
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
      qualification_projection: None,
    }
  }
  #[test]
  fn build_counts_shared_slots_once_and_detects_changed_graph_revisions() {
    let home = tempfile::tempdir().unwrap();
    let paths = paths(home.path());
    let release = release("vendor/shared", serde_json::json!([]));
    let plan = plan_release(&paths, &release, |_, _| unreachable!()).unwrap();
    let draft = include_bytes!("../../../../../config/graph-pool/demo.nodes.json");
    let mut graphs = Vec::new();
    for name in ["one", "two"] {
      graphs::import(&paths, name, draft).unwrap();
      graphs.push(batch::GraphPlan {
        name: name.into(),
        saved: crate::domain::graph::graph_contract::parse(draft).unwrap(),
        plan: plan.clone(),
      });
    }
    let space = batch::space(&graphs).unwrap();
    assert_eq!((space.download, space.payload, space.peak), (10, 100, 210));
    assert!(!space.incomplete);

    fs::OpenOptions::new()
      .append(true)
      .open(paths.graph_pool_path("two"))
      .unwrap()
      .write_all(b" ")
      .unwrap();
    assert!(
      batch::execute_batch(&paths, &graphs, |_, _| panic!("must reject stale approval"))
        .unwrap_err()
        .to_string()
        .contains("saved graph two changed")
    );

    graphs[1].plan.packages[0].release.as_mut().unwrap().assets[0].sha256 = "f".repeat(64);
    assert!(
      batch::space(&graphs)
        .unwrap_err()
        .to_string()
        .contains("graphs disagree")
    );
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
  fn rechecks_the_uuid_of_an_already_selected_dependency() {
    let home = tempfile::tempdir().unwrap();
    let root = PackagePin {
      id: "vendor/root".into(),
      version: "1.0.0".into(),
      path: String::new(),
    };
    let origin = catalog_index::InstallOrigin {
      source: "vendor".into(),
      key_id: "a".repeat(64),
      revision: 1,
      snapshot_sha256: "b".repeat(64),
      expires_at: 1,
    };
    let shared = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";
    let wrong = "17ed24c7-fa43-49d5-9de4-90a74915966b";
    let mut shared_visits = 0;
    let error = plan_pins_with(
      &paths(home.path()),
      &[root],
      |id, _| {
        let deps = match id {
          "vendor/root" => serde_json::json!([
            {"id":"vendor/left","version":"1.0.0"}, {"id":"vendor/right","version":"1.0.0"}
          ]),
          "vendor/left" | "vendor/right" => serde_json::json!([{
            "id":"vendor/shared","version":"1.0.0",
            "uuid": if id == "vendor/left" {shared} else {wrong}
          }]),
          _ => {
            shared_visits += 1;
            serde_json::json!([])
          }
        };
        let mut release = release(id, deps);
        if id != "vendor/root" {
          let uuid = if id == "vendor/shared" { shared } else { wrong };
          release.contracts = vec![
            lineage::CONTRACT.into(),
            format!("{}{uuid}", lineage::UUID_PREFIX),
          ];
          if id != "vendor/shared" {
            release.schema_version = release::UUID_DEPENDENCY_SCHEMA.into();
          }
        }
        Ok(release)
      },
      Some(origin),
      None,
      Slots::Named,
      None,
    )
    .unwrap_err();
    assert_eq!(shared_visits, 1);
    assert!(
      error
        .to_string()
        .contains("vendor/shared@1.0.0 requires UUID"),
      "{error}"
    );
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
    sync::register_source(&paths, "vendor/root", &source).unwrap();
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
