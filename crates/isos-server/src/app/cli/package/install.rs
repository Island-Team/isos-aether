use super::InstallArgs;
use crate::{app::config, domain::packages, runtime::process};
use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use std::{
  fs,
  io::{self, IsTerminal, Write},
  path::Path,
};

pub(in crate::app::cli) fn install_package(
  paths: &config::Paths,
  deployment: &str,
  mut args: InstallArgs,
  kind: Option<&str>,
) -> Result<()> {
  if let Some(file) = &args.graph {
    ensure!(
      kind.is_none(),
      "--graph is available through isos pkg install"
    );
    return sync_graph_packages(
      paths,
      deployment,
      file,
      &args.approve_download,
      args.approve_plan.as_deref(),
    );
  }
  if let Some(raw) = args.id.clone()
    && let Some((id, version)) = raw.split_once('@')
  {
    ensure!(
      !id.is_empty() && !version.is_empty() && !version.contains('@'),
      "package must be namespace/name@version or UUID@version with --center"
    );
    ensure!(
      args.version == "latest" || args.version == version,
      "package version conflicts with --version"
    );
    args.id = Some(id.to_owned());
    args.version = version.to_owned();
  }
  if let Some(center) = args.center.as_deref() {
    let id = args
      .id
      .as_deref()
      .context("--center requires an exact package pin")?;
    let plan = packages::plan::plan_center_store(
      paths,
      id,
      &args.version,
      center,
      args.asset.is_some(),
      args.uuid_store,
    )?;
    let release = plan
      .packages
      .last()
      .and_then(|p| p.release.as_ref())
      .context("signed plan release missing")?;
    if let Some(kind) = kind {
      ensure!(
        release.kind == kind,
        "{} is a {} package, expected {kind}",
        release.id,
        release.kind
      );
    }
    print_plan_space(paths, &plan)?;
    approve_install_plan(&plan, args.approve_plan.as_deref(), &[])?;
    packages::plan::execute_center(
      paths,
      id,
      &plan,
      args.approve_plan.as_deref().unwrap_or(&plan.approval),
      args.asset.as_deref(),
    )?;
    println!(
      "installed {} {} (Package Center {center})",
      release.id, args.version
    );
    return Ok(());
  }
  if args.source.is_none() && args.version == "source" {
    ensure!(
      args.manifest.is_none() && args.asset.is_none() && !args.reinstall,
      "source selection cannot use archive or repair arguments"
    );
    let id = args
      .id
      .as_deref()
      .context("source selection requires a package ID or --source path")?;
    let roots = [packages::PackagePin {
      id: id.into(),
      version: "source".into(),
      path: String::new(),
    }];
    let plan = packages::plan::plan_pins(paths, &roots, packages::catalog_release)?;
    print_plan_space(paths, &plan)?;
    approve_install_plan(&plan, args.approve_plan.as_deref(), &[])?;
    packages::plan::execute(paths, &plan, &plan.approval)?;
    println!("installed {id} source");
    return Ok(());
  }
  if let Some(source) = &args.source {
    ensure!(
      kind.is_none(),
      "source installation is available through isos pkg install"
    );
    ensure!(
      args.manifest.is_none()
        && args.asset.is_none()
        && !args.allow_unapproved
        && args.approve_download.is_empty(),
      "--source cannot be combined with --manifest, --asset, --allow-unapproved, or --approve-download"
    );
    if args.approve_plan.is_some() {
      let source = fs::canonicalize(source)?;
      let candidates: Vec<_> = packages::listing(paths)?
        .into_iter()
        .filter(|row| {
          row["source_kind"] == "local_source"
            && row["source_checkout"]
              .as_str()
              .is_some_and(|path| Path::new(path) == source)
            && args.id.as_deref().is_none_or(|id| row["id"] == id)
            && (args.version == "latest" || row["version"] == args.version)
        })
        .collect();
      ensure!(
        candidates.len() == 1,
        "plan approval requires one previously prepared source package; specify its ID and version"
      );
      let roots = [packages::PackagePin {
        id: candidates[0]["id"]
          .as_str()
          .context("source receipt has no ID")?
          .into(),
        version: candidates[0]["version"]
          .as_str()
          .context("source receipt has no version")?
          .into(),
        path: String::new(),
      }];
      let plan = packages::plan::plan_pins(paths, &roots, packages::catalog_release)?;
      print_plan_space(paths, &plan)?;
      approve_install_plan(&plan, args.approve_plan.as_deref(), &[])?;
      packages::plan::execute(paths, &plan, &plan.approval)?;
      println!("installed {} {} (source)", roots[0].id, roots[0].version);
      return Ok(());
    }
    let expected_version = (args.version != "latest").then_some(args.version.as_str());
    let install = if args.offline {
      packages::install_source_offline
    } else {
      packages::install_source
    };
    let (release, path) = install(
      paths,
      source,
      args.id.as_deref(),
      expected_version,
      args.rebind_from.as_deref(),
    )?;
    println!(
      "installed {} {} (source) at {}",
      release.id,
      release.version,
      path.display()
    );
    if args.offline {
      return Ok(());
    }
    let roots = [packages::PackagePin {
      id: release.id.clone(),
      version: release.version.clone(),
      path: String::new(),
    }];
    let plan = packages::plan::plan_pins(paths, &roots, packages::catalog_release)?;
    if plan
      .packages
      .iter()
      .any(|package| !package.installed && package.id != release.id)
    {
      print_plan_space(paths, &plan)?;
      approve_install_plan(&plan, args.approve_plan.as_deref(), &[])?;
      packages::plan::execute(paths, &plan, &plan.approval)?;
    }

    return Ok(());
  }
  ensure!(
    !args.allow_source_build,
    "--allow-source-build requires --source"
  );
  ensure!(
    args.approve_download.len() <= 1,
    "individual package installation accepts one --approve-download"
  );
  let release = match (&args.id, &args.manifest) {
    (Some(id), None) => packages::catalog_release(id, &args.version)?,
    (_, Some(file)) => {
      ensure!(
        args.allow_unapproved,
        "--manifest requires --allow-unapproved"
      );
      let release = packages::read_manifest(file)?;
      if let Some(id) = &args.id {
        ensure!(release.id == *id, "manifest ID differs from requested ID");
      }
      release
    }
    (None, None) => bail!("provide a package ID or --manifest <file>"),
  };
  if let Some(kind) = kind {
    ensure!(
      release.kind == kind,
      "{} is a {} package, expected {kind}",
      release.id,
      release.kind
    );
  }
  if args.reinstall {
    crate::domain::profiles::ensure_unreferenced(paths, &release.id, &release.version)?;
  }
  if args.asset.is_none() {
    ensure!(
      args.manifest.is_none(),
      "--manifest requires a local --asset; catalog downloads use an approved release"
    );
    ensure!(
      !args.allow_unapproved,
      "catalog download requires an approved release"
    );
    let plan = if args.reinstall {
      packages::plan::plan_reinstall(paths, &release, packages::catalog_release)?
    } else {
      packages::plan::plan_release(paths, &release, packages::catalog_release)?
    };
    print_plan_space(paths, &plan)?;
    approve_install_plan(&plan, args.approve_plan.as_deref(), &args.approve_download)?;
    if args.reinstall {
      packages::plan::execute_reinstall(
        paths,
        &plan,
        &plan.approval,
        &release.id,
        &release.version,
      )?;
    } else {
      packages::plan::execute(paths, &plan, &plan.approval)?;
    }
    println!("installed {} {} (release)", release.id, release.version);
    return Ok(());
  } else {
    ensure!(
      args.approve_download.is_empty(),
      "--approve-download applies only to catalog downloads"
    );
  }
  let path = if let Some(asset) = args.asset.as_deref() {
    ensure!(args.allow_unapproved, "--asset requires --allow-unapproved");
    let plan = if args.reinstall {
      packages::plan::plan_reinstall(paths, &release, packages::catalog_release)?
    } else {
      packages::plan::plan_local(paths, &release, packages::catalog_release)?
    };
    print_plan_space(paths, &plan)?;
    approve_install_plan(&plan, args.approve_plan.as_deref(), &[])?;
    packages::plan::execute_with_local(
      paths,
      &plan,
      &plan.approval,
      &release.id,
      &release.version,
      asset,
      args.reinstall,
    )?;
    packages::package_path(paths, &release.id, &release.version)?
  } else {
    unreachable!("catalog installation returned above")
  };
  println!(
    "installed {} {} at {}",
    release.id,
    release.version,
    path.display()
  );

  Ok(())
}

