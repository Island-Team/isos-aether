//! Catalog API handlers.
use super::*;

fn public_catalog(mut catalog: Value, graph_version: &str) -> Value {
  if graph_version == "0.3.1" {
    if let Some(types) = catalog["types"].as_array_mut() {
      types.retain(|entry| {
        !matches!(
          entry["id"].as_str(),
          Some(
            "eos.dispatcher.arm.delta@v0.2"
              | "isos.eos_dispatcher.primitive_base@v0.2"
              | "isos.eos_dispatcher.primitive_manipulator@v0.2"
          )
        )
      });
    }
    if let Some(routes) = catalog["port_routes"].as_array_mut() {
      routes.retain(|route| {
        !["source_type", "target_type"].iter().any(|field| {
          matches!(
            route[*field].as_str(),
            Some(
              "eos.dispatcher.arm.delta@v0.2"
                | "isos.eos_dispatcher.primitive_base@v0.2"
                | "isos.eos_dispatcher.primitive_manipulator@v0.2"
            )
          )
        })
      });
    }
  }
  for node in catalog["types"].as_array_mut().into_iter().flatten() {
    island_node_sdk::project_port_types(node);
  }
  let nodes = catalog["types"].as_array().map_or(&[][..], Vec::as_slice);
  catalog["type_usage"] = json!(crate::domain::registry::graph_contracts::type_usage(nodes));
  catalog
}

#[cfg(test)]
mod catalog_visibility_tests {
  use super::*;

  #[test]
  fn all_and_selected_catalogs_derive_types_without_changing_package_bindings() {
    let descriptor = json!({
      "id":"ei.bridge.input.test@v0.2","package":{"id":"example","version":"1.0.0"},
      "inputs":[{"name":"source"},{"name":"query"}],"outputs":[{"name":"answer"}],
      "interaction_roles":["subscriber","service"],
      "endpoints":[{"role":"service","name":"lookup","input":"query","output":"answer"}]
    });
    for version in ["0.2.1", "0.3.1"] {
      let visible = public_catalog(json!({"types":[descriptor]}), version);
      let node = &visible["types"][0];
      assert_eq!(node["inputs"][0]["port_type"], "sub");
      assert_eq!(node["inputs"][1]["port_type"], "service");
      assert_eq!(node["outputs"][0]["port_type"], "service");
      assert_eq!(node["package"], descriptor["package"]);
      assert_eq!(node["id"], descriptor["id"]);
      assert_eq!(node["interaction_roles"], descriptor["interaction_roles"]);
    }
  }

  #[test]
  fn new_graph_catalog_hides_legacy_dispatcher_types_and_routes() {
    let catalog = json!({"types":[
      {"id":"eos.dispatcher.arm.delta@v0.2"},
      {"id":"isos.eos_dispatcher.primitive_base@v0.2"},
      {"id":"eos.dispatcher.parts.control_event@v0.2"}
    ],"port_routes":[
      {"source_type":"eos.dispatcher.arm.delta@v0.2","target_type":"eos.hardware.mock.arm@v0.2"},
      {"source_type":"eos.hardware.mock.arm@v0.2","target_type":"eos.dispatcher.parts.control_event@v0.2"}
    ]});
    let visible = public_catalog(catalog, "0.3.1");
    assert_eq!(visible["types"].as_array().unwrap().len(), 1);
    assert_eq!(
      visible["types"][0]["id"],
      "eos.dispatcher.parts.control_event@v0.2"
    );
    assert_eq!(visible["port_routes"].as_array().unwrap().len(), 1);
  }
}

