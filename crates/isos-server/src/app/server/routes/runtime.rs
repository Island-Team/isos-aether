//! Runtime API handlers.
use super::*;

pub(crate) async fn setup_status(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult {
  authorized(&app, &headers)?;
  let graph_path = app.paths.node_graph_path(&app.deployment);
  let graph_path_for_validation = graph_path.clone();
  let paths = app.paths.clone();
  let (packages, revision, mut issues) = tokio::task::spawn_blocking(move || {
    let packages = packages::list(&paths)?;
    let mut issues: Vec<String> = Vec::new();
    let revision = match fs::read(&graph_path_for_validation) {
      Ok(bytes) => match graph_contract::parse(&bytes) {
        Ok(saved) => Some(saved.revision),
        Err(error) => {
          tracing::warn!(%error, "graph setup parse failed");
          issues.push("graph is invalid".into());
          Some(revision(&bytes))
        }
      },
      Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
        issues.push("graph is missing".into());
        None
      }
      Err(error) => return Err(anyhow::Error::from(error)),
    };
    Ok::<_, anyhow::Error>((packages, revision, issues))
  })
  .await
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?;
  let paths = app.paths.clone();
  let deployment = app.deployment.clone();
  let process = match tokio::task::spawn_blocking(move || {
    crate::runtime::manager::manager_status_for_poll(&paths, &deployment)
  })
  .await
  {
    Ok(Ok(process)) => Some(process),
    Ok(Err(error)) => {
      tracing::warn!(%error, "manager setup status unavailable");
      issues.push("IsOS process manager is unavailable".into());
      None
    }
    Err(error) => return Err(internal_err(StatusCode::SERVICE_UNAVAILABLE, &error)),
  };
  ok_model(
    "SetupStatus",
    json!({"ready":issues.is_empty(),"issues":issues,"graph_revision":revision,"packages":packages,"process":process,"graph_path":graph_path}),
  )
}

#[derive(Deserialize)]
pub(crate) struct ProcessControl {
  #[serde(default)]
  schema_version: Value,
  operation: String,
  #[serde(default)]
  revision: Option<String>,
  #[serde(default)]
  eos_instance: Option<String>,
  #[serde(default)]
  dispatcher: Option<String>,
}

pub(crate) async fn process_control(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Json(control): Json<ProcessControl>,
) -> ApiResult {
  authorized(&app, &headers)?;
  if control.schema_version != "0.1.0" {
    return Err(fail(
      StatusCode::BAD_REQUEST,
      "unsupported_schema_version",
      "API schema_version must be 0.1.0",
      Value::Null,
    ));
  }
  if control.operation == "stop_dispatcher" {
    let revision = control
      .revision
      .ok_or_else(|| err(StatusCode::BAD_REQUEST, "revision is required"))?;
    let eos_instance = control
      .eos_instance
      .ok_or_else(|| err(StatusCode::BAD_REQUEST, "eos_instance is required"))?;
    let dispatcher = control
      .dispatcher
      .ok_or_else(|| err(StatusCode::BAD_REQUEST, "dispatcher is required"))?;
    let result = crate::runtime::manager::manager_request(
      &app.paths,
      crate::interfaces::manager::WireCommand::DeploymentStopDispatcher(
        crate::interfaces::manager::DispatcherStop {
          deployment: app.deployment.clone(),
          revision,
          eos_instance,
          dispatcher,
        },
      ),
    )
    .map_err(control_error)?;
    return ok(result);
  }
  if control.eos_instance.is_some() || control.dispatcher.is_some() {
    return Err(err(
      StatusCode::BAD_REQUEST,
      "dispatcher fields require stop_dispatcher",
    ));
  }
  let op = match control.operation.as_str() {
    "run" | "start" => "deployment_start",
    "stop" => "deployment_stop",
    "restart" => "deployment_restart",
    _ => {
      return Err(err(
        StatusCode::BAD_REQUEST,
        "operation must be run, start, stop, stop_dispatcher, or restart",
      ));
    }
  };
  // A launch waits for owner readiness. Keep Tokio workers available for
  // status requests and Stop while the manager handles startup.
  let result = tokio::task::spawn_blocking(move || {
    crate::runtime::manager::manager_call_revision(
      &app.paths,
      &app.deployment,
      op,
      control.revision,
    )
  })
  .await
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?
  .map_err(control_error)?;
  ok(result)
}