pub(super) fn sync_graph_packages(
  paths: &config::Paths,
  deployment: &str,
  file: &Path,
  approvals: &[String],
  approval: Option<&str>,
) -> Result<()> {
  let source = fs::read_to_string(file).context("cannot read package sync graph")?;
  let graph = process::normalize_saved_source(&source)?;
  prepare_graph_packages(paths, &graph, approvals, approval, true)?;
  println!("Prepared graph packages for {}", file.display());
  if let Ok(file) = file.canonicalize() {
    let pool = paths.config.join("graph-pool").canonicalize().ok();
    let name = file
      .file_name()
      .and_then(|name| name.to_str())
      .and_then(|name| name.strip_suffix(".nodes.json"));
    eprintln!(
      "Build the node library: {}",
      crate::app::cli::invocation(deployment, &["build"])?
    );
    if let Some(name) = name.filter(|name| {
      pool.as_deref() == file.parent() && process::validate_deployment_name(name).is_ok()
    }) {
      eprintln!(
        "Apply the graph: {}",
        crate::app::cli::invocation(deployment, &["apply", name])?
      );
    }
  }
  Ok(())
}

pub(super) fn prepare_graph_packages(
  paths: &config::Paths,
  graph: &Value,
  approvals: &[String],
  approval: Option<&str>,
  commit_selection: bool,
) -> Result<()> {
  crate::domain::graph::requirements::check_isos(graph, env!("CARGO_PKG_VERSION"))?;
  let plan = packages::plan::plan_graph(paths, graph, packages::catalog_release)?;
  print_plan_space(paths, &plan)?;
  approve_install_plan(&plan, approval, approvals)?;
  packages::plan::execute_graph(paths, graph, &plan, &plan.approval)?;
  if commit_selection {
    crate::domain::profiles::commit(paths, graph)?;
  }
  for package in &plan.packages {
    println!("verified {}@{}", package.id, package.version);
  }
  Ok(())
}

