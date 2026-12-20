//! Admission and atomic publication for the current graph.

use crate::{
  app::config::{self, Paths},
  runtime::owners::core_setup,
  domain::graph::edge_admission,
  domain::graph::graph_contract::{self, Diagnostic},
  runtime::lock,
  domain::packages,
  runtime::process,
};
use serde_json::{Value, json};
use std::{
  collections::BTreeMap,
  fs,
  io::Read,
  os::unix::fs::{MetadataExt, OpenOptionsExt},
  path::PathBuf,
};

pub struct Proposal {
  pub graph: Value,
  pub bytes: Vec<u8>,
  pub revision: String,
  pub warnings: Vec<Diagnostic>,
}

pub struct Prepared {
  pub files: Vec<(PathBuf, Vec<u8>)>,
  pub warnings: Vec<Diagnostic>,
}

#[derive(Debug)]
pub enum ApplyError {
  NotFound,
  Conflict(String),
  Diagnostic(Diagnostic),
  Generated(crate::domain::graph::generated::Diagnostic),
  Filesystem(anyhow::Error),
  OutcomeUncertain,
}

impl std::fmt::Display for ApplyError {
  fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      Self::NotFound => write!(formatter, "graph pool file is missing"),
      Self::Conflict(message) => write!(formatter, "{message}"),
      Self::Diagnostic(diagnostic) => write!(formatter, "{diagnostic}"),
      Self::Generated(diagnostic) => write!(formatter, "{diagnostic}"),
      Self::Filesystem(error) => write!(formatter, "{error:#}"),
      Self::OutcomeUncertain => write!(
        formatter,
        "generated_commit_uncertain: Reread the saved graph and selected generation"
      ),
    }
  }
}

impl std::error::Error for ApplyError {}

fn generated_error(error: anyhow::Error) -> ApplyError {
  if let Some(diagnostic) = error.downcast_ref::<crate::domain::graph::generated::Diagnostic>() {
    return ApplyError::Generated(diagnostic.clone());
  }
  ApplyError::Filesystem(error)
}

#[cfg(test)]
static FAIL_GRAPH_PARENT_SYNC_FOR: std::sync::OnceLock<
  std::sync::Mutex<Option<std::path::PathBuf>>,
> = std::sync::OnceLock::new();

pub(super) fn sync_graph_parent(path: &std::path::Path) -> Result<(), ApplyError> {
  #[cfg(test)]
  {
    let mut pending = FAIL_GRAPH_PARENT_SYNC_FOR
      .get_or_init(|| std::sync::Mutex::new(None))
      .lock()
      .unwrap();
    if pending.as_deref() == Some(path) {
      *pending = None;
      return Err(ApplyError::OutcomeUncertain);
    }
  }
  #[cfg(debug_assertions)]
  if crate::domain::graph::generated::test_fail_parent_sync(path, "graph") {
    return Err(ApplyError::OutcomeUncertain);
  }
  fs::File::open(path.parent().unwrap())
    .and_then(|file| file.sync_all())
    .map_err(|_| ApplyError::OutcomeUncertain)
}

fn diagnostic(
  path: impl Into<String>,
  code: &'static str,
  message: impl Into<String>,
) -> Diagnostic {
  Diagnostic {
    path: path.into(),
    code,
    message: message.into(),
    context: BTreeMap::new(),
  }
}

pub(crate) fn package_diagnostic(error: &anyhow::Error) -> Diagnostic {
  if let Some(failure) = error
    .chain()
    .find_map(|cause| cause.downcast_ref::<packages::PackageFailure>())
  {
    let mut context = BTreeMap::new();
    context.insert("id".into(), Value::String(failure.id.clone()));
    context.insert("version".into(), Value::String(failure.version.clone()));
    context.insert("stage".into(), Value::String(failure.stage.into()));
    return Diagnostic {
      path: failure.path.clone(),
      code: failure.code,
      message: failure.to_string(),
      context,
    };
  }
  let message = error.to_string();
  let path = message
    .split(" at ")
    .nth(1)
    .filter(|path| path.starts_with('/'))
    .unwrap_or("/");
  diagnostic(
    path,
    "package_invalid_manifest",
    "Repair the incomplete or invalid package pin",
  )
}

fn package_or_owner_diagnostic(error: &anyhow::Error, owner_path: &str) -> Diagnostic {
  if error
    .chain()
    .any(|cause| cause.downcast_ref::<packages::PackageFailure>().is_some())
  {
    package_diagnostic(error)
  } else {
    diagnostic(owner_path, "owner_reader_unavailable", error.to_string())
  }
}