fn control_error(error: anyhow::Error) -> (StatusCode, Json<Value>) {
  if let Some(remote) = error.downcast_ref::<crate::runtime::manager::RemoteDiagnosticError>()
    && remote.data["diagnostics"].is_array()
  {
    let code = remote.data["diagnostics"][0]["code"]
      .as_str()
      .unwrap_or("manager_operation_failed")
      .to_owned();
    let status = match code.as_str() {
      "generated_commit_uncertain" | "log_scope_publish_failed" => {
        StatusCode::INTERNAL_SERVER_ERROR
      }
      "run_conflict" | "revision_conflict" => StatusCode::CONFLICT,
      crate::domain::graph::eos_topology::NOT_IMPLEMENTED => StatusCode::NOT_IMPLEMENTED,
      _ => StatusCode::UNPROCESSABLE_ENTITY,
    };
    if code == "run_conflict" {
      let correlation_id = crate::runtime::manager::next_correlation_id();
      tracing::warn!(
        event_code = "http_run_conflict",
        correlation_id = correlation_id.as_deref(),
        "Run rejected because an owner still holds a prior run"
      );
      return fail_with_correlation(
        status,
        code,
        "owner still holds a run",
        remote.data.clone(),
        correlation_id
          .unwrap_or_else(|| crate::runtime::manager::CORRELATION_UNAVAILABLE.to_owned()),
      );
    }
    fail(
      status,
      code,
      "manager operation rejected",
      remote.data.clone(),
    )
  } else {
    internal_err(StatusCode::UNPROCESSABLE_ENTITY, &error)
  }
}

#[cfg(test)]
mod control_error_tests {
  use super::*;

  #[test]
  fn owner_run_conflict_is_an_actionable_conflict() {
    let error = anyhow::Error::new(crate::runtime::manager::RemoteDiagnosticError {
      message: "internal owner detail".into(),
      data: json!({"diagnostics":[{"path":"/owners/eos","code":"run_conflict","message":"EOS owner still holds a run; resolve its Stop proof before starting a new run","run_id":"r-prior","revision":"abc"}]}),
    });
    let (status, response) = control_error(error);
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(response.0["error"]["code"], "run_conflict");
    assert_eq!(response.0["error"]["message"], "owner still holds a run");
    assert!(
      response.0["error"]["correlation_id"]
        .as_str()
        .is_some_and(|id| !id.is_empty())
    );
    assert_eq!(
      response.0["error"]["details"]["diagnostics"][0]["run_id"],
      "r-prior"
    );
    assert!(
      !response.0["error"]["message"]
        .as_str()
        .unwrap()
        .contains("internal")
    );
  }
}

// Diagnostic startup scope is separate from runtime readiness. The pending
// receipt can identify logs while status deliberately keeps run_id null.
fn current_log_scope(store: &LogStore, status: Option<&Value>) -> Option<String> {
  let status = status?;
  if status["state"] == "starting" {
    Some(store.startup_scope_id())
  } else {
    status["run_id"].as_str().map(str::to_owned)
  }
}

