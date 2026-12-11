//! System version route.

use super::*;

pub(crate) async fn version(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult {
  authorized(&app, &headers)?;
  let support = crate::domain::version::bundled()
    .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?;
  ok(
    json!({"api_schema_version":"0.1.0","isos_version":env!("CARGO_PKG_VERSION"),"version_support":support}),
  )
}

pub(crate) async fn health(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult {
  authorized(&app, &headers)?;
  let paths = app.paths.clone();
  let owners = tokio::task::spawn_blocking(move || {
    crate::runtime::owners::owner_services::health_report(&paths)
  })
  .await
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?;
  ok_model(
    "SystemHealth",
    json!({"service":"isos","api_schema_version":"0.1.0","state":"ready","owners":owners["owners"]}),
  )
}

pub(crate) async fn ui_config(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult {
  authorized(&app, &headers)?;
  let settings = crate::app::isosui::ui_settings()
    .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?;
  let origin = super::super::local_origin()
    .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?;
  ok_model(
    "UiConfig",
    json!({"default_interface":settings.default_interface,"locale":settings.locale,"api_origin":origin,"poll_interval_ms":settings.connection.poll_interval_ms}),
  )
}

pub(crate) async fn launch_owner(
  State(app): State<Arc<App>>,
  UrlPath(core): UrlPath<String>,
  axum::Extension(owners): axum::Extension<crate::runtime::owners::owner_services::SharedOwners>,
  headers: HeaderMap,
) -> ApiResult {
  authorized(&app, &headers)?;
  if !matches!(core.as_str(), "ei" | "eos") {
    return Err(err(StatusCode::BAD_REQUEST, "owner core must be ei or eos"));
  }
  let data = tokio::task::spawn_blocking(move || {
    let keys = if core == "ei" {
      vec![core.clone()]
    } else {
      let graph = graph_contract::read(&app.paths.node_graph_path(&app.deployment))?;
      anyhow::ensure!(
        graph_contract::uses_revisioned_generation(&graph.value)
          && graph.value["cores"].is_object(),
        "unsupported graph for EOS selection"
      );
      crate::domain::graph::eos_topology::check_supported(&graph.value)?;
      crate::runtime::manager::owner_deployment::selected_owner_cores(&graph.value)
        .into_iter()
        .filter(|key| key != "ei")
        .collect()
    };
    anyhow::ensure!(!keys.is_empty(), "graph has no selected {core} owner");
    owners
      .lock()
      .map_err(|_| anyhow::anyhow!("owner supervisor unavailable"))?
      .ensure(&app.deployment, &keys, || {
        crate::app::foreground::INTERRUPTED.load(std::sync::atomic::Ordering::SeqCst)
      })?;
    Ok::<_, anyhow::Error>(json!({"core":core, "owners":keys}))
  })
  .await
  .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?
  .map_err(|error| {
    if let Some(diagnostic) = error.downcast_ref::<graph_contract::Diagnostic>()
      && diagnostic.code == crate::domain::graph::eos_topology::NOT_IMPLEMENTED
    {
      return diagnostic_failure(
        StatusCode::NOT_IMPLEMENTED,
        "EOS topology is not implemented",
        json!(diagnostic),
      );
    }
    internal_err(StatusCode::SERVICE_UNAVAILABLE, &error)
  })?;
  ok(data)
}