fn owner_reply_diagnostic(reply: &Value, instance: Option<&str>, fallback: &str) -> Diagnostic {
  let issue = reply["diagnostics"]
    .as_array()
    .and_then(|items| items.first());
  let message = issue
    .and_then(|issue| issue["message"].as_str())
    .filter(|message| message.len() <= 512 && !message.chars().any(char::is_control))
    .unwrap_or("Owner rejected the proposed configuration");
  let pointer = issue
    .and_then(|issue| issue["path"].as_str())
    .filter(|path| {
      path.starts_with('/') && path.len() <= 256 && !path.chars().any(char::is_control)
    })
    .map(graph_contract::saved_pointer)
    .unwrap_or_else(|| fallback.to_owned());
  let path = match (instance, pointer.strip_prefix("/nodes/eos~1")) {
    (Some(instance), Some(suffix)) => format!(
      "/nodes/eos~1{}~1{suffix}",
      graph_contract::pointer_segment(instance)
    ),
    _ => pointer,
  };
  let mut diagnostic = diagnostic(path, "owner_rejected", message);
  if let Some(code) = issue
    .and_then(|issue| issue["code"].as_str())
    .filter(|code| {
      code.len() <= 96
        && code
          .bytes()
          .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    })
  {
    diagnostic.context.insert("owner_code".into(), json!(code));
  }
  diagnostic
}

fn edge_diagnostic(edge: edge_admission::Diagnostic) -> Diagnostic {
  let mut context = BTreeMap::new();
  for (key, value) in [
    ("source", edge.source),
    ("target", edge.target),
    ("input", edge.input),
    ("source_data_type", edge.source_data_type),
    ("target_data_type", edge.target_data_type),
  ] {
    if let Some(value) = value {
      context.insert(key.into(), json!(value));
    }
  }
  Diagnostic {
    path: edge.path,
    code: edge.code,
    message: edge.message,
    context,
  }
}

#[cfg(test)]
fn core_of(path: &str) -> Option<&str> {
  if path.starts_with("cores/") {
    path.split('/').nth(1)
  } else {
    path.split('/').next()
  }
}

#[cfg(test)]
pub fn cross_core_diagnostic(graph: &Value) -> Option<Diagnostic> {
  let cores = graph["cores"].as_object()?;
  for (core_id, core) in cores {
    for (layer_id, layer) in core["layers"].as_object()? {
      for (group_id, group) in layer["groups"].as_object()? {
        for (node_id, node) in group["nodes"].as_object()? {
          let base = format!(
            "/cores/{}/layers/{}/groups/{}/nodes/{}",
            graph_contract::pointer_segment(core_id),
            graph_contract::pointer_segment(layer_id),
            graph_contract::pointer_segment(group_id),
            graph_contract::pointer_segment(node_id)
          );
          if let Some(references) = node["references"].as_array() {
            for (index, value) in references.iter().enumerate() {
              if value
                .as_str()
                .and_then(core_of)
                .is_some_and(|source| source != core_id)
              {
                return Some(diagnostic(
                  format!("{base}/references/{index}"),
                  "cross_core_link_unavailable",
                  "cross-core references require G06 admission",
                ));
              }
            }
          }
          if let Some(dependencies) = node
            .pointer("/settings/depends_on")
            .and_then(Value::as_array)
          {
            for (index, value) in dependencies.iter().enumerate() {
              if value
                .as_str()
                .and_then(core_of)
                .is_some_and(|source| source != core_id)
              {
                return Some(diagnostic(
                  format!("{base}/settings/depends_on/{index}"),
                  "cross_core_link_unavailable",
                  "cross-core process dependencies require G06 admission",
                ));
              }
            }
          }
          // Input edges are admitted by edge_admission against the exact
          // registered port and trusted owner bridge catalog.
        }
      }
    }
  }
  None
}

#[cfg(test)]
fn eos_presence_diagnostic(graph: &Value) -> Option<Diagnostic> {
  let present = graph
    .pointer("/cores/isos/layers")
    .and_then(Value::as_object)
    .is_some_and(|layers| layers.keys().any(|id| id.starts_with("eos_")));
  (!present).then(|| {
    diagnostic(
      "/cores/isos/layers/eos_dispatcher",
      "owner_reader_unavailable",
      "deployment requires EOS-owned layers",
    )
  })
}

fn package_checker_warnings(
  verified: &[packages::VerifiedPackage],
) -> Result<Vec<Diagnostic>, Diagnostic> {
  let mut warnings = Vec::new();
  for package in verified {
    let has_checker = packages::package_config::checker_declared(package)
      .map_err(|error| package_or_owner_diagnostic(&error, "/packages"))?;
    if !has_checker {
      warnings.push(diagnostic(
        format!(
          "/packages/{}",
          graph_contract::pointer_segment(&package.release.id)
        ),
        "package_checker_not_declared",
        format!(
          "{}@{} has no package initialization checker",
          package.release.id, package.release.version
        ),
      ));
    }
  }
  Ok(warnings)
}