pub(crate) async fn logs(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  axum::extract::Query(query): axum::extract::Query<std::collections::BTreeMap<String, String>>,
) -> ApiResult {
  authorized(&app, &headers)?;
  if let Some(view) = query.get("view") {
    if view != "current" {
      return Err(diagnostic_failure(
        StatusCode::BAD_REQUEST,
        "log query rejected",
        json!({"path":"/query/view","code":"log_view_invalid","message":"Log view invalid"}),
      ));
    }
    let limit = query
      .get("limit")
      .map(|value| value.parse::<usize>())
      .transpose()
      .map_err(|_| {
        diagnostic_failure(
          StatusCode::BAD_REQUEST,
          "log query rejected",
          json!({"path":"/query/limit","code":"log_limit_invalid","message":"Log limit invalid"}),
        )
      })?
      .unwrap_or(100);
    let store = LogStore::new(&app.paths, &app.deployment)
            .map_err(|_| diagnostic_failure(StatusCode::SERVICE_UNAVAILABLE, "log scope unavailable",
                json!({"path":"/scope","code":"log_scope_unavailable","message":"Current log scope unavailable"})))?;
    let paths = app.paths.clone();
    let deployment = app.deployment.clone();
    let status = tokio::task::spawn_blocking(move || {
      crate::runtime::manager::manager_status_for_poll(&paths, &deployment)
    })
    .await
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
    let active_revision = match &status {
      Ok(status) => status["active_revision"].as_str(),
      Err(error) => {
        tracing::warn!(%error, "manager unavailable while reading local log scope");
        None
      }
    };
    let scope_id = current_log_scope(&store, status.as_ref().ok());
    let data = store
      .read_local_current(
        &app.paths,
        scope_id.as_deref(),
        crate::runtime::logs::CurrentQuery {
          source: query.get("source").map_or("all", String::as_str),
          level: query.get("level").map_or("info", String::as_str),
          node_path: query.get("node_path").map(String::as_str),
          correlation_id: query.get("correlation_id").map(String::as_str),
          cursor: query.get("cursor").map(String::as_str),
          limit,
          active_revision,
        },
      )
      .map_err(|error| {
        diagnostic_failure(
          StatusCode::from_u16(error.status).unwrap_or(StatusCode::BAD_REQUEST),
          error.public_error(),
          error.diagnostic(),
        )
      })?;
    return ok_model("CurrentLogPage", data);
  }
  let default_source = std::env::var("ISOS_LOG_DEFAULT_SOURCE").unwrap_or_else(|_| "all".into());
  let source = query.get("source").unwrap_or(&default_source);
  let limit = query
    .get("limit")
    .map(|value| value.parse::<usize>())
    .transpose()
    .map_err(|_| err(StatusCode::BAD_REQUEST, "invalid log limit"))?
    .unwrap_or(100);
  let store = LogStore::new(&app.paths, &app.deployment)
    .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?;
  let paths = app.paths.clone();
  let deployment = app.deployment.clone();
  let status = tokio::task::spawn_blocking(move || {
    crate::runtime::manager::manager_status_for_poll(&paths, &deployment)
  })
  .await
  .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  let scope_id = current_log_scope(&store, status.as_ref().ok());
  let page = store
    .read_local_current(
      &app.paths,
      scope_id.as_deref(),
      crate::runtime::logs::CurrentQuery {
        source,
        level: query.get("level").map_or("trace", String::as_str),
        node_path: None,
        correlation_id: None,
        cursor: query.get("cursor").map(String::as_str),
        limit,
        active_revision: None,
      },
    )
    .map_err(|error| {
      diagnostic_failure(
        StatusCode::from_u16(error.status).unwrap_or(StatusCode::BAD_REQUEST),
        error.public_error(),
        error.diagnostic(),
      )
    })?;
  ok_model(
    "LogPage",
    json!({"lines":page["lines"],"next_cursor":page["next_cursor"],"rotated":page["rotated"]}),
  )
}
#[derive(Deserialize)]
pub(crate) struct CoreSetupEdit {
  #[serde(default)]
  schema_version: Value,
  graph: Value,
  #[serde(default)]
  revision: Option<String>,
}