fn print_plan_space(paths: &config::Paths, plan: &packages::plan::InstallPlan) -> Result<()> {
  let bytes = |value: Option<u64>| {
    value
      .map(|n| format!("{n} bytes"))
      .unwrap_or_else(|| "unknown (source build or legacy size metadata)".into())
  };
  eprintln!(
    "Download: {} bytes; additional payload: {}; estimated peak extra: {}; available: {} bytes",
    plan.download_bytes,
    bytes(plan.installed_bytes),
    bytes(plan.peak_bytes),
    packages::plan::available_bytes(paths)?
  );
  Ok(())
}

fn approve_install_plan(
  plan: &packages::plan::InstallPlan,
  approval: Option<&str>,
  legacy: &[String],
) -> Result<()> {
  println!("{}", serde_json::to_string_pretty(plan)?);
  if plan.packages.iter().all(|package| package.installed) {
    return Ok(());
  }
  if let Some(approval) = approval {
    ensure!(
      approval == plan.approval,
      "install plan approval is stale; review the new plan"
    );
    return Ok(());
  }
  // Preserve exact-asset scripting only for an independent single release.
  if plan.center.is_none()
    && plan.packages.len() == 1
    && !legacy.is_empty()
    && let Some(release) = &plan.packages[0].release
  {
    ensure!(
      legacy.contains(&packages::download_preview(release)?.approval),
      "download approval does not match asset"
    );
    return Ok(());
  }
  ensure!(
    io::stdin().is_terminal(),
    "review the package list and disk requirements, then repeat with --approve-plan {}",
    plan.approval
  );
  print!("Install this complete package plan? Type yes: ");
  io::stdout().flush()?;
  let mut answer = String::new();
  io::stdin().read_line(&mut answer)?;
  ensure!(answer.trim() == "yes", "package installation cancelled");
  Ok(())
}

pub(in crate::app::cli) fn remove_kind(
  paths: &config::Paths,
  id: &str,
  version: &str,
  expected_kind: &str,
) -> Result<()> {
  let path = packages::package_path(paths, id, version)?;
  let release = packages::read_manifest(&path.join("release.json"))?;
  ensure!(
    release.kind == expected_kind,
    "{} is a {} package, expected {expected_kind}",
    id,
    release.kind
  );
  packages::remove(paths, id, version)?;
  println!("removed {id} {version}");
  Ok(())
}
