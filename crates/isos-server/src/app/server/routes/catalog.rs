//! Catalog API handlers.
use super::*;

pub(crate) async fn library_nodes(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult {
  authorized(&app, &headers)?;
  let paths = app.paths.clone();
  let brief = bounded_catalog_read(move || crate::domain::registry::node_library::list(&paths))
    .await
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  ok(brief)
}

pub(crate) async fn library_node(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  UrlPath(key): UrlPath<String>,
) -> ApiResult {
  authorized(&app, &headers)?;
  if !crate::domain::registry::node_library::valid_key(&key) {
    return Err(fail(
      StatusCode::BAD_REQUEST,
      "invalid_node_profile_key",
      "invalid node profile key",
      Value::Null,
    ));
  }
  let paths = app.paths.clone();
  let profile = bounded_catalog_read(move || {
    let detail = crate::domain::registry::node_library::detail(&paths, &key)?;
    Ok(detail.unwrap_or(Value::Null))
  })
  .await
  .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if profile.is_null() {
    return Err(fail(
      StatusCode::NOT_FOUND,
      "node_profile_unavailable",
      "node profile is absent from the active library",
      Value::Null,
    ));
  }
  ok(json!({ "profile": profile }))
}

pub(crate) async fn core_readiness(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult {
  authorized(&app, &headers)?;
  let paths = app.paths.clone();
  let deployment = app.deployment.clone();
  let status = tokio::task::spawn_blocking(move || {
    crate::runtime::manager::manager_status_for_poll(&paths, &deployment)
  })
  .await
  .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?
  .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  let paths = app.paths.clone();
  let deployment = app.deployment.clone();
  let report = tokio::task::spawn_blocking(move || {
    let progress = crate::runtime::logs::progress::Progress::start(
      &paths,
      &deployment,
      "readiness",
      "Checking owner configuration readiness",
      None,
    );
    let report = readiness::report(&paths, &deployment, Some(&status));
    progress.finish(true);
    report
  })
  .await
  .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  ok_model("CoreReadiness", report)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PreviewLinkRequest {
  path: PathBuf,
  manifest: Option<PathBuf>,
}

pub(crate) async fn preview_link(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Json(request): Json<PreviewLinkRequest>,
) -> ApiResult {
  authorized(&app, &headers)?;
  if !request.path.is_absolute() || !request.path.is_dir() {
    return Err(err(
      StatusCode::BAD_REQUEST,
      "bundle path must be an absolute directory",
    ));
  }
  let manifest_path = request
    .manifest
    .unwrap_or_else(|| request.path.join("release.json"));
  if !manifest_path.is_absolute() {
    return Err(err(
      StatusCode::BAD_REQUEST,
      "manifest path must be absolute",
    ));
  }
  let manifest = packages::inspect_link_candidate(&request.path, &manifest_path)
    .map_err(|error| package_err(&error, "unknown/package", "unknown"))?;
  let mut issues = Vec::new();
  if crate::domain::packages::package_path(&app.paths, &manifest.id, &manifest.version)
    .is_ok_and(|path| path.exists())
  {
    issues.push("this package version is already linked or installed".to_owned());
  }
  ok(json!({"id":manifest.id,"version":manifest.version,"ready":issues.is_empty(),"issues":issues}))
}

pub(crate) async fn package_node_sets(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
) -> ApiResult {
  authorized(&app, &headers)?;
  let paths = app.paths.clone();
  ok(
    bounded_catalog_read(move || node_sets::list(&paths))
      .await
      .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?,
  )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NodeSetPreview {
  package: crate::domain::launch::PackageIdentity,
  set_id: String,
  graph: Value,
  #[serde(default)]
  values: std::collections::BTreeMap<String, String>,
}

pub(crate) async fn preview_node_set(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Json(mut request): Json<NodeSetPreview>,
) -> ApiResult {
  authorized(&app, &headers)?;
  crate::domain::graph::requirements::refresh(&mut request.graph)
    .map_err(|error| node_set_preview_error("/graph", &error))?;
  let graph = graph_contract::to_saved_internal(&request.graph).map_err(|diagnostic| {
    node_set_preview_error("/graph", &anyhow::anyhow!(diagnostic.to_string()))
  })?;
  let mut preview = node_sets::compose(
    &app.paths,
    &request.package.id,
    &request.package.version,
    &request.set_id,
    &graph,
    &request.values,
  )
  .map_err(|error| node_set_preview_error("/set", &error))?;
  preview["graph"] = graph_contract::to_flat(&preview["graph"]).map_err(|diagnostic| {
    node_set_preview_error("/graph", &anyhow::anyhow!(diagnostic.to_string()))
  })?;
  record(&app, "graph", "Previewed package node set");
  ok(preview)
}

fn node_set_preview_error(path: &str, error: &anyhow::Error) -> (StatusCode, Json<Value>) {
  let reason: String = error
    .to_string()
    .chars()
    .filter(|c| !c.is_control())
    .take(512)
    .collect();
  fail(
    StatusCode::UNPROCESSABLE_ENTITY,
    "node_set_preview_rejected",
    &reason,
    json!({"diagnostics":[{"path":path,"code":"node_set_preview_rejected","message":reason}]}),
  )
}

#[cfg(test)]
mod node_set_preview_tests {
  use super::*;

  #[test]
  fn preview_rejection_names_the_reason_and_bounds_it() {
    let long = format!("unsupported_execution: {}", "x".repeat(1000));
    let (status, Json(body)) = node_set_preview_error("/graph", &anyhow::anyhow!(long));
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["code"], "node_set_preview_rejected");
    assert_eq!(body["error"]["details"]["diagnostics"][0]["path"], "/graph");
    let message = body["error"]["message"].as_str().unwrap();
    assert!(message.starts_with("unsupported_execution:"));
    assert_eq!(message.len(), 512);
  }
}