pub(crate) async fn node_types(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult {
  authorized(&app, &headers)?;
  let paths = app.paths.clone();
  let catalog = bounded_catalog_read(move || process::catalog_at(&paths))
    .await
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  ok(public_catalog(catalog, "0.3.1"))
}

pub(crate) fn selected_catalog_diagnostic() -> graph_contract::Diagnostic {
  graph_contract::Diagnostic {
    path: "/cores".into(),
    code: "selected_catalog_unavailable",
    message: "Selected owner catalog is unavailable; repair the selected owner and reload".into(),
    context: std::collections::BTreeMap::new(),
  }
}

pub(crate) async fn selected_node_types(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
) -> ApiResult {
  authorized(&app, &headers)?;
  let (graph, graph_revision) = match fs::read(app.paths.node_graph_path(&app.deployment)) {
    Ok(bytes) => {
      let saved = graph_contract::parse(&bytes)
        .map_err(|error| internal_err(StatusCode::UNPROCESSABLE_ENTITY, &error))?;
      (saved.value, saved.revision)
    }
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => (
      crate::domain::graph::starter::draft(&app.paths, &app.deployment)
        .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?,
      String::new(),
    ),
    Err(error) => return Err(internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error)),
  };
  if graph["version"] != "0.2.1" && graph["version"] != "0.3.1" {
    let diagnostic = graph_contract::admission_diagnostic(&graph, None).unwrap_or_else(|| {
      graph_contract::Diagnostic {
        path: "/version".into(),
        code: "selected_catalog_version_unsupported",
        message: "Selected node catalog requires a supported graph".into(),
        context: std::collections::BTreeMap::new(),
      }
    });
    let code = diagnostic.code;
    return Err(fail(
      StatusCode::UNPROCESSABLE_ENTITY,
      code,
      "selected node catalog version is unsupported",
      json!({"graph_revision":graph_revision,"diagnostics":[diagnostic]}),
    ));
  }
  let catalog = selected_catalog_read(app.paths.clone(), app.deployment.clone(), graph.clone())
    .await
    .map_err(|error| {
      tracing::warn!("selected catalog unavailable: {error:#}");
      fail(
        StatusCode::SERVICE_UNAVAILABLE,
        "selected_catalog_unavailable",
        "selected owner catalog is unavailable",
        json!({"graph_revision":graph_revision,
                    "diagnostics":[selected_catalog_diagnostic()]}),
      )
    })?;
  let diagnostic = if graph["version"] == "0.3.1" {
    crate::domain::graph::multi_eos::admit_multi_edges(&graph, &catalog).err()
  } else {
    graph_contract::admission_diagnostic(&graph, Some(&catalog))
  };
  if let Some(diagnostic) = diagnostic {
    let code = diagnostic.code;
    return Err(fail(
      StatusCode::UNPROCESSABLE_ENTITY,
      code,
      "saved graph is not editable",
      json!({"graph_revision":graph_revision,"diagnostics":[diagnostic]}),
    ));
  }
  ok(
    json!({"graph_revision":graph_revision,"catalog":public_catalog(catalog, graph["version"].as_str().unwrap_or(""))}),
  )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NodeOptionsRequest {
  #[serde(default)]
  schema_version: Value,
  graph: Value,
}

pub(crate) async fn node_options_for_graph(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Json(request): Json<NodeOptionsRequest>,
) -> ApiResult {
  authorized(&app, &headers)?;
  if request.schema_version != "0.1.0" {
    return Err(fail(
      StatusCode::BAD_REQUEST,
      "unsupported_schema_version",
      "schema_version must be 0.1.0",
      Value::Null,
    ));
  }
  let paths = app.paths.clone();
  let graph = graph_contract::to_internal(&request.graph).map_err(|diagnostic| {
    diagnostic_failure(
      StatusCode::UNPROCESSABLE_ENTITY,
      "invalid graph",
      json!(diagnostic),
    )
  })?;
  let deployment = app.deployment.clone();
  let mut options = bounded_catalog_read(move || {
    let progress = crate::runtime::logs::progress::Progress::start(
      &paths,
      &deployment,
      "node_options",
      "Resolving node settings and options",
      None,
    );
    let result = node_options::for_graph(&paths, &deployment, &graph);
    progress.finish(result.is_ok());
    result
  })
  .await
  .map_err(|error| node_option_err(&error))?;
  options["graph_revision"] = Value::Null;
  options["read_only"] = json!(false);
  ok(options)
}

pub(crate) async fn node_options_current(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
) -> ApiResult {
  authorized(&app, &headers)?;
  let bytes = match fs::read(app.paths.node_graph_path(&app.deployment)) {
    Ok(bytes) => bytes,
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
    Err(error) => return Err(internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error)),
  };
  let graph: Value = if bytes.is_empty() {
    crate::domain::graph::starter::draft(&app.paths, &app.deployment)
      .map_err(|error| internal_err(StatusCode::UNPROCESSABLE_ENTITY, &error))?
  } else {
    graph_contract::parse(&bytes)
      .map(|saved| saved.value)
      .map_err(|error| internal_err(StatusCode::UNPROCESSABLE_ENTITY, &error))?
  };
  let paths = app.paths.clone();
  let option_graph = graph.clone();
  let deployment = app.deployment.clone();
  let mut options =
    bounded_catalog_read(move || node_options::for_graph(&paths, &deployment, &option_graph))
      .await
      .map_err(|error| node_option_err(&error))?;
  options["graph_revision"] = json!(if bytes.is_empty() {
    String::new()
  } else {
    graph_contract::revision(&bytes)
  });
  // for_graph already admitted the selected owner catalog and this graph.
  options["read_only"] = json!(false);
  ok(options)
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
  Json(request): Json<NodeSetPreview>,
) -> ApiResult {
  authorized(&app, &headers)?;
  let graph = graph_contract::to_internal(&request.graph).map_err(|diagnostic| {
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
  process::validate_value(&app.paths, &preview["graph"])
    .map_err(|error| node_set_preview_error("/graph", &error))?;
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
