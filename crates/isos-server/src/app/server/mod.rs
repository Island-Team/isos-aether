//! Loopback configuration API and verified static IsosUI server.
use crate::{
  app::config::Paths,
  runtime::owners::core_setup,
  domain::graph::graph_contract,
  domain::graph::graph_apply,
  runtime::logs::LogStore,
  domain::graph::node_sets,
  domain::packages,
  runtime::process::{self, readiness},
};
#[cfg(test)]
use crate::app::config;
use anyhow::{Context, Result};
use axum::{
  Json, Router,
  body::Body,
  extract::{Path as UrlPath, Query, State},
  extract::MatchedPath,
  http::{HeaderMap, HeaderValue, Method, Request, StatusCode, header},
  middleware::{self, Next},
  response::{IntoResponse, Response},
  routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
  fs,
  net::SocketAddr,
  path::PathBuf,
  sync::{Arc, OnceLock},
  time::Instant,
};
use tokio::sync::Semaphore;
use tower_http::services::{ServeDir, ServeFile};

struct App {
  paths: Paths,
  deployment: String,
}

// Keep expensive verification and owner catalog calls off Tokio workers and
// bound simultaneous hashing when several workbench panels refresh together.
fn catalog_slots() -> &'static Arc<Semaphore> {
  static SLOTS: OnceLock<Arc<Semaphore>> = OnceLock::new();
  SLOTS.get_or_init(|| Arc::new(Semaphore::new(2)))
}

async fn bounded_catalog_read<F>(work: F) -> Result<Value>
where
  F: FnOnce() -> Result<Value> + Send + 'static,
{
  let slots = catalog_slots().clone();
  let queued = Instant::now();
  let permit = slots.acquire_owned().await?;
  tracing::debug!(
    event_code = "catalog_queue_wait",
    elapsed_ms = queued.elapsed().as_millis() as u64
  );
  tokio::task::spawn_blocking(move || {
    let _permit = permit;
    work()
  })
  .await?
}

mod transport;
pub(crate) use transport::{
  DEFAULT_HTTP_PORT, DEPLOYMENT_HEADER, local_origin, local_port, ui_port, ui_url, ui_url_for,
};
use transport::{authorized, cors, preflight};
mod response;
use response::*;
fn package_err(error: &anyhow::Error, id: &str, version: &str) -> (StatusCode, Json<Value>) {
  let failure = error
    .chain()
    .find_map(|cause| cause.downcast_ref::<packages::PackageFailure>());
  let diagnostic = failure.map_or_else(|| json!({"code":"package_invalid_manifest","path":"",
        "message":format!("Reinstall or relink {id}@{version}"),"id":id,"version":version,"stage":"manifest"}),
        packages::PackageFailure::diagnostic);
  let status = if diagnostic["code"] == "package_version_exists" {
    StatusCode::CONFLICT
  } else if diagnostic["code"] == "package_download_unapproved" {
    StatusCode::BAD_REQUEST
  } else {
    StatusCode::UNPROCESSABLE_ENTITY
  };
  let code = diagnostic["code"]
    .as_str()
    .unwrap_or("package_invalid_manifest")
    .to_owned();
  fail(
    status,
    code,
    format!("Reinstall or relink {id}@{version}"),
    json!({"diagnostics":[diagnostic]}),
  )
}
fn record(app: &App, source: &str, message: &str) {
  if let Ok(logs) = LogStore::new(&app.paths, &app.deployment) {
    let _ = logs.append(source, "info", message);
  }
}

fn record_graph_failure(app: &App, result: &ApiResult) {
  let body = match result {
    Err((StatusCode::FORBIDDEN | StatusCode::UNAUTHORIZED, _)) => return,
    Err((_, Json(body))) => body,
    _ => return,
  };
  if let Ok(logs) = LogStore::new(&app.paths, &app.deployment) {
    let correlation = body["error"]["correlation_id"]
      .as_str()
      .filter(|s| {
        !s.is_empty()
          && *s != crate::runtime::manager::CORRELATION_UNAVAILABLE
          && s.len() <= 128
          && !s.chars().any(char::is_control)
      })
      .map(str::to_owned)
      .or_else(crate::runtime::manager::next_correlation_id);
    let manager_scope = logs
      .manager_scope_id()
      .unwrap_or_else(|| crate::runtime::manager::manager_session_id().to_owned());
    let diagnostics = &body["error"]["details"]["diagnostics"];
    let empty = [Value::Null];
    for diagnostic in diagnostics
      .as_array()
      .filter(|items| !items.is_empty())
      .map_or(empty.as_slice(), Vec::as_slice)
    {
      let mut fields = serde_json::Map::new();
      if let Some(code) = diagnostic["code"].as_str().filter(|s| s.len() <= 256) {
        fields.insert("diagnostic_code".into(), json!(code));
      }
      if let Some(path) = diagnostic["path"]
        .as_str()
        .filter(|s| s.len() <= 256 && !s.chars().any(char::is_control))
      {
        fields.insert("diagnostic_path".into(), json!(path));
      }
      if let Some(message) = diagnostic["message"]
        .as_str()
        .filter(|s| s.len() <= 512 && !s.chars().any(char::is_control))
      {
        fields.insert("diagnostic_message".into(), json!(message));
      }
      if let Some(stage) = diagnostic["stage"].as_str().filter(|s| s.len() <= 64) {
        fields.insert("diagnostic_stage".into(), json!(stage));
      }
      let node_path = diagnostic["path"]
        .as_str()
        .and_then(|path| path.strip_prefix("/nodes/"))
        .and_then(|path| path.split('/').next())
        .map(|path| path.replace("~1", "/").replace("~0", "~"));
      let _ = logs.append_event_context(
        "isos",
        "error",
        "deployment_preflight_failed",
        "Deployment configuration was rejected",
        crate::runtime::logs::LogContext {
          run_id: Some(&manager_scope),
          correlation_id: correlation.as_deref(),
          node_path: node_path.as_deref(),
          fields: Value::Object(fields),
        },
      );
    }
  }
}
fn record_package(
  app: &App,
  level: &str,
  code: &str,
  id: &str,
  version: &str,
  receipt: Option<&packages::Receipt>,
) {
  if let Ok(logs) = LogStore::new(&app.paths, &app.deployment) {
    let correlation = crate::runtime::manager::next_correlation_id();
    let manager_scope = logs
      .manager_scope_id()
      .unwrap_or_else(|| crate::runtime::manager::manager_session_id().to_owned());
    let _ = logs.append_event_context(
      "packages",
      level,
      code,
      if level == "error" {
        "Package verification or installation failed"
      } else {
        "Verified package release recorded"
      },
      crate::runtime::logs::LogContext {
        run_id: Some(&manager_scope),
        correlation_id: correlation.as_deref(),
        node_path: None,
        fields: json!({"package_id":id,"package_version":version,
                "package_uuid":receipt.and_then(|receipt| receipt.package_uuid.as_deref()),
                "source_commit":receipt.and_then(|receipt| receipt.source_commit.as_deref()),
                "asset_sha256":receipt.and_then(|receipt| receipt.asset_sha256.as_deref()),
                "release_sha256":receipt.and_then(|receipt| receipt.release_sha256.as_deref()),
                "payload_sha256":receipt.and_then(|receipt| receipt.payload_sha256.as_deref()),
                "source_kind":receipt.and_then(|receipt| receipt.source_kind.as_deref())}),
      },
    );
  }
}
fn revision(bytes: &[u8]) -> String {
  hex::encode(Sha256::digest(bytes))
}

use routes::graph::*;

use routes::catalog::*;

use routes::presentations::*;

use routes::package_handlers::*;

use routes::runtime::*;