pub fn prepare(paths: &Paths, name: &str, proposal: &Proposal) -> Result<Prepared, Diagnostic> {
  super::eos_topology::check_supported(&proposal.graph)?;
  super::requirements::check_isos(&proposal.graph, env!("CARGO_PKG_VERSION")).map_err(|error| {
    diagnostic(
      "/requirements",
      "incompatible_graph_requirements",
      error.to_string(),
    )
  })?;
  if proposal.graph["version"] == super::multi_eos::MULTI_VERSION {
    let saved = super::multi_eos::to_multi_flat(&proposal.graph)?;
    let resolved = packages::verify_deployment_packages(paths, name, &proposal.graph)
      .map_err(|error| package_diagnostic(&error))?;
    let verified_packages = &resolved;
    check_service_dependencies(&proposal.graph, verified_packages)?;
    super::hardware_bindings::verify(&saved, verified_packages)?;
    let catalog = process::catalog::catalog_for_graph_with_verified_packages(
      paths,
      &proposal.graph,
      verified_packages,
    )
    .map_err(|error| package_or_owner_diagnostic(&error, "/nodes"))?;
    // Owner validation handles EI and EOS. IsOS must also check disconnected
    // nodes because edge admission only resolves the types used by edges.
    for (path, node) in saved["nodes"].as_object().into_iter().flatten() {
      let definition = graph_contract::type_for_node(&catalog, node);
      crate::domain::registry::node_schema::validate_private_node(node, definition).map_err(
        |error| {
          diagnostic(
            format!("/nodes/{}/settings", graph_contract::pointer_segment(path)),
            "invalid_node_settings",
            error.to_string(),
          )
        },
      )?;
      if path.starts_with("isos/") && definition.is_none() {
        return Err(diagnostic(
          format!("/nodes/{}/node_type", graph_contract::pointer_segment(path)),
          "unsupported_node_type",
          "IsOS node type has no exact catalog entry",
        ));
      }
    }
    std::thread::scope(|scope| -> Result<(), Diagnostic> {
      let eos = scope.spawn(|| {
        for (id, _) in proposal.graph["eos_instances"]
          .as_object()
          .into_iter()
          .flatten()
        {
          let path = format!("/eos_instances/{id}");
          let reply = core_setup::call_instance(
            paths,
            name,
            id,
            "validate",
            &proposal.graph,
            &proposal.revision,
            verified_packages,
          )
          .map_err(|error| package_or_owner_diagnostic(&error, &path))?;
          if reply["ok"] != true {
            return Err(owner_reply_diagnostic(&reply, Some(id), &path));
          }
        }
        Ok(())
      });
      let ei =
        crate::domain::graph::graph_contract::ei_owner_selected(&proposal.graph).then(|| {
          scope.spawn(|| {
            let reply = core_setup::call_multi_ei_with_verified_packages(
              paths,
              name,
              "validate",
              &proposal.graph,
              &proposal.revision,
              verified_packages,
            )
            .map_err(|error| package_or_owner_diagnostic(&error, "/cores/ei"))?;
            if reply["ok"] != true {
              return Err(owner_reply_diagnostic(&reply, None, "/cores/ei"));
            }
            Ok(())
          })
        });
      eos.join().expect("EOS admission worker panicked")?;
      if let Some(ei) = ei {
        ei.join().expect("EI admission worker panicked")?;
      }
      Ok(())
    })?;
    let edges = super::multi_eos::admit_multi_edges(&saved, &catalog)?;
    super::vision_bindings::bindings(&proposal.graph, &catalog, &edges).map_err(|message| {
      diagnostic(
        "/cores/isos/layers/ui/groups/monitor",
        "vision_binding_invalid",
        message,
      )
    })?;
    let files = core_setup::render_graph(
      paths,
      name,
      &proposal.graph,
      &proposal.revision,
      verified_packages,
    )
    .map_err(|error| package_or_owner_diagnostic(&error, "/eos_instances"))?;
    return Ok(Prepared {
      files,
      warnings: package_checker_warnings(verified_packages)?,
    });
  }
  if proposal.graph["version"] == "0.2.1"
    && proposal.graph["cores"].get("ei").is_some()
    && proposal.graph["cores"].get("eos").is_some()
  {
    if let Some(other) = proposal.graph["cores"].as_object().and_then(|cores| {
      cores
        .keys()
        .find(|id| !matches!(id.as_str(), "isos" | "ei" | "eos"))
    }) {
      return Err(diagnostic(
        format!("/cores/{other}"),
        "unsupported_core",
        "graph permits only isos, ei, and eos cores",
      ));
    }
    let resolved = packages::verify_deployment_packages(paths, name, &proposal.graph)
      .map_err(|error| package_diagnostic(&error))?;
    let verified_packages = &resolved;
    check_service_dependencies(&proposal.graph, verified_packages)?;
    for graph_instance in graph_contract::instances(&proposal.graph) {
      if graph_instance.path.starts_with("eos/") {
        let node = graph_instance.node;
        let (Some(id), Some(version), Some(instance)) = (
          node["package"]["id"].as_str(),
          node["package"]["version"].as_str(),
          node["adapter"]["settings"]["service_instance"].as_str(),
        ) else {
          continue;
        };
        if let Some(service) = verified_packages
          .iter()
          .find(|package| package.release.id == id && package.release.version == version)
          .and_then(|package| package.release.node_contributions.as_ref())
          .and_then(|contributions| {
            contributions
              .runtime_services
              .iter()
              .find(|service| service.config_service_type == instance)
          })
        {
          service
            .check_selected_node_settings(node)
            .map_err(|error| {
              diagnostic(
                format!("{}/settings", graph_instance.pointer),
                "required_node_setting_missing",
                error.to_string(),
              )
            })?;
        }
      }
    }
    for instance in graph_contract::instances(&proposal.graph) {
      let node = instance.node;
      if node["node_type"] != "eos.hardware.camera.device@v0.2" {
        continue;
      }
      let (Some(id), Some(version)) = (
        node["package"]["id"].as_str(),
        node["package"]["version"].as_str(),
      ) else {
        continue;
      };
      let Some(package) = verified_packages
        .iter()
        .find(|package| package.release.id == id && package.release.version == version)
      else {
        continue;
      };
      if !packages::has_camera_sources(package, "eos.hardware.camera.device@v0.2") {
        continue;
      }
      let (Some(service), Some(device)) = (
        node["adapter"]["settings"]["service_instance"].as_str(),
        node["adapter"]["settings"]["device_id"].as_str(),
      ) else {
        return Err(diagnostic(
          instance.pointer,
          "camera_source_missing",
          "select a package camera service and source",
        ));
      };
      let declared = packages::camera_source_declared(
        package,
        "eos.hardware.camera.device@v0.2",
        service,
        device,
      );
      if !declared {
        return Err(diagnostic(
          instance.pointer,
          "camera_source_unavailable",
          "camera source is absent from the verified package service",
        ));
      }
    }
    let catalog = process::catalog::catalog_for_graph_with_verified_packages(
      paths,
      &proposal.graph,
      verified_packages,
    )
    .map_err(|error| package_or_owner_diagnostic(&error, "/cores"))?;
    if let Some(problem) = graph_contract::admission_diagnostic(&proposal.graph, Some(&catalog)) {
      return Err(problem);
    }
    let edges =
      edge_admission::admit(&proposal.graph, &catalog).map_err(|error| edge_diagnostic(*error))?;
    let mut warnings: Vec<_> = edge_admission::missing_input_warnings(&proposal.graph, &catalog)
      .into_iter()
      .map(edge_diagnostic)
      .collect();
    warnings.extend(package_checker_warnings(verified_packages)?);
    super::vision_bindings::bindings(&proposal.graph, &catalog, &edges).map_err(|message| {
      diagnostic(
        "/cores/isos/layers/ui/groups/monitor",
        "vision_path_invalid",
        message,
      )
    })?;
    for role in ["eos", "ei"] {
      let reply = core_setup::call_with_verified_packages(
        paths,
        name,
        role,
        "validate",
        &proposal.graph,
        &proposal.revision,
        verified_packages,
      )
      .map_err(|error| package_or_owner_diagnostic(&error, &format!("/cores/{role}")))?;
      if reply["ok"] != true {
        return Err(diagnostic(
          format!("/cores/{role}"),
          "owner_rejected",
          format!(
            "{role} rejected its graph projection: {}",
            reply["diagnostics"]
          ),
        ));
      }
    }
    let files = core_setup::render_graph(
      paths,
      name,
      &proposal.graph,
      &proposal.revision,
      verified_packages,
    )
    .map_err(|error| package_or_owner_diagnostic(&error, "/cores"))?;
    return Ok(Prepared { files, warnings });
  }
  Err(
    graph_contract::admission_diagnostic(&proposal.graph, None).unwrap_or_else(|| {
      diagnostic(
        "/cores",
        "unsupported_graph",
        "Apply accepts only the three-core health graph",
      )
    }),
  )
}

