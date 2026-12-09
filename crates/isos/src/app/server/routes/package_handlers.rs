//! Packages API handlers.
use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PackageConfigQuery {
  id: String,
  version: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PackageConfigEdit {
  schema_version: String,
  id: String,
  version: String,
  #[serde(default)]
  revision: Option<String>,
  #[serde(default)]
  toml: Option<String>,
  #[serde(default)]
  values: Option<toml::Value>,
}

fn config_source(edit: &PackageConfigEdit) -> Result<String> {
  anyhow::ensure!(
    edit.schema_version == "0.1.0",
    "unsupported API schema version"
  );
  match (&edit.toml, &edit.values) {
    (Some(source), None) => Ok(source.clone()),
    (None, Some(values)) => Ok(toml::to_string_pretty(values)?),
    _ => anyhow::bail!("provide exactly one of toml or values"),
  }
}

pub(crate) async fn package_config_get(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<PackageConfigQuery>,
) -> ApiResult {
  authorized(&app, &headers)?;
  let saved =
    packages::package_config::show(&app.paths, &app.deployment, &query.id, &query.version)
      .map_err(|error| internal_err(StatusCode::UNPROCESSABLE_ENTITY, &error))?;
  ok(json!(saved))
}

pub(crate) async fn package_config_put(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<PackageConfigQuery>,
  Json(edit): Json<PackageConfigEdit>,
) -> ApiResult {
  authorized(&app, &headers)?;
  if query.id != edit.id || query.version != edit.version {
    return Err(err(StatusCode::BAD_REQUEST, "package identity mismatch"));
  }
  let source =
    config_source(&edit).map_err(|error| internal_err(StatusCode::BAD_REQUEST, &error))?;
  let revision = edit
    .revision
    .ok_or_else(|| err(StatusCode::BAD_REQUEST, "config revision required"))?;
  let saved = tokio::task::spawn_blocking(move || {
    packages::package_config::save(
      &app.paths,
      &app.deployment,
      &edit.id,
      &edit.version,
      &revision,
      &source,
    )
  })
  .await
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?
  .map_err(|error| internal_err(StatusCode::CONFLICT, &error))?;
  ok(json!(saved))
}

pub(crate) async fn package_config_validate(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Json(edit): Json<PackageConfigEdit>,
) -> ApiResult {
  authorized(&app, &headers)?;
  let source =
    config_source(&edit).map_err(|error| internal_err(StatusCode::BAD_REQUEST, &error))?;
  let result = tokio::task::spawn_blocking(move || {
    let saved =
      packages::package_config::show(&app.paths, &app.deployment, &edit.id, &edit.version)?;
    Ok::<_, anyhow::Error>(packages::package_config::validate_draft(
      &saved.descriptor,
      &source,
      &saved.id,
    ))
  })
  .await
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?
  .map_err(|error| internal_err(StatusCode::UNPROCESSABLE_ENTITY, &error))?;
  match result {
    Ok(()) => ok(json!({"valid":true,"diagnostics":[]})),
    Err(error) => {
      ok(json!({"valid":false,"diagnostics":[packages::package_config::draft_diagnostic(&error)]}))
    }
  }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CheckGraphQuery {
  graph: Option<String>,
  graph_revision: Option<String>,
}

fn selected_check_graph(
  app: &App,
  graph: Option<String>,
  revision: &str,
) -> Result<graph_apply::Proposal, (StatusCode, Json<Value>)> {
  let name = graph.unwrap_or_else(|| app.paths.bound_graph_name(&app.deployment));
  graph_apply::pool_proposal(&app.paths, &name, Some(revision)).map_err(|error| match error {
    graph_apply::ApplyError::Conflict(_) => {
      err(StatusCode::CONFLICT, "saved graph revision changed")
    }
    graph_apply::ApplyError::NotFound => err(StatusCode::NOT_FOUND, "saved graph is missing"),
    _ => err(StatusCode::UNPROCESSABLE_ENTITY, "saved graph is invalid"),
  })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PackageCheckStatusQuery {
  id: String,
  version: String,
  graph: Option<String>,
  graph_revision: String,
}

pub(crate) async fn package_config_check_status(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<PackageCheckStatusQuery>,
) -> ApiResult {
  authorized(&app, &headers)?;
  let result = tokio::task::spawn_blocking(move || {
    let proposal = selected_check_graph(&app, query.graph, &query.graph_revision)?;
    let status = crate::domain::graph::generated::package_selection_status(
      &app.paths, &app.deployment, &proposal.graph, &query.id, &query.version,
    ).map_err(|_| err(StatusCode::UNPROCESSABLE_ENTITY, "package selection unavailable"))?;
    Ok(json!({"graph_revision":proposal.revision,"config_revision":status.config_revision,"state":status.state}))
  })
  .await
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))??;
  ok(result)
}

pub(crate) async fn package_config_check(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<CheckGraphQuery>,
  Json(edit): Json<PackageConfigEdit>,
) -> ApiResult {
  authorized(&app, &headers)?;
  let source =
    config_source(&edit).map_err(|error| internal_err(StatusCode::BAD_REQUEST, &error))?;
  if query.graph.is_some() && query.graph_revision.is_none() {
    return Err(err(StatusCode::BAD_REQUEST, "graph revision required"));
  }
  static CHECK_SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(4);
  let permit = CHECK_SLOTS
    .try_acquire()
    .map_err(|_| err(StatusCode::SERVICE_UNAVAILABLE, "package checker busy"))?;
  let arrival = packages::check_reuse::Arrival::now();
  let result = tokio::task::spawn_blocking(move || {
    let _permit = permit;
    let result = if let Some(revision) = query.graph_revision {
      let _manager = crate::runtime::lock::Lock::take(&app.paths)
        .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
      let proposal = selected_check_graph(&app, query.graph, &revision)?;
      let _store = crate::domain::profiles::StoreLock::take(&app.paths)
        .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
      crate::domain::graph::generated::check_package_selection(
        &app.paths,
        &app.deployment,
        &proposal.graph,
        &edit.id,
        &edit.version,
        &source,
        &arrival,
      )
    } else {
      packages::package_config::check_draft(
        &app.paths,
        &app.deployment,
        &edit.id,
        &edit.version,
        &source,
        &arrival,
      )
    };
    Ok(result)
  })
  .await
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))??;
  ok(result)
}