pub fn serve(
  paths: Paths,
  deployment: String,
  owners: crate::runtime::owners::owner_services::SharedOwners,
  bundled_ui: Option<PathBuf>,
) -> Result<()> {
  paths.prepare()?;
  let logs = LogStore::new(&paths, &deployment)?;
  let app = Arc::new(App { paths, deployment });
  let mut router =
    router(app)
      .layer(axum::Extension(owners))
      .layer(middleware::from_fn_with_state(
        (logs.clone(), "http_request"),
        log_request,
      ));
  let has_bundled_ui = bundled_ui.is_some();
  if let Some(directory) = bundled_ui {
    let workbench = workbench_router(directory)?.layer(middleware::from_fn_with_state(
      (logs.clone(), "ui_request"),
      log_request,
    ));
    router = mount_workbench(router, workbench);
  }
  let runtime = tokio::runtime::Builder::new_multi_thread()
    .enable_all()
    .build()?;
  runtime.block_on(async {
    let address: SocketAddr = format!("127.0.0.1:{}", local_port()?).parse()?;
    let listener = tokio::net::TcpListener::bind(address)
      .await
      .context("bind IsOS loopback API")?;
    logs.append_event("isos", "info", "http_listening", "IsOS API listening")?;
    if has_bundled_ui {
      logs.append_event("isos", "info", "ui_listening", "IsOS workbench listening")?;
    }
    axum::serve(listener, router)
      .with_graceful_shutdown(async {
        while !crate::app::foreground::INTERRUPTED.load(std::sync::atomic::Ordering::SeqCst) {
          tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
      })
      .await?;
    Ok(())
  })
}

async fn log_request(
  State((logs, code)): State<(LogStore, &'static str)>,
  request: Request<Body>,
  next: Next,
) -> Response {
  let method = request.method().as_str().to_owned();
  // Matched route patterns omit user-controlled path segments and query data.
  let route = request
    .extensions()
    .get::<MatchedPath>()
    .map(MatchedPath::as_str)
    .unwrap_or("unmatched")
    .to_owned();
  let started = Instant::now();
  let response = next.run(request).await;
  let status = response.status().as_u16();
  let level = if status >= 500 {
    "error"
  } else if status >= 400 {
    "warn"
  } else {
    "debug"
  };
  if status >= 400
    && let Err(error) = logs.append_diagnostic(
      level,
      "http_request_failed",
      &format!("HTTP {method} {route} returned {status}"),
    )
  {
    eprintln!("isos HTTP diagnostic sink failed: {error:#}");
  }
  if let Err(error) = logs.append_event_context(
    "isos",
    level,
    code,
    "IsOS HTTP request completed",
    crate::runtime::logs::LogContext {
      run_id: None,
      correlation_id: None,
      node_path: None,
      fields: json!({
        "log_kind": if status < 400 {"flow"} else {"status"},
        "stream_id": format!("{method} {route}"),
        "method": method,
        "route": route,
        "status": status,
        "duration_ms": started.elapsed().as_millis().min(u64::MAX as u128) as u64,
      }),
    },
  ) {
    eprintln!("isos HTTP event sink failed: {error:#}");
  }
  response
}

fn mount_workbench(api: Router, workbench: Router) -> Router {
  api.merge(workbench).route(
    "/api/{*unmatched}",
    axum::routing::any(|| async { StatusCode::NOT_FOUND }),
  )
}

fn workbench_router(directory: PathBuf) -> Result<Router> {
  let index = directory.join("index.html");
  anyhow::ensure!(index.is_file(), "selected IsosUI index.html is missing");
  let api_origin = local_origin()?;
  let files = ServeDir::new(directory).fallback(ServeFile::new(index));
  Ok(
    Router::new()
      .route(
        "/isosui-runtime.json",
        get(move || {
          let api_origin = api_origin.clone();
          async move { Json(json!({"api_origin": api_origin})) }
        }),
      )
      .fallback_service(files),
  )
}

pub fn serve_ui(directory: PathBuf, logs: LogStore) -> Result<()> {
  let router = workbench_router(directory)?.layer(middleware::from_fn_with_state(
    (logs.clone(), "ui_request"),
    log_request,
  ));
  let runtime = tokio::runtime::Builder::new_multi_thread()
    .enable_all()
    .build()?;
  runtime.block_on(async {
    let address: SocketAddr = format!("127.0.0.1:{}", ui_port()?).parse()?;
    let listener = tokio::net::TcpListener::bind(address)
      .await
      .context("bind IsosUI loopback server")?;
    logs.append_event("isos", "info", "ui_listening", "IsOS workbench listening")?;
    axum::serve(listener, router)
      .with_graceful_shutdown(async {
        while !crate::app::foreground::INTERRUPTED.load(std::sync::atomic::Ordering::SeqCst) {
          tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
      })
      .await?;
    Ok(())
  })
}
mod routes;
use routes::router;

#[cfg(test)]
mod tests {
  use super::*;
  use axum::body::to_bytes;
  use tower::ServiceExt;

  use std::io::{BufRead, BufReader};
  use std::os::unix::net::UnixListener;
  use std::time::{Duration, Instant};

  #[tokio::test]
  async fn health_preserves_owner_identity_when_owner_probe_fails() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    for key in ["ei", "eos-primary"] {
      // A socket pathname can be present before a service is ready or after failure.
      drop(UnixListener::bind(paths.runtime.join(format!("{key}-owner.sock"))).unwrap());
    }
    let app = Arc::new(App {
      paths,
      deployment: "default".into(),
    });
    let request = Request::builder()
      .uri("/api/isos/v1/system/health")
      .header(header::HOST, "127.0.0.1:17000")
      .body(Body::empty())
      .unwrap();
    let response = router(app).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), 1_000_000).await.unwrap();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    let owners = body["data"]["owners"].as_array().unwrap();
    assert_eq!(owners.len(), 2);
    for (owner, (key, core)) in owners.iter().zip([("ei", "ei"), ("eos-primary", "eos")]) {
      assert_eq!(owner["id"], key);
      assert_eq!(owner["core"], core);
      assert_eq!(owner["state"], "unavailable");
      assert!(!owner["reason"].as_str().unwrap().is_empty());
    }
  }

  #[tokio::test]
  async fn http_log_records_matched_route_without_query_values() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let logs = LogStore::new(&paths, "default").unwrap().with_policy(
      island_foundation::logging::LogPolicy {
        level: "debug".into(),
        detail: "verbose".into(),
        ..Default::default()
      },
    );
    let app = Arc::new(App {
      paths,
      deployment: "default".into(),
    });
    let request = Request::builder()
      .uri("/api/isos/v1/system/health?secret=never-log-this")
      .header(header::HOST, "127.0.0.1:17000")
      .body(Body::empty())
      .unwrap();
    let response = router(app)
      .layer(middleware::from_fn_with_state(
        (logs.clone(), "http_request"),
        log_request,
      ))
      .oneshot(request)
      .await
      .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let text = fs::read_to_string(logs.root().join("isos.jsonl")).unwrap();
    let event: Value = serde_json::from_str(text.lines().last().unwrap()).unwrap();
    assert_eq!(event["event_code"], "http_request");
    assert_eq!(event["fields"]["route"], "/api/isos/v1/system/health");
    assert!(!text.contains("never-log-this"));
  }

  #[tokio::test]
  async fn presentation_request_rejects_unregistered_or_ambiguous_method() {
    let app = Arc::new(App {
      paths: Paths {
        config: PathBuf::from("/tmp/isos-presentation-test/config"),
        data: PathBuf::from("/tmp/isos-presentation-test/data"),
        runtime: PathBuf::from("/tmp/isos-presentation-test/run"),
        qualification_projection: None,
      },
      deployment: "default".into(),
    });
    let request = Request::builder()
      .method(Method::POST)
      .uri("/api/isos/v1/presentations/select")
      .header(header::HOST, "127.0.0.1:17000")
      .header(header::CONTENT_TYPE, "application/json")
      .body(Body::from(
        json!({"schema_version":"0.1.0","node_path":"eos/interface/camera/front",
                    "port":"frame","accept":["image","image"],"run_id":"r_test",
                    "graph_revision":"a".repeat(64)})
        .to_string(),
      ))
      .unwrap();
    let response = router(app).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body: Value =
      serde_json::from_slice(&to_bytes(response.into_body(), 1_000_000).await.unwrap()).unwrap();
    assert_eq!(body["schema_version"], "0.1.0");
    assert_eq!(body["error"]["code"], "invalid_request");
  }

  #[tokio::test(flavor = "current_thread")]
  async fn stalled_manager_status_returns_503_without_blocking_http_worker() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let listener = UnixListener::bind(paths.socket()).unwrap();
    let server = std::thread::spawn(move || {
      let (stream, _) = listener.accept().unwrap();
      let mut reader = BufReader::new(stream);
      let mut line = String::new();
      reader.read_line(&mut line).unwrap();
      assert!(line.contains("deployment_status"));
      std::thread::sleep(Duration::from_millis(2300));
    });
    let app = Arc::new(App {
      paths,
      deployment: "default".into(),
    });
    let request = Request::builder()
      .uri("/api/isos/v1/runtime/process-status")
      .header(header::HOST, "127.0.0.1:17000")
      .body(Body::empty())
      .unwrap();
    let started = Instant::now();
    let response = router(app).oneshot(request);
    tokio::pin!(response);
    assert!(
      tokio::time::timeout(Duration::from_millis(50), &mut response)
        .await
        .is_err()
    );
    assert!(started.elapsed() < Duration::from_millis(500));
    let response = response.await;
    assert!(started.elapsed() >= Duration::from_secs(2));
    let response = response.unwrap();
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    let body: Value =
      serde_json::from_slice(&to_bytes(response.into_body(), 1_000_000).await.unwrap()).unwrap();
    assert_eq!(body["error"]["message"], "process status is unavailable");
    server.join().unwrap();
  }

  #[test]
  fn graph_failure_event_keeps_structured_path_and_manager_session() {
    let temp = tempfile::tempdir().unwrap();
    let app = App {
      paths: Paths {
        config: temp.path().join("config"),
        data: temp.path().join("data"),
        runtime: temp.path().join("run"),
        qualification_projection: None,
      },
      deployment: "default".into(),
    };
    let result = Err((
      StatusCode::UNPROCESSABLE_ENTITY,
      Json(json!({"ok":false,"error":{"details":{"diagnostics":[
          {"code":"unsupported_core","path":"/cores/evil","message":"unsupported core evil"},
          {"code":"invalid_graph","path":"/nodes","message":"invalid nodes"}
      ]}}})),
    ));
    record_graph_failure(&app, &result);
    let lines = LogStore::new(&app.paths, "default")
      .unwrap()
      .read("isos", None, 10)
      .unwrap();
    let event = &lines["lines"][0];
    let second = &lines["lines"][1];
    assert_eq!(second["fields"]["diagnostic_path"], "/nodes");
    assert_eq!(second["correlation_id"], event["correlation_id"]);
    assert_eq!(event["event_code"], "deployment_preflight_failed");
    assert_eq!(
      event["run_id"],
      crate::runtime::manager::manager_session_id()
    );
    assert_eq!(event["fields"]["diagnostic_code"], "unsupported_core");
    assert_eq!(event["fields"]["diagnostic_path"], "/cores/evil");
    assert_eq!(
      event["fields"]["diagnostic_message"],
      "unsupported core evil"
    );
    record_graph_failure(
      &app,
      &Err((
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(
          json!({"ok":false,"error":{"correlation_id":"request-42","details":{"diagnostics":[
            {"code":"invalid_graph","path":"/cores/ei","message":"graph requires the ei core"}
          ]}}}),
        ),
      )),
    );
    let lines = LogStore::new(&app.paths, "default")
      .unwrap()
      .read("isos", None, 10)
      .unwrap();
    assert_eq!(lines["lines"][2]["correlation_id"], "request-42");
    assert_eq!(
      lines["lines"][2]["fields"]["diagnostic_message"],
      "graph requires the ei core"
    );
    record_graph_failure(
      &app,
      &Err((
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(json!({"ok":false,"error":{"details":{"diagnostics":[
            {"code":"unsupported_core","path":"/cores/bad\nkey"}
        ]}}})),
      )),
    );
    let lines = LogStore::new(&app.paths, "default")
      .unwrap()
      .read("isos", None, 10)
      .unwrap();
    assert_eq!(
      lines["lines"][3]["event_code"],
      "deployment_preflight_failed"
    );
    assert!(lines["lines"][3]["fields"]["diagnostic_path"].is_null());
    record_graph_failure(
      &app,
      &Err(err(
        StatusCode::FORBIDDEN,
        "cross-site request requires Origin",
      )),
    );
    assert_eq!(
      LogStore::new(&app.paths, "default")
        .unwrap()
        .read("isos", None, 10)
        .unwrap()["lines"]
        .as_array()
        .unwrap()
        .len(),
      4
    );
  }

  #[tokio::test]
  async fn core_setup_api_rejects_unknown_role_and_missing_graph() {
    for (route, expected) in [
      (
        "/api/isos/v1/cores/setup/other/catalog",
        StatusCode::NOT_FOUND,
      ),
      (
        "/api/isos/v1/cores/setup/eos/validate",
        StatusCode::BAD_REQUEST,
      ),
    ] {
      let request = Request::builder()
        .uri(route)
        .header(header::HOST, "127.0.0.1:17000")
        .body(Body::empty())
        .unwrap();
      let response = test_router().oneshot(request).await.unwrap();
      assert_eq!(response.status(), expected);
    }
  }

  #[tokio::test]
  #[ignore = "requires ISOS_TEST_UNIFIED_HOME and ISOS_TEST_UNIFIED_GRAPH_PATH"]
  async fn fresh_unified_http_apply_publishes_and_rejects_stale_revision() {
    let home = PathBuf::from(std::env::var("ISOS_TEST_UNIFIED_HOME").unwrap());
    let graph_path = PathBuf::from(std::env::var("ISOS_TEST_UNIFIED_GRAPH_PATH").unwrap());
    assert!(home.is_absolute() && graph_path.is_absolute());
    let app = Arc::new(App {
      paths: Paths {
        config: home.join("config"),
        data: home.join("data"),
        runtime: home.join("run"),
        qualification_projection: None,
      },
      deployment: "default".into(),
    });
    let saved_path = app.paths.node_graph_path("default");
    assert!(
      !saved_path.exists(),
      "fresh writer test needs no saved graph"
    );
    let candidate = fs::read(graph_path).unwrap();
    let graph: Value = serde_json::from_slice(&candidate).unwrap();
    assert_eq!(graph["version"], graph_contract::SAVED_VERSION);
    config::atomic_write(&app.paths.graph_pool_path("demo"), &candidate).unwrap();
    let revision = graph_contract::revision(&candidate);
    let request = Request::builder()
      .method(Method::PUT)
      .uri("/api/isos/v1/graph")
      .header(header::HOST, "127.0.0.1:17000")
      .header(header::CONTENT_TYPE, "application/json")
      .body(Body::from(
        serde_json::to_vec(
          &json!({"schema_version":"0.1.0","pool_name":"demo","revision":revision}),
        )
        .unwrap(),
      ))
      .unwrap();
    let response = router(app.clone()).oneshot(request).await.unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), 1_000_000).await.unwrap();
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    assert!(app.paths.graph_binding_path("default").is_file());
    let published = fs::read(app.paths.node_graph_path("default")).unwrap();
    assert_eq!(published, candidate);
    let saved = graph_contract::parse(&published).unwrap();
    let generation = crate::domain::graph::generated::selected(
      &app.paths,
      "default",
      &saved.value,
      &saved.revision,
      None,
    )
    .unwrap()
    .unwrap();
    assert!(generation.join("eos-primary/graph.json").is_file());
    let request = Request::builder()
      .method(Method::PUT)
      .uri("/api/isos/v1/graph")
      .header(header::HOST, "127.0.0.1:17000")
      .header(header::CONTENT_TYPE, "application/json")
      .body(Body::from(
        serde_json::to_vec(
          &json!({"schema_version":"0.1.0","pool_name":"demo","revision":"0".repeat(64),"graph":{}}),
        )
        .unwrap(),
      ))
      .unwrap();
    let apply_path = app.paths.graph_pool_path("demo");
    let response = router(app).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::CONFLICT);
    assert_eq!(fs::read(apply_path).unwrap(), published);
  }

  #[tokio::test]
  async fn apply_requires_registered_node_profiles() {
    let temp = tempfile::tempdir().unwrap();
    let app = Arc::new(App {
      paths: Paths {
        config: temp.path().join("config"),
        data: temp.path().join("data"),
        runtime: temp.path().join("run"),
        qualification_projection: None,
      },
      deployment: "default".into(),
    });
    let mut graph = crate::domain::graph::starter::test_draft(&app.paths, "default").unwrap();
    assert!(graph["cores"]["ei"].is_object());
    assert!(graph["cores"]["eos"].is_object());
    assert!(
      graph
        .pointer("/cores/isos/layers/process/groups/component/nodes/ei")
        .is_none()
    );
    graph["cores"]["ei"]["layers"]["system"]["groups"]["transfer"]["nodes"]["trigger"]["node_type"] =
      json!("ei.system.transfer.unregistered@v0.2");
    let graph = graph_contract::to_flat(&graph).unwrap();
    let path = app.paths.node_graph_path("default");
    let saved = serde_json::to_vec_pretty(&graph).unwrap();
    config::atomic_write(&path, &saved).unwrap();
    config::atomic_write(&app.paths.graph_pool_path("candidate"), &saved).unwrap();
    let revision = graph_contract::revision(&saved);
    let apply = Request::builder()
      .method(Method::PUT)
      .uri("/api/isos/v1/graph")
      .header(header::HOST, "127.0.0.1:17000")
      .header(header::CONTENT_TYPE, "application/json")
      .body(Body::from(
        serde_json::to_vec(
          &json!({"schema_version":"0.1.0","pool_name":"candidate","revision":revision,"graph":graph}),
        )
        .unwrap(),
      ))
      .unwrap();
    let inline = Request::builder()
      .method(Method::PUT)
      .uri("/api/isos/v1/graph")
      .header(header::HOST, "127.0.0.1:17000")
      .header(header::CONTENT_TYPE, "application/json")
      .body(Body::from(
        json!({"schema_version":"0.1.0","revision":revision,"graph":graph}).to_string(),
      ))
      .unwrap();
    let response = router(app.clone()).oneshot(inline).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let response = router(app).oneshot(apply).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(fs::read(path).unwrap(), saved);
  }

  fn test_router() -> Router {
    router(Arc::new(App {
      paths: Paths {
        config: PathBuf::from("/tmp/isos-test/config"),
        data: PathBuf::from("/tmp/isos-test/data"),
        runtime: PathBuf::from("/tmp/isos-test/run"),
        qualification_projection: None,
      },
      deployment: "default".into(),
    }))
  }

  #[tokio::test]
  async fn bundled_workbench_and_fenced_api_share_the_loopback_listener() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
      directory.path().join("index.html"),
      "<title>Workbench</title>",
    )
    .unwrap();
    let workbench = workbench_router(directory.path().to_path_buf()).unwrap();
    let router = mount_workbench(test_router(), workbench);
    let host = format!("127.0.0.1:{}", local_port().unwrap());
    for (path, origin, expected) in [
      ("/en/isos", None, StatusCode::OK),
      ("/isosui-runtime.json", None, StatusCode::OK),
      (
        "/api/isos/v1/system/version",
        Some(format!("http://{host}")),
        StatusCode::OK,
      ),
      (
        "/api/isos/v1/system/version",
        Some("https://example.invalid".into()),
        StatusCode::FORBIDDEN,
      ),
      ("/api/isos/v1/missing", None, StatusCode::NOT_FOUND),
    ] {
      let mut request = Request::builder().uri(path).header(header::HOST, &host);
      if let Some(origin) = origin {
        request = request.header(header::ORIGIN, origin);
      }
      let response = router
        .clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
      assert_eq!(response.status(), expected, "{path}");
      if path == "/isosui-runtime.json" {
        let payload = to_bytes(response.into_body(), 4096).await.unwrap();
        let runtime: Value = serde_json::from_slice(&payload).unwrap();
        assert_eq!(runtime["api_origin"], format!("http://{host}"));
      }
    }
  }

  #[tokio::test]
  async fn obsolete_component_and_build_routes_are_absent() {
    for route in [
      "/api/isos/v2/graph",
      "/api/isos/v2/graph/validate",
      "/api/isos/v1/profiles",
      "/api/isos/v1/config/eos/describe",
      "/api/isos/v1/build-binaries",
      "/api/isos/v1/build-binaries/select",
    ] {
      let request = Request::builder()
        .uri(route)
        .header(header::HOST, "127.0.0.1:17000")
        .body(Body::empty())
        .unwrap();
      let response = test_router().oneshot(request).await.unwrap();
      assert_eq!(response.status(), StatusCode::NOT_FOUND, "{route}");
    }
  }

  #[tokio::test]
  async fn categorized_logs_return_bounded_cursor_envelope() {
    let temp = tempfile::tempdir().unwrap();
    let app = Arc::new(App {
      paths: Paths {
        config: temp.path().join("config"),
        data: temp.path().join("data"),
        runtime: temp.path().join("run"),
        qualification_projection: None,
      },
      deployment: "default".into(),
    });
    let store = LogStore::new(&app.paths, "default").unwrap();
    store.append("isos", "info", "ready").unwrap();
    for (route, expected) in [
      (
        "/api/isos/v1/runtime/logs?source=isos&limit=1",
        StatusCode::OK,
      ),
      (
        "/api/isos/v1/runtime/logs?source=isos&limit=201",
        StatusCode::BAD_REQUEST,
      ),
      (
        "/api/isos/v1/runtime/logs?source=..%2Fsecret",
        StatusCode::BAD_REQUEST,
      ),
    ] {
      let request = Request::builder()
        .uri(route)
        .header(header::HOST, "127.0.0.1:17000")
        .body(Body::empty())
        .unwrap();
      let response = router(app.clone()).oneshot(request).await.unwrap();
      assert_eq!(response.status(), expected);
      if expected == StatusCode::OK {
        let bytes = to_bytes(response.into_body(), 1_000_000).await.unwrap();
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["data"]["lines"][0]["message"], "ready");
        assert_eq!(
          body["data"]["lines"][0]["source"],
          "isos.runtime.isos.event@aether-v0.2.2"
        );
        assert!(body["data"]["next_cursor"].is_string());
      }
    }
  }

  #[tokio::test]
  async fn current_logs_preserve_typed_errors_and_source_filter() {
    let temp = tempfile::tempdir().unwrap();
    let app = Arc::new(App {
      paths: Paths {
        config: temp.path().join("config"),
        data: temp.path().join("data"),
        runtime: temp.path().join("run"),
        qualification_projection: None,
      },
      deployment: "default".into(),
    });
    let store = LogStore::new(&app.paths, "default").unwrap();
    let run = "rhttp1";
    store.publish_run(run).unwrap();
    store
      .append_event_context(
        "isos",
        "info",
        "deployment_ready",
        "ready",
        crate::runtime::logs::LogContext {
          run_id: Some(run),
          correlation_id: None,
          node_path: None,
          fields: json!({}),
        },
      )
      .unwrap();
    for (route, status, code) in [
      ("/api/isos/v1/runtime/logs?view=current", StatusCode::OK, ""),
      (
        "/api/isos/v1/runtime/logs?view=current&cursor=123:456",
        StatusCode::BAD_REQUEST,
        "log_cursor_invalid",
      ),
      (
        "/api/isos/v1/runtime/logs?view=current&node_path=bad",
        StatusCode::BAD_REQUEST,
        "log_node_path_invalid",
      ),
      (
        "/api/isos/v1/runtime/logs?view=other",
        StatusCode::BAD_REQUEST,
        "log_view_invalid",
      ),
      ("/api/isos/v1/runtime/logs?source=isos", StatusCode::OK, ""),
    ] {
      let request = Request::builder()
        .uri(route)
        .header(header::HOST, "127.0.0.1:17000")
        .body(Body::empty())
        .unwrap();
      let response = router(app.clone()).oneshot(request).await.unwrap();
      assert_eq!(response.status(), status, "{route}");
      let body: Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 1_000_000).await.unwrap()).unwrap();
      if code.is_empty() && route.contains("view=current") {
        assert_eq!(body["data"]["lines"][0]["event_code"], "deployment_ready");
        assert!(
          body["data"]["next_cursor"]
            .as_str()
            .unwrap()
            .starts_with("lf2.")
        );
      } else if !code.is_empty() {
        assert_eq!(body["error"]["details"]["diagnostics"][0]["code"], code);
      }
    }
  }

  #[tokio::test]
  async fn logs_filter_level_and_default_to_unified_stream() {
    let temp = tempfile::tempdir().unwrap();
    let app = Arc::new(App {
      paths: Paths {
        config: temp.path().join("config"),
        data: temp.path().join("data"),
        runtime: temp.path().join("run"),
        qualification_projection: None,
      },
      deployment: "default".into(),
    });
    let store = LogStore::new(&app.paths, "default").unwrap();
    let path = store.root().join("eos.jsonl");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let run_id = store.manager_scope_id().unwrap();
    fs::write(&path, format!("{}\n{}\n",
      json!({"timestamp":"2026-11-09T09:00:00Z","level":"info","source":"eos.owner_service.rs@aether-v0.2.2","event_code":"diagnostic_message","message":"ready","run_id":run_id}),
      json!({"timestamp":"2026-11-09T09:00:01Z","level":"error","source":"eos.owner_service.rs@aether-v0.2.2","event_code":"diagnostic_message","message":"failed","run_id":run_id})
    )).unwrap();
    for (route, status, expected) in [
      (
        "/api/isos/v1/runtime/logs?source=eos&level=warn",
        StatusCode::OK,
        "failed",
      ),
      (
        "/api/isos/v1/runtime/logs?source=eos&level=verbose",
        StatusCode::BAD_REQUEST,
        "",
      ),
    ] {
      let request = Request::builder()
        .uri(route)
        .header(header::HOST, "127.0.0.1:17000")
        .body(Body::empty())
        .unwrap();
      let response = router(app.clone()).oneshot(request).await.unwrap();
      assert_eq!(response.status(), status);
      if status == StatusCode::OK {
        let bytes = to_bytes(response.into_body(), 1_000_000).await.unwrap();
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["data"]["lines"].as_array().unwrap().len(), 1);
        let line = &body["data"]["lines"][0];
        assert_eq!(
          line["message"].as_str().or_else(|| line.as_str()),
          Some(expected)
        );
      }
    }
    let request = Request::builder()
      .uri("/api/isos/v1/runtime/logs?limit=2")
      .header(header::HOST, "127.0.0.1:17000")
      .body(Body::empty())
      .unwrap();
    let response = router(app).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), 1_000_000).await.unwrap();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["data"]["lines"].as_array().unwrap().len(), 2);
  }

  #[tokio::test]
  async fn first_node_graph_read_returns_editable_v1_draft() {
    let temp = tempfile::tempdir().unwrap();
    let app = Arc::new(App {
      paths: Paths {
        config: temp.path().join("config"),
        data: temp.path().join("data"),
        runtime: temp.path().join("run"),
        qualification_projection: None,
      },
      deployment: "default".into(),
    });
    let request = Request::builder()
      .uri("/api/isos/v1/graph")
      .header(header::HOST, "127.0.0.1:17000")
      .header(header::ORIGIN, "https://www.os-island.com")
      .body(Body::empty())
      .unwrap();
    let response = router(app).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), 1_000_000).await.unwrap();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["data"]["revision"], "");
    assert_eq!(
      body["data"]["graph"]["version"],
      graph_contract::SAVED_VERSION
    );
  }

  #[tokio::test]
  async fn new_graph_rejects_obsolete_disk_demo_without_changing_it() {
    let temp = tempfile::tempdir().unwrap();
    let app = Arc::new(App {
      paths: Paths {
        config: temp.path().join("config"),
        data: temp.path().join("data"),
        runtime: temp.path().join("run"),
        qualification_projection: None,
      },
      deployment: "default".into(),
    });
    let old = br#"{"version":"0.1.0","cores":{"eos":{}}}"#;
    let path = app.paths.node_graph_path("default");
    config::atomic_write(&path, old).unwrap();
    let request = Request::builder()
      .uri("/api/isos/v1/graph/new")
      .header(header::HOST, "127.0.0.1:17000")
      .header(header::ORIGIN, "https://www.os-island.com")
      .body(Body::empty())
      .unwrap();
    let response = router(app).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(fs::read(path).unwrap(), old);
  }

  #[tokio::test]
  async fn home_reports_missing_package_and_graph() {
    let temp = tempfile::tempdir().unwrap();
    let app = Arc::new(App {
      paths: Paths {
        config: temp.path().join("config"),
        data: temp.path().join("data"),
        runtime: temp.path().join("run"),
        qualification_projection: None,
      },
      deployment: "default".into(),
    });
    for route in ["/api/isos/v1/packages", "/api/isos/v1/cores/setup-status"] {
      let request = Request::builder()
        .uri(route)
        .header(header::HOST, "127.0.0.1:17000")
        .header(header::ORIGIN, "https://www.os-island.com")
        .body(Body::empty())
        .unwrap();
      let response = router(app.clone()).oneshot(request).await.unwrap();
      assert_eq!(response.status(), StatusCode::OK);
      let bytes = to_bytes(response.into_body(), 1_000_000).await.unwrap();
      let body: Value = serde_json::from_slice(&bytes).unwrap();
      if route.ends_with("packages") {
        assert_eq!(body["data"]["installed"], json!([]));
      } else {
        assert_eq!(body["data"]["ready"], false);
        assert!(body["data"]["issues"].as_array().unwrap().len() >= 2);
      }
    }
  }

  #[tokio::test]
  async fn package_catalog_routes_validate_requests_before_network_access() {
    let temp = tempfile::tempdir().unwrap();
    let app = Arc::new(App {
      paths: Paths {
        config: temp.path().join("config"),
        data: temp.path().join("data"),
        runtime: temp.path().join("run"),
        qualification_projection: None,
      },
      deployment: "default".into(),
    });
    for (route, admitted_status) in [
      (
        "/api/isos/v1/packages?include_uuid_store=true",
        StatusCode::OK,
      ),
      (
        "/api/isos/v1/packages/catalog?q=camera&limit=51",
        StatusCode::BAD_REQUEST,
      ),
      (
        "/api/isos/v1/packages/catalog/release?id=vendor%2Fcamera&version=source",
        StatusCode::BAD_REQUEST,
      ),
      (
        "/api/isos/v1/packages/index?source=unknown",
        StatusCode::SERVICE_UNAVAILABLE,
      ),
      (
        "/api/isos/v1/packages/index/release?source=lab&id=vendor%2Fcamera&version=latest",
        StatusCode::BAD_REQUEST,
      ),
    ] {
      for (origin, expected) in [
        ("https://example.org", StatusCode::FORBIDDEN),
        ("https://www.os-island.com", admitted_status),
      ] {
        let request = Request::builder()
          .uri(route)
          .header(header::HOST, "127.0.0.1:17000")
          .header(header::ORIGIN, origin)
          .body(Body::empty())
          .unwrap();
        let response = router(app.clone()).oneshot(request).await.unwrap();
        assert_eq!(response.status(), expected);
      }
    }
    assert!(!app.paths.data.exists());
  }

  #[tokio::test]
  async fn signed_center_routes_fence_alias_install_and_inventory_to_approved_storage() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use ring::{
      rand::SystemRandom,
      signature::{Ed25519KeyPair, KeyPair},
    };

    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    fs::create_dir(&paths.config).unwrap();
    fs::create_dir_all(paths.data.join("package-indices")).unwrap();
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    let key = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
    fs::write(
      paths.config.join("package-centers.toml"),
      format!(
        "[[sources]]
id = \"lab\"
url = \"https://registry.invalid\"
public_key = \"{}\"
namespaces = [\"lab\"]
index_schema = 2
",
        hex::encode(key.public_key())
      ),
    )
    .unwrap();
    let now = chrono::Utc::now().timestamp();
    let platform = crate::domain::registry::release::Platform::current();
    let archive = temp.path().join("tool.tar.gz");
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
      fs::File::create(&archive).unwrap(),
      flate2::Compression::fast(),
    ));
    let uuid = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";
    let lineage =
      json!({"contract":"isos.package-lineage.v1","id":"lab/tool","version":"1.0.0","uuid":uuid})
        .to_string();
    let text = json!({"en":"ID","cn":"编号"});
    let descriptor =
      json!({"contract":"isos.package-config@v1","schema_version":"0.1.0","sections":[
        {"id":"package","label":text,"description":text,"fields":[
          {"name":"id","type":"string","label":text,"description":text,"required":true}
        ]}
      ]})
      .to_string();
    let template = "[package]\nid = 'lab/tool'\n";
    for (path, bytes) in [
      ("package-lineage.json", lineage.as_bytes()),
      ("config.json", descriptor.as_bytes()),
      ("defaults.toml", template.as_bytes()),
    ] {
      let mut header = tar::Header::new_gnu();
      header.set_size(bytes.len() as u64);
      header.set_mode(0o600);
      header.set_cksum();
      tar.append_data(&mut header, path, bytes).unwrap();
    }
    tar.into_inner().unwrap().finish().unwrap();
    let archive_bytes = fs::read(&archive).unwrap();
    let manifest = json!({
      "contract":"isos.package@v1","schema_version":"0.2.3","id":"lab/tool","version":"1.0.0","kind":"component",
      "source_commit":"a".repeat(40),"node_contributions":{},
      "contracts":["isos.package-lineage.v1",format!("isos.package-uuid.{uuid}")],
      "package_config":{
        "descriptor":"config.json","descriptor_sha256":hex::encode(Sha256::digest(descriptor.as_bytes())),
        "template":"defaults.toml","template_sha256":hex::encode(Sha256::digest(template.as_bytes()))
      },"assets":[{
        "os":platform.os,"arch":platform.arch,"size_bytes":archive_bytes.len(),"sha256":hex::encode(Sha256::digest(archive_bytes)),
        "url":"https://github.com/lab/tool/releases/download/v1.0.0/tool.tar.gz"
      }]
    });
    let payload = serde_json::to_vec(&json!({
      "schema_version":2,"source_id":"lab","revision":3,"generated_at":now,"expires_at":now+3600,
      "package_names":[{"uuid":uuid,"current_id":"lab/tool",
        "names":["lab/previous","lab/tool"],"releases":[{"id":"lab/tool","version":"1.0.0"}]}],
      "releases":[manifest]
    }))
    .unwrap();
    fs::write(
      paths.data.join("package-indices/lab.v2.json"),
      serde_json::to_vec(&json!({"success":true,"data":{
        "algorithm":"ed25519","key_id":hex::encode(Sha256::digest(key.public_key())),
        "payload":STANDARD.encode(&payload),"signature":STANDARD.encode(key.sign(&payload))
      }}))
      .unwrap(),
    )
    .unwrap();
    let app = Arc::new(App {
      paths,
      deployment: "default".into(),
    });
    let post = |route: &str, body: Value| {
      Request::builder()
        .method(Method::POST)
        .uri(route)
        .header(header::HOST, "127.0.0.1:17000")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
    };
    let preview = router(app.clone())
      .oneshot(post(
        "/api/isos/v1/packages/preview-download",
        json!({"id":"lab/previous","version":"1.0.0","center":"lab"}),
      ))
      .await
      .unwrap();
    assert_eq!(preview.status(), StatusCode::OK);
    let bytes = to_bytes(preview.into_body(), 1_000_000).await.unwrap();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["data"]["preview"]["plan"]["center"]["source"], "lab");
    assert_eq!(body["data"]["preview"]["plan"]["center"]["revision"], 3);
    assert_eq!(
      body["data"]["preview"]["plan"]["packages"][0]["id"],
      "lab/tool"
    );
    let install = router(app.clone())
      .oneshot(post(
        "/api/isos/v1/packages/install",
        json!({"id":"lab/previous","version":"1.0.0","center":"lab","approval":"old"}),
      ))
      .await
      .unwrap();
    assert_eq!(install.status(), StatusCode::BAD_REQUEST);
    assert!(
      !packages::package_path(&app.paths, "lab/tool", "1.0.0")
        .unwrap()
        .exists()
    );
    let release = serde_json::from_value(manifest).unwrap();
    let canonical = packages::install_local(&app.paths, &release, &archive).unwrap();
    let preview = router(app.clone())
      .oneshot(post(
        "/api/isos/v1/packages/preview-download",
        json!({"id":"lab/previous","version":"1.0.0","center":"lab"}),
      ))
      .await
      .unwrap();
    assert_eq!(preview.status(), StatusCode::OK);
    let body: Value =
      serde_json::from_slice(&to_bytes(preview.into_body(), 1_000_000).await.unwrap()).unwrap();
    let named_approval = body["data"]["preview"]["approval"].as_str().unwrap();
    let installed = router(app.clone()).oneshot(post(
      "/api/isos/v1/packages/install",
      json!({"id":"lab/previous","version":"1.0.0","center":"lab","approval":body["data"]["preview"]["approval"]}),
    )).await.unwrap();
    assert_eq!(installed.status(), StatusCode::OK);
    let body: Value =
      serde_json::from_slice(&to_bytes(installed.into_body(), 1_000_000).await.unwrap()).unwrap();
    assert_eq!(body["data"]["path"], canonical.to_str().unwrap());
    assert!(body["data"].get("uuid_receipt").is_none());
    assert!(
      !packages::package_path(&app.paths, "lab/previous", "1.0.0")
        .unwrap()
        .exists()
    );

    let preview_route = "/api/isos/v1/packages/preview-download";
    let install_route = "/api/isos/v1/packages/install";
    for route in [preview_route, install_route] {
      let mut body = json!({"id":"lab/previous","version":"1.0.0","uuid_store":true});
      if route == install_route {
        body["approval"] = json!(named_approval);
      }
      let response = router(app.clone())
        .oneshot(post(route, body))
        .await
        .unwrap();
      assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
    let selection = json!({"id":"lab/previous","version":"1.0.0","center":"lab","uuid_store":true});
    let preview = router(app.clone())
      .oneshot(post(preview_route, selection.clone()))
      .await
      .unwrap();
    assert_eq!(preview.status(), StatusCode::OK);
    let body: Value =
      serde_json::from_slice(&to_bytes(preview.into_body(), 1_000_000).await.unwrap()).unwrap();
    assert_eq!(body["data"]["preview"]["package_uuid"], uuid);
    assert_eq!(body["data"]["preview"]["plan"]["uuid_store"], true);
    assert_ne!(body["data"]["preview"]["approval"], named_approval);
    let mut request = selection.clone();
    request["approval"] = json!(named_approval);
    let wrong_storage = router(app.clone())
      .oneshot(post(install_route, request))
      .await
      .unwrap();
    assert_eq!(wrong_storage.status(), StatusCode::BAD_REQUEST);
    let slot = packages::identity_store::path(&app.paths, uuid, "1.0.0").unwrap();
    assert!(!slot.exists());

    // Supply the checked archive locally so the assigned slot can be reverified
    // through the public route without a fixture downloader or network access.
    let plan =
      packages::plan::plan_center_store(&app.paths, "lab/previous", "1.0.0", "lab", true, true)
        .unwrap();
    packages::plan::execute_center(
      &app.paths,
      "lab/previous",
      &plan,
      &plan.approval,
      Some(&archive),
    )
    .unwrap();
    let plan =
      packages::plan::plan_center_store(&app.paths, "lab/previous", "1.0.0", "lab", false, true)
        .unwrap();
    let mut request = selection;
    request["approval"] = json!(plan.approval);
    let response = router(app.clone())
      .oneshot(post(install_route, request))
      .await
      .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body: Value =
      serde_json::from_slice(&to_bytes(response.into_body(), 1_000_000).await.unwrap()).unwrap();
    assert_eq!(body["data"]["path"], slot.to_str().unwrap());
    assert_eq!(body["data"]["uuid_receipt"]["package_uuid"], uuid);
    assert_eq!(body["data"]["uuid_receipt"]["configurable"], true);

    let get = |route: &str| {
      Request::builder()
        .uri(route)
        .header(header::HOST, "127.0.0.1:17000")
        .body(Body::empty())
        .unwrap()
    };
    let list_route = "/api/isos/v1/packages?include_uuid_store=true";
    let config_route = format!("/api/isos/v1/packages/config?id={uuid}&version=1.0.0");
    for (route, listed) in [
      ("/api/isos/v1/packages", false),
      (list_route, true),
      (&config_route, false),
    ] {
      let response = router(app.clone()).oneshot(get(route)).await.unwrap();
      assert_eq!(response.status(), StatusCode::OK);
      let data: Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 1_000_000).await.unwrap()).unwrap();
      assert_eq!(data["data"].get("uuid_installed").is_some(), listed);
      if route == config_route {
        assert_eq!(data["data"]["package_uuid"], uuid);
        assert_eq!(data["data"]["values"]["package"]["id"], "lab/tool");
      } else {
        assert_eq!(data["data"]["installed"][0]["schema_version"], 2);
      }
      if listed {
        assert_eq!(
          data["data"]["uuid_installed"][0],
          body["data"]["uuid_receipt"]
        );
      }
    }
    fs::write(slot.join("defaults.toml"), "unexpected change").unwrap();
    let response = router(app.clone()).oneshot(get(list_route)).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let data: Value =
      serde_json::from_slice(&to_bytes(response.into_body(), 1_000_000).await.unwrap()).unwrap();
    assert_eq!(data["data"]["uuid_installed"], json!([]));
    assert_eq!(data["data"]["installed"].as_array().unwrap().len(), 1);
  }

  #[tokio::test]
  #[ignore = "requires configured EI and EOS owner binaries"]
  async fn library_lists_builtin_ei_types_with_no_applied_graph_or_packages() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(temp.path()).unwrap();
    paths.prepare().unwrap();
    crate::domain::graph::starter::create_named_draft(
      &paths,
      "default",
      "demo-mujoco",
      "demo-mujoco",
    )
    .unwrap();
    crate::domain::registry::node_library::build(&paths).unwrap();
    let catalog =
      crate::domain::registry::node_library::selected(&paths, std::iter::empty()).unwrap();
    let routes = catalog["port_routes"].as_array().unwrap();
    for (source, output, target, input) in [(
      "ei.mission.command.execute@v0.2",
      "command",
      "eos.dispatcher.parts.control_remote@v0.2",
      "request",
    )] {
      assert!(
        routes.iter().any(|route| {
          route["source_type"] == source
            && route["output"] == output
            && route["target_type"] == target
            && route["input"] == input
        }),
        "missing published route {source}.{output} to {target}.{input}"
      );
    }

    let app = Arc::new(App {
      paths,
      deployment: "default".into(),
    });
    let request = Request::builder()
      .uri("/api/isos/v1/library/nodes")
      .header(header::HOST, "127.0.0.1:17000")
      .body(Body::empty())
      .unwrap();
    let response = router(app).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body: Value =
      serde_json::from_slice(&to_bytes(response.into_body(), 1_000_000).await.unwrap()).unwrap();
    assert!(
      body["data"]["types"]
        .as_array()
        .unwrap()
        .iter()
        .any(|definition| {
          definition["id"] == "ei.mission.command.execute@v0.2" && definition["package"].is_null()
        })
    );
  }

  #[tokio::test]
  async fn package_check_rejects_stale_saved_graph_before_loading_package() {
    let temp = tempfile::tempdir().unwrap();
    let app = Arc::new(App {
      paths: Paths {
        config: temp.path().join("config"),
        data: temp.path().join("data"),
        runtime: temp.path().join("run"),
        qualification_projection: None,
      },
      deployment: "default".into(),
    });
    app.paths.prepare().unwrap();
    config::atomic_write(
      &app.paths.graph_pool_path("camera-lab"),
      br#"{"version":"0.2.1","robot":{},"cores":{"isos":{"layers":{}}}}"#,
    )
    .unwrap();
    let request = Request::builder()
      .method(Method::POST)
      .uri(format!("/api/isos/v1/packages/config/check?graph=camera-lab&graph_revision={}", "a".repeat(64)))
      .header(header::HOST, "127.0.0.1:17000")
      .header(header::CONTENT_TYPE, "application/json")
      .body(Body::from(json!({"schema_version":"0.1.0","id":"vendor/camera","version":"0.2.3","toml":"[package]\nid = 'vendor/camera'"}).to_string()))
      .unwrap();
    let response = router(app).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::CONFLICT);
  }

  #[tokio::test]
  async fn package_config_draft_validation_is_local_and_field_addressed() {
    let temp = tempfile::tempdir().unwrap();
    let bundle = temp.path().join("bundle");
    fs::create_dir(&bundle).unwrap();
    let app = Arc::new(App {
      paths: Paths {
        config: temp.path().join("config"),
        data: temp.path().join("data"),
        runtime: temp.path().join("run"),
        qualification_projection: None,
      },
      deployment: "default".into(),
    });
    app.paths.prepare().unwrap();
    let label = json!({"en":"Configuration","cn":"配置"});
    let descriptor = json!({
      "contract":"isos.package-config@v1","schema_version":"0.1.0",
      "sections":[
        {"id":"package","label":label,"description":label,"fields":[
          {"name":"id","type":"string","required":true,"label":label,"description":label}
        ]},
        {"id":"services.camera","label":label,"description":label,"fields":[
          {"name":"width","type":"integer","required":true,"min":64,"max":2048,"label":label,"description":label}
        ]}
      ]
    }).to_string();
    let template = "[package]\nid = 'test/camera'\n[services.camera]\nwidth = 1280\n";
    fs::write(bundle.join("descriptor.json"), &descriptor).unwrap();
    fs::write(bundle.join("package.toml"), template).unwrap();
    let platform = crate::domain::registry::release::Platform::current();
    let manifest = json!({
      "contract":"isos.package@v1","schema_version":"0.2.3","id":"test/camera",
      "kind":"component","version":"0.2.3","source_commit":"a".repeat(40),
      "assets":[{"os":platform.os,"arch":platform.arch,
        "url":"https://github.com/test/camera/releases/download/v0.2.3/payload.tar.gz",
        "size_bytes":1,"sha256":"b".repeat(64)}],
      "package_config":{"descriptor":"descriptor.json","template":"package.toml",
        "descriptor_sha256":hex::encode(Sha256::digest(descriptor.as_bytes())),
        "template_sha256":hex::encode(Sha256::digest(template.as_bytes()))},
      "node_contributions":{}
    });
    fs::write(bundle.join("release.json"), manifest.to_string()).unwrap();
    packages::link_with_manifest(&app.paths, "test/camera", "0.2.3", &bundle, None).unwrap();

    for (values, expected_path) in [
      (
        json!({"package":{"id":"test/camera"},"services":{"camera":{"width":4096}}}),
        Some("/services/camera/width"),
      ),
      (
        json!({"package":{"id":"test/camera"},"services":{"camera":true}}),
        Some("/services/camera"),
      ),
      (
        json!({"package":{"id":"test/other"},"services":{"camera":{"width":1280}}}),
        Some("/package/id"),
      ),
      (
        json!({"package":{"id":"test/camera"},"services":{"camera":{"width":1024}}}),
        None,
      ),
    ] {
      let request = Request::builder()
        .method(Method::POST)
        .uri("/api/isos/v1/packages/config/validate")
        .header(header::HOST, "127.0.0.1:17000")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
          json!({
            "schema_version":"0.1.0","id":"test/camera","version":"0.2.3","values":values
          })
          .to_string(),
        ))
        .unwrap();
      let response = router(app.clone()).oneshot(request).await.unwrap();
      assert_eq!(response.status(), StatusCode::OK);
      let bytes = to_bytes(response.into_body(), 1_000_000).await.unwrap();
      let body: Value = serde_json::from_slice(&bytes).unwrap();
      assert_eq!(body["data"]["valid"], expected_path.is_none());
      if let Some(path) = expected_path {
        let issue = &body["data"]["diagnostics"][0];
        assert_eq!(issue["code"], "package_config_invalid");
        assert_eq!(issue["path"], path);
      }
    }
    let request = Request::builder()
      .method(Method::POST)
      .uri("/api/isos/v1/packages/config/check")
      .header(header::HOST, "127.0.0.1:17000")
      .header(header::CONTENT_TYPE, "application/json")
      .body(Body::from(
        json!({
          "schema_version":"0.1.0","id":"test/camera","version":"0.2.3",
          "values":{"package":{"id":"test/camera"},"services":{"camera":{"width":4096}}}
        })
        .to_string(),
      ))
      .unwrap();
    let response = router(app.clone()).oneshot(request).await.unwrap();
    let bytes = to_bytes(response.into_body(), 1_000_000).await.unwrap();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["data"]["package_check"]["reason"], "static_invalid");
    let log = crate::runtime::logs::LogStore::new(&app.paths, &app.deployment).unwrap();
    let events = fs::read_to_string(log.root().join("isos.jsonl")).unwrap();
    assert!(events.contains("package_config_checked"));
    assert!(!events.contains("4096"));
    let request = Request::builder()
      .uri("/api/isos/v1/packages/config/check-history?id=test%2Fcamera&version=0.2.3")
      .header(header::HOST, "127.0.0.1:17000")
      .body(Body::empty())
      .unwrap();
    let response = router(app.clone()).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), 1_000_000).await.unwrap();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    let entries = body["data"]["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["scope"], "draft");
    assert_eq!(entries[0]["reason"], "static_invalid");
    assert!(entries[0]["message"].is_null());
    assert!(!body.to_string().contains("4096"));
    let stored =
      packages::package_config::show(&app.paths, "default", "test/camera", "0.2.3").unwrap();
    assert_eq!(stored.toml, template);
    let mut graph = json!({
      "version": graph_contract::SAVED_VERSION,
      "robot": {"id":"r","name":"Robot"},
      "eos_instances": {},
      "nodes": {"isos/ui/test/camera": {
        "node_type":"isos.ui.test.camera@v0.2",
        "package":{"id":"test/camera","version":"0.2.3"}
      }}
    });
    crate::domain::graph::requirements::refresh(&mut graph).unwrap();
    let graph = graph.to_string();
    config::atomic_write(&app.paths.graph_pool_path("camera-lab"), graph.as_bytes()).unwrap();
    let graph_revision = crate::domain::graph::graph_contract::revision(graph.as_bytes());
    let request = Request::builder()
      .uri(format!("/api/isos/v1/packages/config/check-status?id=test%2Fcamera&version=0.2.3&graph=camera-lab&graph_revision={graph_revision}"))
      .header(header::HOST, "127.0.0.1:17000")
      .body(Body::empty())
      .unwrap();
    let response = router(app).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), 1_000_000).await.unwrap();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
      body["data"],
      json!({
        "state":"not_declared","graph_revision":graph_revision,"config_revision":stored.revision
      })
    );
  }

  #[tokio::test]
  async fn unverifiable_bundle_link_is_rejected_without_store_change() {
    let temp = tempfile::tempdir().unwrap();
    let bundle = temp.path().join("bundle");
    fs::create_dir(&bundle).unwrap();
    let app = Arc::new(App {
      paths: Paths {
        config: temp.path().join("config"),
        data: temp.path().join("data"),
        runtime: temp.path().join("run"),
        qualification_projection: None,
      },
      deployment: "default".into(),
    });
    app.paths.prepare().unwrap();
    let request = Request::builder()
      .method(Method::POST)
      .uri("/api/isos/v1/packages/link")
      .header(header::HOST, "127.0.0.1:17000")
      .header(header::CONTENT_TYPE, "application/json")
      .body(Body::from(
        json!({"id":"test/sample","version":"1.0.0","path":bundle}).to_string(),
      ))
      .unwrap();
    let response = router(app.clone()).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body: Value =
      serde_json::from_slice(&to_bytes(response.into_body(), 1_000_000).await.unwrap()).unwrap();
    assert_eq!(body["error"]["code"], "unsupported_package_contract");
    assert!(packages::list(&app.paths).unwrap().is_empty());
    assert!(
      !packages::package_path(&app.paths, "test/sample", "1.0.0")
        .unwrap()
        .exists()
    );
  }

  #[tokio::test]
  async fn loopback_and_trusted_browser_origins_connect_without_token() {
    let request = Request::builder()
      .method(Method::OPTIONS)
      .uri("/api/isos/v1/system/version")
      .header(header::HOST, "127.0.0.1:17000")
      .header(header::ORIGIN, "https://www.os-island.com")
      .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
      .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "content-type")
      .body(Body::empty())
      .unwrap();
    let response = test_router().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert_eq!(
      response.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN],
      "https://www.os-island.com"
    );

    let request = Request::builder()
      .uri("/api/isos/v1/system/version")
      .header(header::HOST, "127.0.0.1:17000")
      .header(header::ORIGIN, "https://www.os-island.com")
      .body(Body::empty())
      .unwrap();
    let response = test_router().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
      response.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN],
      "https://www.os-island.com"
    );

    let request = Request::builder()
      .uri("/api/isos/v1/system/version")
      .header(header::HOST, "127.0.0.1:17000")
      .header(header::ORIGIN, "https://www.os-island.com")
      .body(Body::empty())
      .unwrap();
    let response = test_router().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
      response.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN],
      "https://www.os-island.com"
    );

    for headers in [
      [("origin", "http://127.0.0.1:17000")],
      [("sec-fetch-site", "same-origin")],
    ] {
      let mut request = Request::builder()
        .uri("/api/isos/v1/system/version")
        .header(header::HOST, "127.0.0.1:17000");
      for (name, value) in headers {
        request = request.header(name, value);
      }
      let response = test_router()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
      assert_eq!(response.status(), StatusCode::OK);
    }

    let request = Request::builder()
      .uri("/api/isos/v1/system/version")
      .header(header::HOST, "127.0.0.1:17000")
      .body(Body::empty())
      .unwrap();
    assert_eq!(
      test_router().oneshot(request).await.unwrap().status(),
      StatusCode::OK
    );
    let request = Request::builder()
      .uri("/api/isos/v1/system/version")
      .header(header::HOST, "127.0.0.1:17000")
      .header("sec-fetch-site", "cross-site")
      .body(Body::empty())
      .unwrap();
    assert_eq!(
      test_router().oneshot(request).await.unwrap().status(),
      StatusCode::FORBIDDEN
    );
  }

  #[tokio::test]
  async fn old_route_is_absent_and_numeric_schema_is_typed_error() {
    let old = Request::builder()
      .uri("/api/isos/v2/system/version")
      .header(header::HOST, "127.0.0.1:17000")
      .body(Body::empty())
      .unwrap();
    assert_eq!(
      test_router().oneshot(old).await.unwrap().status(),
      StatusCode::NOT_FOUND
    );

    let request = Request::builder()
      .method(Method::POST)
      .uri("/api/isos/v1/presentations/select")
      .header(header::HOST, "127.0.0.1:17000")
      .header(header::CONTENT_TYPE, "application/json")
      .body(Body::from(r#"{"schema_version":2,"node_path":"eos/interface/camera/front","port":"frame","accept":[],"run_id":"run","graph_revision":"rev"}"#))
      .unwrap();
    let response = test_router().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body = axum::body::to_bytes(response.into_body(), 4096)
      .await
      .unwrap();
    let body: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["schema_version"], "0.1.0");
    assert_eq!(body["error"]["code"], "unsupported_schema_version");
  }

  #[tokio::test]
  async fn rejects_other_origins_and_hosts() {
    for (host, origin) in [
      ("127.0.0.1:17000", "https://evil.example"),
      ("127.0.0.1:17000", "http://127.0.0.1:16002"),
      ("localhost:16000", "https://www.os-island.com"),
    ] {
      let request = Request::builder()
        .uri("/api/isos/v1/system/version")
        .header(header::HOST, host)
        .header(header::ORIGIN, origin)
        .body(Body::empty())
        .unwrap();
      let response = test_router().oneshot(request).await.unwrap();
      assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
  }
  #[tokio::test]
  async fn api_does_not_serve_frontend_pages() {
    for route in ["/", "/en/isos", "/assets/app.js"] {
      let response = test_router()
        .oneshot(
          Request::builder()
            .uri(route)
            .header(header::HOST, "127.0.0.1:17000")
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
      assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
  }
}