pub(crate) fn check_service_dependencies(
  graph: &Value,
  packages: &[packages::VerifiedPackage],
) -> Result<(), Diagnostic> {
  if !packages.iter().any(|package| {
    package
      .release
      .node_contributions
      .as_ref()
      .is_some_and(|contributions| {
        contributions
          .runtime_services
          .iter()
          .any(|service| !service.dependencies().is_empty())
      })
  }) {
    return Ok(());
  }
  let validate = |projection: &Value, pointer: &str| {
    crate::domain::launch::services::plan(projection, packages)
      .map(|_| ())
      .map_err(|error| {
        diagnostic(
          pointer,
          "package_service_dependency_invalid",
          error.to_string(),
        )
      })
  };
  if graph["version"] == super::multi_eos::MULTI_VERSION {
    for (id, _) in graph["eos_instances"].as_object().into_iter().flatten() {
      let projection = super::multi_eos::eos_service_projection(graph, id)?;
      validate(&projection, &format!("/eos_instances/{id}"))?;
    }
    Ok(())
  } else {
    validate(graph, "/cores/eos")
  }
}

pub fn public_diagnostic(diagnostic: &Diagnostic) -> Value {
  if diagnostic.code.starts_with("skill_") {
    return json!({
        "code": diagnostic.code,
        "path": graph_contract::saved_pointer(&diagnostic.path),
        "message": diagnostic.message,
        "stage": diagnostic.context.get("stage").and_then(Value::as_str).unwrap_or("graph")
    });
  }
  let mut value = json!(diagnostic);
  value["path"] = json!(graph_contract::saved_pointer(&diagnostic.path));
  value
}