pub(crate) async fn package_config_check_history(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<PackageConfigQuery>,
) -> ApiResult {
  authorized(&app, &headers)?;
  if !packages::check_history::valid_selector(&query.id, &query.version) {
    return Err(err(
      StatusCode::BAD_REQUEST,
      "invalid exact package selection",
    ));
  }
  let result = tokio::task::spawn_blocking(move || {
    packages::check_history::recent(&app.paths, &app.deployment, &query.id, &query.version)
  })
  .await
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?
  .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  ok(result)
}

#[derive(Deserialize)]
pub(crate) struct PackageListQuery {
  #[serde(default)]
  include_uuid_store: bool,
  #[serde(default)]
  include_historical: bool,
}

pub(crate) async fn package_list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<PackageListQuery>,
) -> ApiResult {
  authorized(&app, &headers)?;
  let inventory = tokio::task::spawn_blocking(move || -> Result<Value> {
    let mut value = json!({"installed":packages::listing(&app.paths)?});
    if query.include_uuid_store {
      let mut installed = packages::identity_store::inventory(&app.paths)?;
      if !query.include_historical {
        installed.retain(|row| !row.is_historical());
      }
      value["uuid_installed"] = serde_json::to_value(installed)?;
    }
    Ok(value)
  })
  .await
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?
  .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  ok(inventory)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PackageRequest {
  id: String,
  version: String,
  center: Option<String>,
  #[serde(default)]
  uuid_store: bool,
  approval: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PackagePreviewRequest {
  id: String,
  version: String,
  center: Option<String>,
  #[serde(default)]
  uuid_store: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PackageUninstallPreviewRequest {
  id: String,
  version: String,
  package_uuid: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PackageUninstallRequest {
  id: String,
  version: String,
  package_uuid: Option<String>,
  approval: String,
}

fn package_uninstall_error(error: packages::removal::UninstallError) -> (StatusCode, Json<Value>) {
  use packages::removal::UninstallError;

  let (status, message) = match &error {
    UninstallError::InvalidSelector(_) => {
      (StatusCode::BAD_REQUEST, "invalid exact package selection")
    }
    UninstallError::NotInstalled => (
      StatusCode::NOT_FOUND,
      "package release is no longer installed",
    ),
    UninstallError::NotVerified(_) => (
      StatusCode::CONFLICT,
      "installed package verification failed",
    ),
    UninstallError::Restricted(_) => (
      StatusCode::CONFLICT,
      "package removal is blocked by a package reference or deployment state",
    ),
    UninstallError::StaleApproval => (
      StatusCode::CONFLICT,
      "package removal approval no longer matches the installed release. Review removal again",
    ),
    UninstallError::State(_) => (
      StatusCode::SERVICE_UNAVAILABLE,
      "package store is unavailable",
    ),
  };
  err(status, message)
}

pub(crate) async fn package_uninstall_preview(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Json(request): Json<PackageUninstallPreviewRequest>,
) -> ApiResult {
  authorized(&app, &headers)?;
  let preview = tokio::task::spawn_blocking(move || {
    packages::removal::preview_uninstall(
      &app.paths,
      &request.id,
      &request.version,
      request.package_uuid.as_deref(),
    )
  })
  .await
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?
  .map_err(package_uninstall_error)?;
  ok(json!(preview))
}

pub(crate) async fn package_uninstall(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Json(request): Json<PackageUninstallRequest>,
) -> ApiResult {
  authorized(&app, &headers)?;
  tokio::task::spawn_blocking(move || {
    packages::removal::uninstall_reviewed(
      &app.paths,
      &request.id,
      &request.version,
      request.package_uuid.as_deref(),
      &request.approval,
    )
  })
  .await
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?
  .map_err(package_uninstall_error)?;
  ok(json!({"removed":true}))
}

fn validate_install_source(
  center: Option<&str>,
  uuid_store: bool,
) -> Result<(), (StatusCode, Json<Value>)> {
  if uuid_store && center.is_none_or(str::is_empty) {
    return Err(err(
      StatusCode::BAD_REQUEST,
      "UUID storage requires an explicit signed Package Center",
    ));
  }
  Ok(())
}

fn package_plan(
  paths: &Paths,
  id: &str,
  version: &str,
  center: Option<&str>,
  uuid_store: bool,
) -> Result<(
  crate::domain::registry::release::Release,
  packages::plan::InstallPlan,
)> {
  if let Some(center) = center {
    let plan = packages::plan::plan_center_store(paths, id, version, center, false, uuid_store)?;
    let release = plan
      .packages
      .last()
      .and_then(|p| p.release.clone())
      .context("signed plan release missing")?;
    return Ok((release, plan));
  }
  let release = packages::catalog_release(id, version)?;
  anyhow::ensure!(
    release.id == id && release.version == version,
    "catalog returned a different package identity"
  );
  let plan = packages::plan::plan_release(paths, &release, packages::catalog_release)?;
  Ok((release, plan))
}

pub(crate) async fn package_preview_download(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Json(request): Json<PackagePreviewRequest>,
) -> ApiResult {
  authorized(&app, &headers)?;
  validate_install_source(request.center.as_deref(), request.uuid_store)?;
  let preview = tokio::task::spawn_blocking(move || {
    let (release, plan) = package_plan(
      &app.paths,
      &request.id,
      &request.version,
      request.center.as_deref(),
      request.uuid_store,
    )?;
    let mut preview = serde_json::to_value(packages::download_preview(&release)?)?;
    if request.center.is_some() {
      preview["release_sha256"] = json!(packages::release_sha256(&release)?);
    }
    if request.uuid_store {
      preview["package_uuid"] = json!(
        packages::lineage::declared_uuid(&release)?.context("signed plan package UUID missing")?
      );
    }
    preview["approval"] = json!(plan.approval);
    preview["plan"] = serde_json::to_value(plan)?;
    Ok::<_, anyhow::Error>(preview)
  })
  .await
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?
  .map_err(|error| internal_err(StatusCode::BAD_REQUEST, &error))?;
  ok(json!({"preview":preview}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PackageLinkRequest {
  id: String,
  version: String,
  path: PathBuf,
  #[serde(default)]
  manifest: Option<PathBuf>,
}

pub(crate) async fn package_install(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Json(request): Json<PackageRequest>,
) -> ApiResult {
  authorized(&app, &headers)?;
  validate_install_source(request.center.as_deref(), request.uuid_store)?;
  if !request.uuid_store {
    packages::package_path(&app.paths, &request.id, &request.version)
      .map_err(|error| internal_err(StatusCode::BAD_REQUEST, &error))?;
  }
  let id = request.id.clone();
  let version = request.version.clone();
  let paths = app.paths.clone();
  let result = tokio::task::spawn_blocking(move || -> Result<packages::VerifiedPackage> {
    let (release, plan) = package_plan(
      &paths,
      &request.id,
      &request.version,
      request.center.as_deref(),
      request.uuid_store,
    )?;
    if request.center.is_some() {
      packages::plan::execute_center(&paths, &request.id, &plan, &request.approval, None)?;
    } else {
      packages::plan::execute(&paths, &plan, &request.approval)?;
    }
    if request.uuid_store {
      let uuid =
        packages::lineage::declared_uuid(&release)?.context("signed plan package UUID missing")?;
      return packages::identity_store::verify(&paths, uuid, &release.version);
    }
    packages::verify(&paths, &release.id, &release.version)
  })
  .await
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?;
  let installed = match result {
    Ok(installed) => installed,
    Err(error) => {
      let code = error
        .chain()
        .find_map(|cause| cause.downcast_ref::<packages::PackageFailure>())
        .map_or("package_invalid_manifest", |failure| failure.code);
      record_package(&app, "error", code, &id, &version, None);
      return Err(package_err(&error, &id, &version));
    }
  };
  record_package(
    &app,
    "info",
    "package_verified",
    &installed.release.id,
    &version,
    Some(&installed.receipt),
  );
  let mut body = json!({"path":installed.store,"verified":true,"source_kind":"approved_catalog","installed":packages::listing(&app.paths).map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?});
  if installed.store_uuid().is_some() {
    body["uuid_receipt"] =
      serde_json::to_value(packages::identity_store::InventoryRow::from(installed))
        .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?;
  }
  ok(body)
}

pub(crate) async fn package_link(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Json(request): Json<PackageLinkRequest>,
) -> ApiResult {
  authorized(&app, &headers)?;
  packages::package_path(&app.paths, &request.id, &request.version)
    .map_err(|error| internal_err(StatusCode::BAD_REQUEST, &error))?;
  if !request.path.is_absolute() {
    return Err(err(
      StatusCode::BAD_REQUEST,
      "package link path must be absolute",
    ));
  }
  if request
    .manifest
    .as_ref()
    .is_some_and(|path| !path.is_absolute())
  {
    return Err(err(
      StatusCode::BAD_REQUEST,
      "package manifest path must be absolute",
    ));
  }
  let id = request.id.clone();
  let version = request.version.clone();
  let paths = app.paths.clone();
  let result = tokio::task::spawn_blocking(move || {
    packages::link_with_manifest(
      &paths,
      &request.id,
      &request.version,
      &request.path,
      request.manifest.as_deref(),
    )
  })
  .await
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?;
  let linked = match result {
    Ok(path) => path,
    Err(error) => {
      let code = error
        .chain()
        .find_map(|cause| cause.downcast_ref::<packages::PackageFailure>())
        .map_or("package_invalid_manifest", |failure| failure.code);
      record_package(&app, "error", code, &id, &version, None);
      return Err(package_err(&error, &id, &version));
    }
  };
  let verified = linked
    .join("release.json")
    .is_file()
    .then(|| {
      packages::verify(&app.paths, &id, &version)
        .map_err(|error| {
          tracing::warn!(%error, "package receipt unavailable while recording event");
        })
        .ok()
    })
    .flatten();
  record_package(
    &app,
    "info",
    if linked.join("release.json").is_file() {
      "package_verified"
    } else {
      "package_linked"
    },
    &id,
    &version,
    verified.as_ref().map(|package| &package.receipt),
  );
  ok(
    json!({"path":linked,"verified":linked.join("release.json").is_file(),"source_kind":"local_link","installed":packages::listing(&app.paths).map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?}),
  )
}
