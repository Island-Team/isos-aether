use super::arguments::PackageConfigCommand;
use crate::{
  app::config,
  domain::{graph::graph_apply, packages},
};
use anyhow::{Context, Result, bail, ensure};
use std::{
  fs,
  io::{self, IsTerminal, Write},
  path::Path,
};

pub(super) fn configure_package(
  paths: &config::Paths,
  deployment: &str,
  pin: &str,
  service: Option<&str>,
  values: Option<&Path>,
  initialize: bool,
) -> Result<()> {
  let (id, version) = package_pin(pin)?;
  let package = packages::package_config::config_package(paths, id, version)?;
  if initialize && package.release.package_config.is_none() {
    ensure!(
      service.is_none() && values.is_none(),
      "package declares no local configuration"
    );
    println!("No local package configuration required for {pin}.");
    return Ok(());
  }
  let saved = packages::package_config::show_verified(paths, deployment, &package)?;
  let services: Vec<_> = package
    .release
    .node_contributions
    .iter()
    .flat_map(|nodes| &nodes.runtime_services)
    .filter(|item| service.is_none_or(|requested| requested == item.config_service_type))
    .collect();
  if let Some(service) = &service {
    ensure!(
      saved
        .descriptor
        .sections
        .iter()
        .any(|section| section.id == format!("services.{service}")),
      "package service {service} is not declared"
    );
  }
  ensure!(
    !initialize || service.is_none() || !services.is_empty(),
    "package runtime service is not declared"
  );
  let instances: Vec<_> = services
    .iter()
    .map(|item| item.config_service_type.clone())
    .collect();
  let mut missing = false;
  for item in &services {
    println!("Service {}", item.config_service_type);
    for requirement in &item.requirements {
      let status = packages::package_config::check_external_input(
        requirement,
        &saved,
        &item.config_service_type,
      );
      missing |= status.is_err();
      println!(
        "  {} ({}): {}",
        requirement.path,
        requirement.kind,
        status
          .as_ref()
          .map(|_| "ready".to_owned())
          .unwrap_or_else(|error| error.to_string())
      );
    }
    for entry in &item.environment {
      if entry.value.contains("${config.") {
        println!("  {} <- {}", entry.name, entry.value);
      }
    }
  }
  if initialize && values.is_none() {
    let invalid = packages::package_config::validate(&saved.descriptor, &saved.toml, &instances);
    if let Err(error) = &invalid {
      println!("Package configuration: {error}");
    }
    if !missing && invalid.is_ok() {
      println!("Local package prerequisites ready for {pin}.");
      return Ok(());
    }
    ensure!(
      io::stdin().is_terminal(),
      "set the listed local inputs using pkg configure {pin} or pkg init {pin} --values FILE"
    );
    println!("Set the listed local inputs in the configuration editor.");
  }
  let mut source = saved.toml.clone();
  if values.is_none()
    && service
      == saved
        .descriptor
        .setup
        .as_ref()
        .map(|setup| setup.service.as_str())
    && packages::package_config::setup_needed(&saved)
    && io::stdin().is_terminal()
  {
    let setup = saved
      .descriptor
      .setup
      .as_ref()
      .expect("setup_needed requires setup");
    print!("{}", setup.prompt.en);
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    if answer.trim().eq_ignore_ascii_case("y") {
      source = packages::package_config::run_setup(paths, &saved)?;
    }
  }
  let mut edited = None;
  let source = if let Some(values) = values {
    fs::read_to_string(values)?
  } else {
    let editor = ["VISUAL", "EDITOR"]
      .into_iter()
      .find_map(|name| {
        std::env::var(name)
          .ok()
          .filter(|value| !value.trim().is_empty())
      })
      .unwrap_or_else(|| "nano".into());
    let temp = tempfile::Builder::new()
      .prefix("isos-package-config-")
      .suffix(".toml")
      .tempfile()?;
    fs::write(temp.path(), &source)?;
    let editor_parts = shlex::split(&editor).context("invalid VISUAL or EDITOR command")?;
    let (program, arguments) = editor_parts
      .split_first()
      .context("VISUAL or EDITOR must name an editor")?;
    let status = std::process::Command::new(program)
      .args(arguments)
      .arg(temp.path())
      .status()
      .context("could not start config editor; set VISUAL or EDITOR to an installed editor")?;
    ensure!(status.success(), "config editor failed");
    let source = fs::read_to_string(temp.path())?;
    edited = Some(temp);
    source
  };
  if source == saved.toml && !initialize {
    println!("package config unchanged for {id}@{version}");
    return Ok(());
  }
  let result = if initialize {
    packages::package_config::initialize(paths, &saved, service, &source)
  } else {
    packages::package_config::save(paths, deployment, id, version, &saved.revision, &source)
  };
  let updated = match result {
    Ok(updated) => updated,
    Err(error) => {
      let Some(temp) = edited else {
        return Err(error);
      };
      let draft = temp
        .into_temp_path()
        .keep()
        .context("could not retain invalid package config draft")?;
      if initialize {
        bail!(
          "package config was not saved: {error:#}\nYour edited draft is at {}. Correct it, then retry package init with --values.",
          draft.display()
        );
      }
      bail!(
        "package config was not saved: {error:#}\nYour edited draft is at {}. Correct it there, run `isos pkg config validate {id}@{version} {}`, then run `isos pkg config import {id}@{version} {} --revision {}`.",
        draft.display(),
        draft.display(),
        draft.display(),
        saved.revision
      );
    }
  };
  println!(
    "saved {}@{} package config revision {}",
    id, version, updated.revision
  );
  Ok(())
}

