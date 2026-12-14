//! Package-specific CLI arguments, authoring, configuration, and acquisition.
mod arguments;
mod authoring;
mod bindings;
mod configuration;
mod install;

pub(crate) use arguments::{InstallArgs, PackageCommand};
pub(in crate::app) use authoring::generate_proto;
pub(crate) use bindings::generate_official;
pub(super) use install::{install_package, remove_kind};
use arguments::{
  PackageDependencyCommand, PackageIdentityCommand, PackageIndexCommand, PackageSourceCommand,
};
use configuration::{configure_package, package_pin};
use install::{prepare_graph_packages, sync_graph_packages};
use crate::{
  app::config,
  domain::{
    graph::{graph_contract, node_sets},
    packages,
    registry::release,
  },
  runtime::process,
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{fs, path::Path};

impl PackageCommand {
  pub(crate) fn skips_home_setup(&self) -> bool {
    matches!(
      self,
      Self::New { .. }
        | Self::Build { .. }
        | Self::PrepareCheckerRuntime { .. }
        | Self::Bindings { .. }
    )
  }
}

/// Authoring commands run without opening an active home.
pub(crate) fn run_early(command: &PackageCommand) -> Result<bool> {
  if let PackageCommand::Bindings {
    descriptor,
    output,
    check,
  } = command
  {
    bindings::generate(descriptor, output, *check)?;
    return Ok(true);
  }
  authoring::run(command)
}

fn save_graph_requirements(paths: &config::Paths, file: &Path) -> Result<()> {
  let _lock = crate::runtime::lock::Lock::take(paths)?;
  let before = fs::read(file).context("cannot read requirements graph")?;
  let mut graph: Value = serde_json::from_slice(&before)?;
  ensure!(
    graph_contract::is_saved(&graph) && graph["nodes"].is_object() && graph.get("cores").is_none(),
    "convert the graph to {} before refreshing requirements",
    graph_contract::SAVED_VERSION
  );
  crate::domain::graph::requirements::refresh(&mut graph)?;
  graph_contract::to_internal(&graph)?;
  let mut bytes = serde_json::to_vec_pretty(&graph)?;
  bytes.push(b'\n');
  ensure!(
    fs::read(file)? == before,
    "graph revision changed; reload before saving requirements"
  );
  if bytes != before {
    config::atomic_write(file, &bytes)?;
  }
  println!("{}", serde_json::to_string_pretty(&graph["requirements"])?);
  Ok(())
}

fn bind_graph_lineage(
  paths: &config::Paths,
  file: &Path,
  expected: Option<&str>,
  center: Option<&str>,
  from_draft: Option<&Path>,
  expected_draft: Option<&str>,
) -> Result<()> {
  let _manager = crate::runtime::lock::Lock::take(paths)?;
  let _store = crate::domain::profiles::StoreLock::take(paths)?;
  ensure!(
    fs::symlink_metadata(file)?.is_file(),
    "expected a regular graph file"
  );
  let before = fs::read(file)?;
  ensure!(
    before.len() <= graph_contract::MAX_GRAPH_BYTES,
    "node graph exceeds 1 MiB"
  );
  let revision = graph_contract::revision(&before);
  ensure!(
    expected.is_none_or(|value| value == revision),
    "graph revision changed; reload before binding"
  );
  let mut graph: Value = serde_json::from_slice(&before)?;
  ensure!(
    graph_contract::is_saved(&graph),
    "expected a flat saved graph"
  );
  let draft_revision = if let Some(draft) = from_draft {
    ensure!(
      fs::symlink_metadata(draft)?.is_file(),
      "expected a regular draft graph file"
    );
    let bytes = fs::read(draft)?;
    ensure!(
      bytes.len() <= graph_contract::MAX_GRAPH_BYTES,
      "draft node graph exceeds 1 MiB"
    );
    let revision = graph_contract::revision(&bytes);
    ensure!(
      expected.is_none() || expected_draft == Some(revision.as_str()),
      "draft graph revision changed or missing; review the upgrade preview"
    );
    let candidate = serde_json::from_slice(&bytes)?;
    graph = crate::domain::graph::requirements::upgrade_lineage(
      paths,
      &graph,
      candidate,
      center.context("signed Center required for a UUID graph upgrade")?,
    )?;
    Some(revision)
  } else {
    crate::domain::graph::requirements::bind_lineage(paths, &mut graph, center)?;
    None
  };
  if expected.is_some() {
    ensure!(
      fs::read(file)? == before,
      "graph revision changed; reload before binding"
    );
    let mut bytes = serde_json::to_vec_pretty(&graph)?;
    bytes.push(b'\n');
    config::atomic_write(file, &bytes)?;
  }
  let mut result = json!({
    "previous_revision": revision,
    "written": expected.is_some(),
    "package_lineage": graph["requirements"]["package_lineage"]
  });
  if let Some(revision) = draft_revision {
    result["draft_revision"] = json!(revision);
  }
  println!("{}", serde_json::to_string_pretty(&result)?);
  Ok(())
}

pub(crate) fn run(paths: &config::Paths, deployment: &str, cmd: PackageCommand) -> Result<()> {
  match cmd {
    PackageCommand::New { .. }
    | PackageCommand::Build { .. }
    | PackageCommand::PrepareCheckerRuntime { .. }
    | PackageCommand::Sdk { .. }
    | PackageCommand::Bindings { .. } => {
      unreachable!("authoring commands run before home discovery")
    }
    PackageCommand::Identity { command } => {
      let result = match command {
        PackageIdentityCommand::List => {
          serde_json::to_value(packages::identity_store::list(paths)?)?
        }
        PackageIdentityCommand::Verify { uuid, version } => {
          serde_json::to_value(packages::identity_store::verify(paths, &uuid, &version)?.receipt)?
        }
        PackageIdentityCommand::Authority { uuid } => {
          packages::identity_store::inspect_authority(paths, &uuid)?
        }
        PackageIdentityCommand::Transfer {
          uuid,
          proof,
          from_center,
          sequence,
          approve_plan,
        } => {
          let approval = approve_plan.as_deref();
          let plan = match (proof, from_center, sequence) {
            (Some(proof), None, None) => {
              packages::identity_store::transfer(paths, &uuid, &proof, approval)?
            }
            (None, Some(source), Some(sequence)) => packages::identity_store::transfer_from_center(
              paths, &uuid, &source, sequence, approval,
            )?,
            _ => anyhow::bail!("provide a proof file or a Center and its exact proof sequence"),
          };
          serde_json::to_value(plan)?
        }
        PackageIdentityCommand::Adopt {
          id,
          version,
          center,
          statement,
          asset,
          approve_plan,
        } => packages::historical_adoption::adopt(
          paths,
          &packages::catalog_index::historical::load(
            paths,
            &center,
            &id,
            &version,
            statement.as_deref(),
          )?,
          asset.as_deref(),
          approve_plan.as_deref(),
        )?,
        PackageIdentityCommand::HistoricalEvidence { uuid, version } => {
          let package = packages::identity_store::verify(paths, &uuid, &version)?;
          packages::catalog_index::historical::stored_handoff(&package)?
        }
        PackageIdentityCommand::Remove { uuid, version } => {
          packages::identity_store::remove(paths, &uuid, &version)?;
          json!({"uuid": uuid, "version": version, "removed": true})
        }
      };
      println!("{}", serde_json::to_string_pretty(&result)?);
    }
    PackageCommand::Dep {
      command:
        PackageDependencyCommand::Add {
          id,
          version,
          center,
          source,
        },
    } => {
      let index = packages::catalog_index::for_install(paths, &center)?;
      let dependency = index.resolve_dependency(&id, &version)?;
      authoring::add_dependency(&source, &dependency, &index)?;
      println!("{}", serde_json::to_string_pretty(&dependency)?);
    }
    PackageCommand::Sources { command } => {
      use packages::catalog_index;
      let data = match command {
        PackageSourceCommand::List => catalog_index::list_sources(paths)?,
        PackageSourceCommand::Add {
          id,
          url,
          public_key,
          namespaces,
          mirror,
          rotation_proof_file,
          index_schema,
          refresh_interval_seconds,
          disabled,
        } => catalog_index::add_source(
          paths,
          catalog_index::SourceInput {
            id,
            url,
            public_key,
            namespaces,
            mirror,
            rotation_proof_file,
            index_schema,
            enabled: !disabled,
            refresh_interval_seconds,
          },
        )?,
        PackageSourceCommand::Remove { id } => catalog_index::remove_source(paths, &id)?,
      };
      println!("{}", serde_json::to_string_pretty(&data)?);
    }
    PackageCommand::Index { command } => {
      let data = match command {
        PackageIndexCommand::Update { source, via } => match (source, via) {
          (Some(source), Some(mirror)) => {
            packages::catalog_index::refresh_via(paths, &source, &mirror)?
          }
          (Some(source), None) => packages::catalog_index::refresh(paths, &source)?,
          (None, None) => {
            let result = packages::catalog_index::refresh_all(paths)?;
            println!("{}", serde_json::to_string_pretty(&result)?);
            ensure!(
              !result.failed(),
              "at least one Package Center refresh failed"
            );
            return Ok(());
          }
          (None, Some(_)) => bail!("--via requires an explicit Package Center source"),
        },
        PackageIndexCommand::Import { source, file } => {
          packages::catalog_index::import(paths, &source, &file)?
        }
        PackageIndexCommand::List { source } => packages::catalog_index::list(paths, &source)?,
        PackageIndexCommand::Search {
          source,
          query,
          offset,
          limit,
          owner,
          contribution,
          compatible_only,
        } => packages::catalog_index::search(
          paths,
          &source,
          &query,
          offset,
          limit,
          &packages::catalog_index::CatalogFilters {
            owner,
            contribution,
            compatible_only,
          },
        )?,
        PackageIndexCommand::Lineage {
          source,
          id,
          version,
        } => packages::catalog_index::inspect_lineage(paths, &source, &id, &version)?,
        PackageIndexCommand::HistoricalProof {
          source,
          id,
          version,
          statement,
          handoff,
        } => {
          let proof = packages::catalog_index::historical::load(
            paths,
            &source,
            &id,
            &version,
            statement.as_deref(),
          )?;
          if handoff {
            proof.handoff()?
          } else {
            println!("{}", std::str::from_utf8(proof.envelope_bytes())?);
            return Ok(());
          }
        }
        PackageIndexCommand::Transfer {
          source,
          uuid,
          revision,
          statement,
        } => packages::catalog_index::inspect_transfer(
          paths,
          &source,
          &uuid,
          revision,
          statement.as_deref(),
        )?,
        PackageIndexCommand::OriginProof {
          source,
          uuid,
          sequence,
        } => packages::catalog_index::export_origin_proof(paths, &source, &uuid, sequence)?,
        PackageIndexCommand::Info {
          source,
          id,
          version,
        } => packages::catalog_index::inspect(paths, &source, &id, &version)?
          .context("package release not found in cached index")?,
      };
      println!("{}", serde_json::to_string_pretty(&data)?);
    }
    PackageCommand::AddPath {
      path,
      id,
      allow_source_build,
      rebind_from,
      approve_plan,
    } => {
      if let Some(id) = &id {
        packages::validate_identity(id, "source")?;
      }
      let source = fs::canonicalize(&path)
        .with_context(|| format!("locate package checkout {}", path.display()))?;
      install_package(
        paths,
        deployment,
        InstallArgs {
          id,
          source: Some(source),
          rebind_from,
          version: "source".into(),
          allow_source_build,
          approve_plan,
          ..InstallArgs::default()
        },
        None,
      )?;
    }
    PackageCommand::Check {
      source,
      version,
      output,
      graph,
      package_config,
      center,
    } => {
      let result = packages::check_source(
        paths,
        &source,
        &version,
        &output,
        &graph,
        package_config.as_deref(),
        center.as_deref(),
      )?;
      println!("{}", serde_json::to_string_pretty(&result)?);
      ensure!(
        result["qualified"] == true,
        "package check requires a passing managed Apply, readiness, interface, logs, and Stop replay before release"
      );
    }
    PackageCommand::Release { checked } => packages::release_checked(paths, &checked)?,
    PackageCommand::Search {
      query,
      offset,
      limit,
    } => println!(
      "{}",
      serde_json::to_string_pretty(&packages::catalog::search(&query, offset, limit)?)?
    ),
    PackageCommand::Info { id, version } => println!(
      "{}",
      serde_json::to_string_pretty(&packages::catalog_release(&id, &version)?)?
    ),
    PackageCommand::BindLineage {
      graph,
      revision,
      uuid_store,
      center,
      from_draft,
      draft_revision,
    } => {
      debug_assert_eq!(uuid_store, center.is_some());
      bind_graph_lineage(
        paths,
        &graph,
        revision.as_deref(),
        center.as_deref(),
        from_draft.as_deref(),
        draft_revision.as_deref(),
      )?;
    }
    PackageCommand::RebuildSources => packages::sync::refresh_source_slots(paths)?,
    PackageCommand::Requirements { graph } => save_graph_requirements(paths, &graph)?,
    PackageCommand::Select { pins, clear: _ } => {
      let pins = pins
        .iter()
        .map(|pin| {
          let (id, version) = package_pin(pin)?;
          packages::validate_identity(id, version)?;
          Ok(packages::PackagePin {
            id: id.into(),
            version: version.into(),
            path: String::new(),
          })
        })
        .collect::<Result<Vec<_>>>()?;
      crate::domain::profiles::select_installed(paths, pins)?;
    }
    PackageCommand::Sync {
      graph,
      approve_download,
      approve_plan,
    } => {
      let file = graph.unwrap_or_else(|| paths.node_graph_path(deployment));
      sync_graph_packages(
        paths,
        deployment,
        &file,
        &approve_download,
        approve_plan.as_deref(),
      )?;
    }
    PackageCommand::Update { signed } => {
      if signed {
        println!(
          "{}",
          serde_json::to_string_pretty(&packages::updates::signed(paths)?)?
        );
        return Ok(());
      }
      let snapshot = packages::updates::refresh(paths)?;
      if snapshot.rows.is_empty() {
        println!("no installed packages eligible for live catalog updates");
      }
      for row in snapshot.rows {
        if let Some(version) = row.update_version {
          println!(
            "{}: {} available (installed: {})",
            row.id,
            version,
            row.installed_versions.join(", ")
          );
        } else if let Some(error) = row.error {
          println!("{}: {error}", row.id);
        } else {
          println!(
            "{}: up to date (installed: {})",
            row.id,
            row.installed_versions.join(", ")
          );
        }
      }
    }
    PackageCommand::Upgrade {
      id,
      approve_download,
    } => {
      ensure!(
        id.is_some() || approve_download.is_none(),
        "--approve-download requires one package ID"
      );
      let selected = packages::updates::selected(paths, id.as_deref())?;
      if selected.is_empty() {
        println!("no catalog upgrades in the local update list");
      }
      for row in selected {
        let version = row
          .update_version
          .context("selected update lacks version")?;
        let release = packages::catalog_release(&row.id, &version)?;
        ensure!(
          release.id == row.id && release.version == version,
          "catalog release changed; run `isos pkg update` again"
        );
        install_package(
          paths,
          deployment,
          InstallArgs {
            id: Some(row.id),
            version,
            manifest: None,
            center: None,
            uuid_store: false,
            asset: None,
            source: None,
            offline: false,
            rebind_from: None,
            allow_source_build: false,
            allow_unapproved: false,
            graph: None,
            reinstall: false,
            approve_download: approve_download.iter().cloned().collect(),
            approve_plan: None,
          },
          None,
        )?;
      }
    }
    PackageCommand::Install(args) => install_package(paths, deployment, args, None)?,
    PackageCommand::Configure { pin, service } => {
      configure_package(paths, deployment, &pin, service.as_deref(), None, false)?;
    }
    PackageCommand::Init {
      pin,
      service,
      values,
    } => {
      configure_package(
        paths,
        deployment,
        &pin,
        service.as_deref(),
        values.as_deref(),
        true,
      )?;
    }
    PackageCommand::Config { command } => configuration::run(paths, deployment, command)?,
    PackageCommand::Link {
      id,
      version,
      path,
      manifest,
    } => {
      let installed =
        packages::link_with_manifest(paths, &id, &version, &path, manifest.as_deref())?;
      println!("linked {} {} at {}", id, version, installed.display());
    }
    PackageCommand::List { json } => {
      let receipts = packages::listing(paths)?;
      if json {
        println!("{}", serde_json::to_string_pretty(&receipts)?);
      } else if receipts.is_empty() {
        println!("no installed packages");
      } else {
        for receipt in receipts {
          println!(
            "{:<36} {:<14} {:<24} {}",
            receipt["id"].as_str().unwrap_or("unknown"),
            receipt["version"].as_str().unwrap_or("unknown"),
            receipt["status"].as_str().unwrap_or("unavailable"),
            match receipt["source_kind"].as_str() {
              Some("local_source") => "source",
              Some("local_link") => "link",
              Some("approved_catalog") => "release",
              _ => "local archive",
            }
          );
        }
      }
    }
    PackageCommand::Graphs { id, version } => {
      println!(
        "{}",
        serde_json::to_string_pretty(&packages::graphs::list(paths, &id, &version)?)?
      );
    }
    PackageCommand::InstallGraph {
      id,
      version,
      graph_id,
      name,
      approve_plan,
    } => {
      let bytes = packages::graphs::read(paths, &id, &version, &graph_id)?;
      let graph = process::normalize_saved_source(std::str::from_utf8(&bytes)?)?;
      let destination = paths
        .config
        .join("graph-pool")
        .join(format!("{name}.nodes.json"));
      process::validate_deployment_name(&name)?;
      ensure!(
        !destination.exists(),
        "graph already exists: {}",
        destination.display()
      );
      prepare_graph_packages(paths, &graph, &[], approve_plan.as_deref(), false)?;
      let path = packages::graphs::import(paths, &name, &bytes)?;
      crate::domain::profiles::commit(paths, &graph)?;
      println!(
        "installed graph {}; validate and Apply it before Run",
        path.display()
      );
    }
    PackageCommand::NodeSets => println!(
      "{}",
      serde_json::to_string_pretty(&node_sets::list(paths)?)?
    ),
    PackageCommand::PreviewSet {
      id,
      version,
      set_id,
      graph,
      values,
    } => {
      let graph = process::normalize_saved_source(&fs::read_to_string(graph)?)?;
      let values = values
        .map(
          |file| -> Result<std::collections::BTreeMap<String, String>> {
            Ok(serde_json::from_slice(&fs::read(file)?)?)
          },
        )
        .transpose()?
        .unwrap_or_default();
      let mut preview = node_sets::compose(paths, &id, &version, &set_id, &graph, &values)?;
      process::validate_value(paths, &preview["graph"])?;
      preview["graph"] = crate::domain::graph::graph_contract::to_flat(&preview["graph"])?;
      println!("{}", serde_json::to_string_pretty(&preview)?);
    }
    PackageCommand::Verify { manifest, asset } => {
      let release = packages::read_manifest(&manifest)?;
      let selected = release.select_asset(&release::Platform::current())?;
      release::verify_file(selected, &asset)?;
      println!(
        "verified {} {} for this platform",
        release.id, release.version
      );
    }
    PackageCommand::Remove { id, version } => {
      packages::remove(paths, &id, &version)?;
      println!("removed {id} {version}");
    }
  }
  Ok(())
}

#[cfg(test)]
mod package_update_cli_tests {
  use super::*;

  #[test]
  fn package_upgrade_rejects_unscoped_script_approval() {
    let home = tempfile::tempdir().unwrap();
    let paths = config::Paths {
      config: home.path().join("config"),
      data: home.path().join("data"),
      runtime: home.path().join("run"),
      qualification_projection: None,
    };
    let error = run(
      &paths,
      "default",
      PackageCommand::Upgrade {
        id: None,
        approve_download: Some("digest".to_owned()),
      },
    )
    .unwrap_err();
    assert!(error.to_string().contains("requires one package ID"));
  }
}
