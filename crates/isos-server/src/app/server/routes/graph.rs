//! Graph API handlers.
use super::*;

fn graph_slots() -> &'static Arc<Semaphore> {
  static SLOTS: OnceLock<Arc<Semaphore>> = OnceLock::new();
  SLOTS.get_or_init(|| Arc::new(Semaphore::new(2)))
}

pub(super) async fn graph_work<T, F>(work: F) -> std::result::Result<T, (StatusCode, Json<Value>)>
where
  T: Send + 'static,
  F: FnOnce() -> std::result::Result<T, (StatusCode, Json<Value>)> + Send + 'static,
{
  let permit = graph_slots()
    .clone()
    .acquire_owned()
    .await
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  tokio::task::spawn_blocking(move || {
    let _permit = permit;
    work()
  })
  .await
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?
}

pub(crate) async fn node_graph(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult {
  authorized(&app, &headers)?;
  process::validate_deployment_name(&app.deployment)
    .map_err(|error| internal_err(StatusCode::BAD_REQUEST, &error))?;
  let pool_name = app.paths.bound_graph_name(&app.deployment);
  let bytes = match graph_apply::read_pool(&app.paths, &pool_name) {
    Ok(bytes) => bytes,
    Err(graph_apply::ApplyError::NotFound) => {
      return ok(json!({
        "revision":"","pool_name":pool_name,"missing_file":true,"read_only":false,
        "graph":crate::domain::graph::starter::draft_flat(&app.paths, &app.deployment)
          .map_err(|error| internal_err(StatusCode::UNPROCESSABLE_ENTITY, &error))?,
        "diagnostics":[],"warnings":[]
      }));
    }
    Err(error) => return Err(apply_error(error)),
  };
  let graph: Value = serde_json::from_slice(&bytes)
    .map_err(|error| internal_err(StatusCode::UNPROCESSABLE_ENTITY, &error))?;
  if !graph_contract::is_saved(&graph)
    || !graph["nodes"].is_object()
    || graph.get("cores").is_some()
  {
    return Err(diagnostic_failure(
      StatusCode::UNPROCESSABLE_ENTITY,
      "unsupported saved graph format",
      json!({"path":"/version","code":"unsupported_graph_version","message":"Opening requires a flat saved 0.2.2 graph"}),
    ));
  }
  ok(json!({
    "revision":graph_contract::revision(&bytes),"graph":graph,
    "pool_name":pool_name,"missing_file":false,"read_only":false,
    "diagnostics":[],"warnings":[]
  }))
}

pub(crate) async fn new_node_graph(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult {
  authorized(&app, &headers)?;
  process::validate_deployment_name(&app.deployment)
    .map_err(|error| internal_err(StatusCode::BAD_REQUEST, &error))?;
  let revision = match fs::read(app.paths.node_graph_path(&app.deployment)) {
    Ok(bytes) => graph_contract::revision(&bytes),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
    Err(error) => return Err(internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error)),
  };
  ok(json!({
    "revision":revision,
    "graph":crate::domain::graph::starter::draft_flat(&app.paths, &app.deployment)
      .map_err(|error| internal_err(StatusCode::UNPROCESSABLE_ENTITY, &error))?,
    "read_only":false,
    "diagnostics":[],
    "warnings":[]
  }))
}

#[cfg(test)]
mod new_graph_tests {
  use super::*;

  #[tokio::test]
  async fn missing_package_does_not_prevent_reading_graph_draft() {
    let temp = tempfile::tempdir().unwrap();
    let paths = crate::app::config::Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let bytes = include_bytes!("../../../../../../config/graph-pool/demo-mujoco.nodes.json");
    crate::app::config::atomic_write(&paths.graph_pool_path("demo"), bytes).unwrap();
    let reply = node_graph(
      State(Arc::new(App {
        paths,
        deployment: "default".into(),
      })),
      HeaderMap::new(),
    )
    .await
    .unwrap()
    .0;
    assert_eq!(reply["data"]["revision"], graph_contract::revision(bytes));
    assert_eq!(
      reply["data"]["graph"],
      serde_json::from_slice::<Value>(bytes).unwrap()
    );
    assert_eq!(reply["data"]["read_only"], false);
  }

  #[tokio::test]
  async fn graph_read_returns_the_exact_bound_file_without_catalog() {
    let temp = tempfile::tempdir().unwrap();
    let paths = crate::app::config::Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let mut graph: Value = serde_json::from_str(include_str!(
      "../../../../../../config/graph-pool/demo.nodes.json"
    ))
    .unwrap();
    graph["nodes"] = json!({});
    let bytes = serde_json::to_vec(&graph).unwrap();
    crate::app::config::atomic_write(&paths.graph_pool_path("snapshot"), &bytes).unwrap();
    paths.bind_graph("default", "snapshot").unwrap();
    let result = node_graph(
      State(Arc::new(App {
        paths,
        deployment: "default".into(),
      })),
      HeaderMap::new(),
    )
    .await
    .unwrap()
    .0;
    let data = &result["data"];
    assert_eq!(data["pool_name"], "snapshot");
    assert_eq!(data["revision"], graph_contract::revision(&bytes));
    assert_eq!(data["graph"], graph);
    assert_eq!(data["read_only"], false);
    assert!(data.get("selected_catalog").is_none());
  }

  #[tokio::test]
  async fn replacement_draft_uses_the_software_demo_without_saving() {
    let temp = tempfile::tempdir().unwrap();
    let app = Arc::new(App {
      paths: crate::app::config::Paths {
        config: temp.path().join("config"),
        data: temp.path().join("data"),
        runtime: temp.path().join("run"),
        qualification_projection: None,
      },
      deployment: "default".into(),
    });
    let result = new_node_graph(State(app), HeaderMap::new())
      .await
      .unwrap()
      .0;
    let flat = &result["data"]["graph"];
    assert_eq!(flat["version"], graph_contract::SAVED_VERSION);
    assert_eq!(result["data"]["revision"], "");
    assert_eq!(flat["eos_instances"], json!({}));
    let canonical: Value = serde_json::from_str(include_str!(
      "../../../../../../config/graph-pool/demo.nodes.json"
    ))
    .unwrap();
    assert_eq!(flat["nodes"], canonical["nodes"]);
    assert!(
      !temp
        .path()
        .join("config/graph-pool/demo.nodes.json")
        .exists()
    );
  }
}

pub(crate) fn apply_error(error: graph_apply::ApplyError) -> (StatusCode, Json<Value>) {
  match error {
    graph_apply::ApplyError::NotFound => err(StatusCode::NOT_FOUND, "graph pool file is missing"),
    graph_apply::ApplyError::Conflict(_) => err(StatusCode::CONFLICT, "graph revision changed"),
    graph_apply::ApplyError::Diagnostic(diagnostic) => diagnostic_failure(
      if diagnostic.code == crate::domain::graph::eos_topology::NOT_IMPLEMENTED {
        StatusCode::NOT_IMPLEMENTED
      } else {
        StatusCode::UNPROCESSABLE_ENTITY
      },
      "graph Apply rejected",
      json!(graph_apply::public_diagnostic(&diagnostic)),
    ),
    graph_apply::ApplyError::Generated(diagnostic) => {
      let status = if diagnostic.code == "generated_commit_uncertain" {
        StatusCode::INTERNAL_SERVER_ERROR
      } else {
        StatusCode::UNPROCESSABLE_ENTITY
      };
      diagnostic_failure(
        status,
        "generated configuration rejected",
        json!(diagnostic),
      )
    }
    graph_apply::ApplyError::Filesystem(error) => {
      internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error)
    }
    graph_apply::ApplyError::OutcomeUncertain => diagnostic_failure(
      StatusCode::INTERNAL_SERVER_ERROR,
      "generated configuration publication is uncertain",
      json!(crate::domain::graph::generated::commit_uncertain()),
    ),
  }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NodeGraphApply {
  schema_version: String,
  pool_name: String,
  revision: String,
  graph: Value,
}

pub(crate) async fn apply_node_graph(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Json(edit): Json<NodeGraphApply>,
) -> ApiResult {
  let result = apply_node_graph_inner(State(app.clone()), headers, Json(edit)).await;
  record_graph_failure(&app, &result);
  result
}

pub(crate) async fn apply_node_graph_inner(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Json(edit): Json<NodeGraphApply>,
) -> ApiResult {
  authorized(&app, &headers)?;
  process::validate_deployment_name(&app.deployment)
    .map_err(|error| internal_err(StatusCode::BAD_REQUEST, &error))?;
  if edit.schema_version != "0.1.0" {
    return Err(fail(
      StatusCode::BAD_REQUEST,
      "unsupported_schema_version",
      "API schema_version must be 0.1.0",
      Value::Null,
    ));
  }
  graph_work(move || apply_node_graph_sync(&app, edit)).await
}

fn apply_node_graph_sync(app: &App, edit: NodeGraphApply) -> ApiResult {
  let proposal = graph_apply::apply_draft(
    &app.paths,
    &app.deployment,
    &edit.pool_name,
    &edit.revision,
    edit.graph,
  )
  .map_err(apply_error)?;
  for warning in &proposal.warnings {
    tracing::warn!(
      event_code = warning.code,
      diagnostic_path = %graph_contract::saved_pointer(&warning.path),
      graph_revision = %proposal.revision,
      "{}",
      warning.message
    );
  }
  record(app, "graph", "Applied graph pool file");
  ok(
    json!({"revision":proposal.revision,"graph":serde_json::from_slice::<Value>(&proposal.bytes).unwrap_or(Value::Null),"pool_name":edit.pool_name,"warnings":proposal.warnings.iter().map(graph_apply::public_diagnostic).collect::<Vec<_>>()}),
  )
}

#[cfg(test)]
mod blocking_tests {
  use super::*;

  #[tokio::test(flavor = "current_thread")]
  async fn graph_work_does_not_stall_http_worker() {
    let work = tokio::spawn(graph_work(|| {
      std::thread::sleep(std::time::Duration::from_millis(150));
      ok(json!({"complete":true}))
    }));
    tokio::time::timeout(
      std::time::Duration::from_millis(50),
      tokio::time::sleep(std::time::Duration::from_millis(20)),
    )
    .await
    .expect("Tokio worker stalled on graph operation");
    assert!(work.await.unwrap().is_ok());
  }
}

#[cfg(test)]
mod pool_binding_tests {
  use super::*;

  #[test]
  fn missing_pool_file_and_stale_revision_are_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let app = App {
      paths: crate::app::config::Paths {
        config: temp.path().join("config"),
        data: temp.path().join("data"),
        runtime: temp.path().join("run"),
        qualification_projection: None,
      },
      deployment: "default".into(),
    };
    app.paths.prepare().unwrap();
    let edit = |revision: &str| NodeGraphApply {
      schema_version: "0.1.0".into(),
      revision: revision.into(),
      pool_name: "demo".into(),
      graph: json!({}),
    };
    let missing = apply_node_graph_sync(&app, edit(&"0".repeat(64))).unwrap_err();
    assert_eq!(missing.0, StatusCode::CONFLICT);
    crate::app::config::atomic_write(&app.paths.graph_pool_path("demo"), b"{}").unwrap();
    let stale = apply_node_graph_sync(&app, edit(&"0".repeat(64))).unwrap_err();
    assert_eq!(stale.0, StatusCode::CONFLICT);
  }
}