fn check_digest(value: &str) -> Result<(), ApplyError> {
  if value.len() != 64
    || !value
      .bytes()
      .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
  {
    return Err(ApplyError::Diagnostic(diagnostic(
      "/revision",
      "invalid_revision",
      "revision must be a lowercase 64-character SHA-256 hex digest",
    )));
  }
  Ok(())
}

pub fn apply_new(
  paths: &Paths,
  name: &str,
  graph: Value,
  expected_revision: &str,
) -> Result<Proposal, ApplyError> {
  if !expected_revision.is_empty() {
    check_digest(expected_revision)?;
  }
  if graph["version"] != graph_contract::SAVED_VERSION {
    return Err(ApplyError::Diagnostic(diagnostic(
      "/version",
      "unsupported_graph_version",
      "writer requires saved graph 0.2.2",
    )));
  }
  let bytes = serde_json::to_vec_pretty(&graph)
    .map_err(|error| ApplyError::Diagnostic(diagnostic("/", "invalid_graph", error.to_string())))?;
  let revision = graph_contract::revision(&bytes);
  let internal = graph_contract::to_internal(&graph).map_err(ApplyError::Diagnostic)?;
  let mut proposal = Proposal {
    graph: internal,
    bytes,
    revision,
    warnings: Vec::new(),
  };
  let _lock = lock::Lock::take(paths).map_err(ApplyError::Filesystem)?;
  let path = paths.node_graph_path(name);
  let previous = match fs::read(&path) {
    Ok(bytes) => Some(bytes),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
    Err(error) => return Err(ApplyError::Filesystem(error.into())),
  };
  if previous
    .as_deref()
    .map(graph_contract::revision)
    .as_deref()
    .unwrap_or("")
    != expected_revision
  {
    return Err(ApplyError::Conflict(
      "node graph revision changed; reload before applying".into(),
    ));
  }
  let _store_lock =
    crate::domain::profiles::StoreLock::take(paths).map_err(ApplyError::Filesystem)?;
  // The expected revision fences replacement of an obsolete saved graph.
  // Only the proposed graph is admitted against the current contract.
  let prepared = prepare(paths, name, &proposal).map_err(ApplyError::Diagnostic)?;
  proposal.warnings = prepared.warnings.clone();
  if let Some(previous) = &previous
    && let Ok(saved) = graph_contract::parse(previous)
    && serde_json::from_slice::<Value>(previous)
      .is_ok_and(|raw| raw["version"] == graph_contract::SAVED_VERSION)
    && saved.value == proposal.graph
  {
    core_setup::write_revisioned(paths, name, &saved.value, &saved.revision, prepared.files)
      .map_err(generated_error)?;
    return Ok(Proposal {
      revision: saved.revision,
      bytes: previous.clone(),
      ..proposal
    });
  }
  core_setup::write_revisioned(
    paths,
    name,
    &proposal.graph,
    &proposal.revision,
    prepared.files,
  )
  .map_err(generated_error)?;
  config::atomic_write(&path, &proposal.bytes).map_err(ApplyError::Filesystem)?;
  sync_graph_parent(&path)?;
  Ok(proposal)
}

/// Read a single bounded regular file from the graph pool.
pub(crate) fn read_pool(paths: &Paths, pool_name: &str) -> Result<Vec<u8>, ApplyError> {
  process::validate_deployment_name(pool_name).map_err(ApplyError::Filesystem)?;
  let path = paths.graph_pool_path(pool_name);
  let directory =
    fs::symlink_metadata(path.parent().expect("pool file has parent")).map_err(|error| {
      if error.kind() == std::io::ErrorKind::NotFound {
        ApplyError::NotFound
      } else {
        ApplyError::Filesystem(error.into())
      }
    })?;
  if !directory.file_type().is_dir() {
    return Err(ApplyError::Filesystem(anyhow::anyhow!(
      "unsafe graph pool directory"
    )));
  }
  let file = fs::OpenOptions::new()
    .read(true)
    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
    .open(&path)
    .map_err(|error| {
      if error.kind() == std::io::ErrorKind::NotFound {
        ApplyError::NotFound
      } else {
        ApplyError::Filesystem(error.into())
      }
    })?;
  let metadata = file
    .metadata()
    .map_err(|error| ApplyError::Filesystem(error.into()))?;
  if !metadata.is_file() || metadata.nlink() != 1 {
    return Err(ApplyError::Filesystem(anyhow::anyhow!(
      "unsafe graph pool file"
    )));
  }
  let mut bytes = Vec::new();
  file
    .take(graph_contract::MAX_GRAPH_BYTES as u64 + 1)
    .read_to_end(&mut bytes)
    .map_err(|error| ApplyError::Filesystem(error.into()))?;
  Ok(bytes)
}