pub(super) fn package_pin(pin: &str) -> Result<(&str, &str)> {
  let (id, version) = pin
    .rsplit_once('@')
    .context("package pin must be namespace/name@version")?;
  ensure!(!id.is_empty() && !version.is_empty(), "invalid package pin");
  Ok((id, version))
}

pub(super) fn run(
  paths: &config::Paths,
  deployment: &str,
  command: PackageConfigCommand,
) -> Result<()> {
  match command {
    PackageConfigCommand::Show { pin } => {
      let (id, version) = package_pin(&pin)?;
      let saved = packages::package_config::show(paths, deployment, id, version)?;
      println!("{}", saved.toml);
    }
    PackageConfigCommand::Validate { pin, file } => {
      let (id, version) = package_pin(&pin)?;
      let saved = packages::package_config::show(paths, deployment, id, version)?;
      packages::package_config::validate_draft(
        &saved.descriptor,
        &fs::read_to_string(file)?,
        &saved.id,
      )?;
      println!("valid package config for {id}@{version}");
    }
    PackageConfigCommand::Check {
      pin,
      file,
      graph,
      graph_revision,
    } => {
      let arrival = packages::check_reuse::Arrival::now();
      let (id, version) = package_pin(&pin)?;
      let file = file.map(fs::read_to_string).transpose()?;
      let result = if let Some(revision) = graph_revision {
        let _manager = crate::runtime::lock::Lock::take(paths)?;
        let name = graph.unwrap_or_else(|| paths.bound_graph_name(deployment));
        let proposal = graph_apply::pool_proposal(paths, &name, Some(&revision))
          .map_err(|error| anyhow::anyhow!(error.to_string()))?;
        let _store = crate::domain::profiles::StoreLock::take(paths)?;
        let source = match file {
          Some(source) => source,
          None => crate::domain::graph::generated::selected_config_source(
            paths,
            deployment,
            &proposal.graph,
            id,
            version,
          )?,
        };
        crate::domain::graph::generated::check_package_selection(
          paths,
          deployment,
          &proposal.graph,
          id,
          version,
          &source,
          &arrival,
        )
      } else {
        let source = match file {
          Some(source) => source,
          None => packages::package_config::show(paths, deployment, id, version)?.toml,
        };
        packages::package_config::check_draft(paths, deployment, id, version, &source, &arrival)
      };
      println!("{}", serde_json::to_string_pretty(&result)?);
      ensure!(
        result["valid"] == true,
        "package configuration check did not pass"
      );
    }
    PackageConfigCommand::History { pin } => {
      let (id, version) = package_pin(&pin)?;
      let history = packages::check_history::recent(paths, deployment, id, version)?;
      println!("{}", serde_json::to_string_pretty(&history)?);
    }
    PackageConfigCommand::Import {
      pin,
      file,
      revision,
    } => {
      let (id, version) = package_pin(&pin)?;
      let updated = packages::package_config::save(
        paths,
        deployment,
        id,
        version,
        &revision,
        &fs::read_to_string(file)?,
      )?;
      println!(
        "saved {}@{} package config revision {}",
        id, version, updated.revision
      );
    }
  }
  Ok(())
}