pub(crate) async fn core_setup_route(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  UrlPath((role, op)): UrlPath<(String, String)>,
  method: Method,
  body: Option<Json<CoreSetupEdit>>,
) -> ApiResult {
  authorized(&app, &headers)?;
  if matches!(role.as_str(), "eos" | "ei") && op == "identity" && method == Method::GET {
    let paths = app.paths.clone();
    let deployment = app.deployment.clone();
    let info = tokio::task::spawn_blocking(move || {
      let path = readiness::setup_path(&paths, &role).ok();
      match crate::runtime::owners::owner_services::setup_version(&paths, &deployment, &role) {
        Ok(version) => json!({"path":path,"version":version}),
        Err(error) => json!({"path":path,"version":null,"reason":error.to_string()}),
      }
    })
    .await
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
    return ok(info);
  }
  if !matches!(role.as_str(), "eos" | "ei")
    || !matches!(op.as_str(), "catalog" | "options" | "validate" | "render")
  {
    return Err(err(StatusCode::NOT_FOUND, "unknown core setup operation"));
  }
  if op != "catalog" && body.is_none() {
    return Err(err(StatusCode::BAD_REQUEST, "operation requires a graph"));
  }
  let (graph, revision) = if let Some(Json(edit)) = body {
    if edit.schema_version != "0.1.0" {
      return Err(fail(
        StatusCode::BAD_REQUEST,
        "unsupported_schema_version",
        "API schema_version must be 0.1.0",
        Value::Null,
      ));
    }
    let graph = graph_contract::to_saved_internal(&edit.graph).map_err(|diagnostic| {
      diagnostic_failure(
        StatusCode::UNPROCESSABLE_ENTITY,
        "invalid graph",
        json!(diagnostic),
      )
    })?;
    let revision = edit.revision.unwrap_or_else(|| {
      serde_json::to_vec(&graph)
        .map(|bytes| revision(&bytes))
        .expect("JSON value serialization cannot fail")
    });
    (graph, revision)
  } else {
    let bytes = fs::read(app.paths.node_graph_path(&app.deployment))
      .map_err(|error| internal_err(StatusCode::NOT_FOUND, &error))?;
    let graph = graph_contract::parse(&bytes)
      .map(|saved| saved.value)
      .map_err(|error| internal_err(StatusCode::UNPROCESSABLE_ENTITY, &error))?;
    (graph, revision(&bytes))
  };
  let reply = core_setup::call(&app.paths, &app.deployment, &role, &op, &graph, &revision)
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  ok(reply)
}

#[cfg(test)]
mod log_scope_tests {
  use super::*;

  #[test]
  fn starting_log_scope_does_not_publish_active_run_identity() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data/isos"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    fs::create_dir_all(&paths.runtime).unwrap();
    let store = LogStore::new(&paths, "demo").unwrap();
    let starting = json!({"state":"starting","run_id":null,"active_revision":null});
    assert_eq!(
      current_log_scope(&store, Some(&starting)),
      Some(store.startup_scope_id())
    );
    fs::write(
      paths.runtime.join("demo.owner-run.json"),
      br#"{"run_id":"rnew","pending":true}"#,
    )
    .unwrap();
    assert_eq!(
      current_log_scope(&store, Some(&starting)).as_deref(),
      Some("rnew")
    );
    assert!(starting["run_id"].is_null());
    assert!(starting["active_revision"].is_null());
    assert_eq!(
      current_log_scope(&store, Some(&json!({"state":"stopped","run_id":null}))),
      None
    );
    assert_eq!(
      current_log_scope(&store, Some(&json!({"state":"running","run_id":"ractive"}))).as_deref(),
      Some("ractive")
    );
  }
}

pub(crate) async fn port_rates(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  axum::extract::Query(query): axum::extract::Query<std::collections::BTreeMap<String, String>>,
) -> ApiResult {
  authorized(&app, &headers)?;
  let limit = query
    .get("limit")
    .map(|value| value.parse::<usize>())
    .transpose()
    .map_err(|_| err(StatusCode::BAD_REQUEST, "Invalid port rate limit"))?
    .unwrap_or(40);
  if !(1..=200).contains(&limit) {
    return Err(err(
      StatusCode::BAD_REQUEST,
      "Port rate limit must be 1–200",
    ));
  }
  let data = tokio::task::spawn_blocking(move || {
    let status = crate::runtime::manager::manager_status_for_poll(&app.paths, &app.deployment)
      .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
    let (Some(run_id), Some(revision)) = (
      status["run_id"].as_str(),
      status["active_revision"].as_str(),
    ) else {
      return Ok(json!({"lines":null}));
    };
    if !matches!(status["state"].as_str(), Some("running" | "degraded")) {
      return Ok(json!({"lines":null}));
    }
    let store = LogStore::new(&app.paths, &app.deployment)
      .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
    store
      .read_port_rates(
        &app.paths,
        run_id,
        crate::runtime::logs::CurrentQuery {
          source: "all",
          level: "info",
          node_path: None,
          correlation_id: None,
          cursor: query.get("cursor").map(String::as_str),
          limit,
          active_revision: Some(revision),
        },
      )
      .map_err(|error| {
        diagnostic_failure(
          StatusCode::from_u16(error.status).unwrap_or(StatusCode::BAD_REQUEST),
          error.public_error(),
          error.diagnostic(),
        )
      })
  })
  .await
  .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))??;
  ok(data)
}