/// Read the saved-file representation admitted by revision-checked Apply.
pub fn pool_proposal(
  paths: &Paths,
  pool_name: &str,
  expected_revision: Option<&str>,
) -> Result<Proposal, ApplyError> {
  let bytes = read_pool(paths, pool_name)?;
  let revision = graph_contract::revision(&bytes);
  if expected_revision.is_some_and(|expected| expected != revision) {
    return Err(ApplyError::Conflict(
      "graph pool revision changed; reload before applying".into(),
    ));
  }
  let raw: Value =
    serde_json::from_slice(&bytes).map_err(|error| ApplyError::Filesystem(error.into()))?;
  let graph = graph_contract::to_saved_internal(&raw).map_err(ApplyError::Diagnostic)?;
  Ok(Proposal {
    graph,
    bytes,
    revision,
    warnings: Vec::new(),
  })
}

/// Validate and publish one submitted graph against the editor's saved revision.
pub(crate) fn apply_draft(
  paths: &Paths,
  deployment: &str,
  pool_name: &str,
  expected_revision: &str,
  mut draft: Value,
) -> Result<Proposal, ApplyError> {
  if !expected_revision.is_empty() {
    check_digest(expected_revision)?;
  }
  process::validate_deployment_name(pool_name).map_err(ApplyError::Filesystem)?;
  let _lock = lock::Lock::take(paths).map_err(ApplyError::Filesystem)?;
  let previous = match read_pool(paths, pool_name) {
    Ok(bytes) => Some(bytes),
    Err(ApplyError::NotFound) => None,
    Err(error) => return Err(error),
  };
  if previous.is_none() {
    let count = fs::read_dir(paths.config.join("graph-pool"))
      .ok()
      .into_iter()
      .flatten()
      .filter_map(Result::ok)
      .filter(|entry| entry.file_name().to_string_lossy().ends_with(".nodes.json"))
      .count();
    if count >= 128 {
      return Err(ApplyError::Diagnostic(diagnostic(
        "/pool_name",
        "graph_pool_full",
        "graph pool is full",
      )));
    }
  }
  if previous
    .as_deref()
    .map(graph_contract::revision)
    .as_deref()
    .unwrap_or("")
    != expected_revision
  {
    return Err(ApplyError::Conflict(
      "graph pool revision changed; reload before applying".into(),
    ));
  }
  if graph_contract::is_saved(&draft) {
    super::requirements::refresh(&mut draft).map_err(|error| {
      ApplyError::Diagnostic(diagnostic(
        "/requirements",
        "invalid_requirements",
        error.to_string(),
      ))
    })?;
    super::hardware_bindings::complete_saved_draft(&mut draft).map_err(ApplyError::Diagnostic)?;
  }
  let graph = graph_contract::to_saved_internal(&draft).map_err(ApplyError::Diagnostic)?;
  let bytes = match previous {
    Some(bytes) if serde_json::from_slice::<Value>(&bytes).is_ok_and(|saved| saved == draft) => {
      bytes
    }
    _ => serde_json::to_vec_pretty(&draft).map_err(|error| ApplyError::Filesystem(error.into()))?,
  };
  if bytes.len() as u64 > graph_contract::MAX_GRAPH_BYTES as u64 {
    return Err(ApplyError::Diagnostic(diagnostic(
      "/",
      "graph_too_large",
      "node graph exceeds 1 MiB",
    )));
  }
  let mut proposal = Proposal {
    graph,
    revision: graph_contract::revision(&bytes),
    bytes,
    warnings: Vec::new(),
  };
  paths
    .preflight_graph_binding(deployment)
    .map_err(ApplyError::Filesystem)?;
  let _store_lock =
    crate::domain::profiles::StoreLock::take(paths).map_err(ApplyError::Filesystem)?;
  let prepared = prepare(paths, deployment, &proposal).map_err(ApplyError::Diagnostic)?;
  proposal.warnings = prepared.warnings;
  core_setup::write_revisioned(
    paths,
    deployment,
    &proposal.graph,
    &proposal.revision,
    prepared.files,
  )
  .map_err(generated_error)?;
  let current = match read_pool(paths, pool_name) {
    Ok(bytes) => graph_contract::revision(&bytes),
    Err(ApplyError::NotFound) => String::new(),
    Err(error) => return Err(error),
  };
  if current != expected_revision {
    return Err(ApplyError::Conflict(
      "graph pool revision changed during Apply; reload before applying".into(),
    ));
  }
  config::atomic_write(&paths.graph_pool_path(pool_name), &proposal.bytes)
    .map_err(ApplyError::Filesystem)?;
  paths
    .bind_graph(deployment, pool_name)
    .map_err(|_| ApplyError::OutcomeUncertain)?;
  Ok(proposal)
}

#[cfg(test)]
fn apply_pool(
  paths: &Paths,
  deployment: &str,
  pool_name: &str,
  expected_revision: &str,
) -> Result<Proposal, ApplyError> {
  let bytes = read_pool(paths, pool_name)?;
  let draft =
    serde_json::from_slice(&bytes).map_err(|error| ApplyError::Filesystem(error.into()))?;
  apply_draft(paths, deployment, pool_name, expected_revision, draft)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn apply_pool_rejects_symlinked_directory() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let elsewhere = temp.path().join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    fs::write(elsewhere.join("demo.nodes.json"), b"{}").unwrap();
    std::os::unix::fs::symlink(&elsewhere, paths.config.join("graph-pool")).unwrap();
    let error = apply_pool(&paths, "default", "demo", &"0".repeat(64))
      .err()
      .unwrap();
    assert!(matches!(error, ApplyError::Filesystem(_)));
  }

  #[test]
  fn apply_pool_rejects_hardlinked_file() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let original = temp.path().join("outside.nodes.json");
    fs::write(&original, b"{}").unwrap();
    fs::create_dir(paths.config.join("graph-pool")).unwrap();
    fs::hard_link(&original, paths.graph_pool_path("demo")).unwrap();
    let error = apply_pool(&paths, "default", "demo", &"0".repeat(64))
      .err()
      .unwrap();
    assert!(matches!(error, ApplyError::Filesystem(_)));
  }

  #[test]
  fn three_core_graph_requires_owner_setup_before_publication() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let graph = crate::domain::graph::starter::test_draft_flat(&paths, "default").unwrap();
    assert_eq!(graph["nodes"].as_object().unwrap().len(), 7);
    let error = apply_new(&paths, "default", graph, "").err().unwrap();
    assert!(matches!(
      error,
      ApplyError::Diagnostic(_) | ApplyError::Generated(_)
    ));
    assert!(!paths.node_graph_path("default").exists());
  }

  #[test]
  fn apply_rejects_multi_eos_topology_before_publication() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let mut graph = crate::domain::graph::starter::test_draft_flat(&paths, "default").unwrap();
    graph["eos_instances"]["secondary"] = graph["eos_instances"]["primary"].clone();
    let error = apply_new(&paths, "default", graph, "").err().unwrap();
    assert!(matches!(
      error,
      ApplyError::Diagnostic(diagnostic)
        if diagnostic.code == super::super::eos_topology::NOT_IMPLEMENTED
    ));
    assert!(!paths.node_graph_path("default").exists());
  }

  #[test]
  fn obsolete_saved_graph_needs_revision_and_valid_replacement() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let old = br#"{"version":"0.1.0","cores":{"eos":{}}}"#;
    config::atomic_write(&paths.node_graph_path("default"), old).unwrap();
    let mut graph = json!({"version":"0.2.2","robot":{"id":"default","name":"New deployment"},"eos_instances":{"primary":{}},"nodes":{}});
    super::super::requirements::refresh(&mut graph).unwrap();
    assert!(matches!(
      apply_new(&paths, "default", graph.clone(), ""),
      Err(ApplyError::Conflict(_))
    ));
    assert_eq!(fs::read(paths.node_graph_path("default")).unwrap(), old);
    let revision = graph_contract::revision(old);
    let error = apply_new(&paths, "default", graph, &revision)
      .err()
      .unwrap();
    assert!(matches!(error, ApplyError::Diagnostic(_)));
    assert_eq!(fs::read(paths.node_graph_path("default")).unwrap(), old);
  }

  #[test]
  fn malformed_saved_graph_is_preserved_when_replacement_is_invalid() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let old = b"{broken graph";
    config::atomic_write(&paths.node_graph_path("default"), old).unwrap();
    let graph = json!({"version":"0.2.1","robot":{"id":"default","name":"New deployment"},"cores":{"isos":{"layers":{}}}});
    let revision = graph_contract::revision(old);
    let error = apply_new(&paths, "default", graph, &revision)
      .err()
      .unwrap();
    assert!(matches!(error, ApplyError::Diagnostic(_)));
    assert_eq!(fs::read(paths.node_graph_path("default")).unwrap(), old);
  }

  /// Test-only staging bridge for the first complete manager replay.
  #[test]
  #[ignore = "requires real EOS and EI owner readers and an explicit isolated home"]
  fn unified_snapshot_fixture_for_supervisor_replay() {
    let source = std::env::var("ISOS_TEST_UNIFIED_GRAPH_PATH").unwrap();
    let home = PathBuf::from(std::env::var("ISOS_TEST_UNIFIED_HOME").unwrap());
    assert!(home.is_absolute());
    let paths = Paths {
      config: home.join("config"),
      data: home.join("data"),
      runtime: home.join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let path = paths.node_graph_path("default");
    assert!(!path.exists(), "test home already has a graph");
    let bytes = fs::read(source).unwrap();
    let graph: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(graph["version"], graph_contract::SAVED_VERSION);
    let revision = graph_contract::revision(&bytes);
    let proposal = Proposal {
      graph,
      bytes,
      revision,
      warnings: Vec::new(),
    };
    let prepared = prepare(&paths, "default", &proposal).unwrap();
    core_setup::write_revisioned(
      &paths,
      "default",
      &proposal.graph,
      &proposal.revision,
      prepared.files,
    )
    .unwrap();
    config::atomic_write(&path, &proposal.bytes).unwrap();
    assert!(sync_graph_parent(&path).is_ok());
    println!("unified test snapshot revision={}", proposal.revision);
  }

  #[test]
  fn unified_prepare_names_missing_eos_owner_layer() {
    let graph = json!({"version":"0.2.1","cores":{"isos":{"layers":{"ei_bridge":{}}}}});
    let diagnostic = eos_presence_diagnostic(&graph).unwrap();
    assert_eq!(diagnostic.code, "owner_reader_unavailable");
    assert_eq!(diagnostic.path, "/cores/isos/layers/eos_dispatcher");
  }

  #[test]
  fn graph_parent_sync_failure_reports_uncertain_after_visible_rename() {
    let temporary = tempfile::tempdir().unwrap();
    let path = temporary.path().join("default.nodes.json");
    let old =
      b"{\"version\":\"0.2.1\",\"robot\":{\"id\":\"old\"},\"cores\":{\"isos\":{\"layers\":{}}}}";
    let new =
      b"{\"version\":\"0.2.1\",\"robot\":{\"id\":\"new\"},\"cores\":{\"isos\":{\"layers\":{}}}}";
    config::atomic_write(&path, old).unwrap();
    config::atomic_write(&path, new).unwrap();
    *FAIL_GRAPH_PARENT_SYNC_FOR
      .get_or_init(|| std::sync::Mutex::new(None))
      .lock()
      .unwrap() = Some(path.clone());
    assert!(matches!(
      sync_graph_parent(&path),
      Err(ApplyError::OutcomeUncertain)
    ));
    let observed = fs::read(&path).unwrap();
    assert!(observed == old || observed == new);
    assert_eq!(observed, new);
    assert_eq!(
      graph_contract::revision(&observed),
      graph_contract::revision(new)
    );
  }

  #[test]
  fn edge_diagnostic_keeps_structured_cli_and_http_context() {
    let graph = json!({"version":"0.2.1","cores":{"eos":{"layers":{"hardware":{"groups":{"camera":{"nodes":{"front":{"id":"front","node_type":"eos.hardware.camera.device@v0.2"}}}}},"perception":{"groups":{"vision":{"nodes":{"preview":{"id":"preview","node_type":"eos.perception.vision.preview@v0.2","inputs":{"frame":{"node":"eos/hardware/camera/front","output":"frame"}}}}}}}}}}});
    let catalog = json!({"types":[
      {"id":"eos.hardware.camera.device@v0.2","core":"eos","layer":"hardware","group":"camera","outputs":[{"name":"frame","data_type":"observation_ref","transport":"in_process"}],"inputs":[]},
      {"id":"eos.perception.vision.preview@v0.2","core":"eos","layer":"perception","group":"vision","inputs":[{"name":"frame","data_type":"camera_frame","transport":"in_process"}],"outputs":[]}
    ],"data_types":[{"id":"observation_ref","version":"1.0","purpose":"Reference","media_type":"application/json","codec":"json_v1","schema":{"type":"object"},"max_payload_bytes":1024},{"id":"camera_frame","version":"1.0","purpose":"Frame","media_type":"application/json","codec":"json_v1","schema":{"type":"object"},"max_payload_bytes":1024}]});
    let error = edge_admission::admit(&graph, &catalog).unwrap_err();
    let diagnostic = edge_diagnostic(*error);
    let value = serde_json::to_value(&diagnostic).unwrap();
    assert_eq!(value["code"], "edge_type_mismatch");
    assert_eq!(value["source"], "eos/hardware/camera/front");
    assert_eq!(value["target"], "eos/perception/vision/preview");
    assert_eq!(value["input"], "frame");
    assert_eq!(value["source_data_type"], "observation_ref");
    assert_eq!(value["target_data_type"], "camera_frame");
    assert_eq!(
      serde_json::from_str::<Value>(&diagnostic.to_string()).unwrap(),
      value
    );
  }

  #[test]
  fn cross_core_input_is_left_to_port_admission() {
    let mut graph = serde_json::json!({
        "cores": {
            "eos": { "layers": { "vision": { "groups": { "camera": {
                "nodes": { "cam": { "inputs": {
                    "frame": { "node": "cores/ei/layers/vision/groups/camera/nodes/source" }
                } } }
            } } } } }
        }
    });
    assert!(cross_core_diagnostic(&graph).is_none());
    graph["cores"]["eos"]["layers"]["vision"]["groups"]["camera"]["nodes"]["cam"]["inputs"]["frame"] = serde_json::json!([
        { "node": "cores/eos/layers/vision/groups/camera/nodes/local" },
        { "node": "cores/ei/layers/vision/groups/camera/nodes/source" }
    ]);
    assert!(cross_core_diagnostic(&graph).is_none());
  }

  #[test]
  fn new_apply_rejects_unowned_core_before_any_write() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let mut graph = crate::domain::graph::starter::test_draft_flat(&paths, "default").unwrap();
    graph["nodes"]["evil/process/component/x"] =
      serde_json::json!({"node_type":"evil.process.component.x@v0.2"});
    let error = apply_new(&paths, "default", graph, "").err().unwrap();
    let ApplyError::Diagnostic(diagnostic) = error else {
      panic!("unexpected error type");
    };
    assert_eq!(diagnostic.path, "/nodes/evil~1process~1component~1x");
    assert_eq!(diagnostic.code, "unsupported_core");
    assert!(!paths.node_graph_path("default").exists());
    assert!(!paths.generated("default").exists());
  }
}
