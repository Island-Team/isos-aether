//! Local package discovery and configured source refresh routes.

use super::*;
use crate::domain::packages::{catalog, catalog_index};

fn retired_manifest(error: &anyhow::Error) -> Option<(StatusCode, Json<Value>)> {
  let retired = error.downcast_ref::<catalog::RetiredManifestSchema>()?;
  Some(fail(
    StatusCode::GONE,
    "package_schema_retired",
    retired,
    Value::Null,
  ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SearchQuery {
  #[serde(default)]
  q: String,
  #[serde(default)]
  offset: u32,
  limit: Option<u32>,
}

pub(super) async fn search(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  query: Result<Query<SearchQuery>, axum::extract::rejection::QueryRejection>,
) -> ApiResult {
  authorized(&app, &headers)?;
  let Query(query) =
    query.map_err(|_| err(StatusCode::BAD_REQUEST, "invalid catalog search query"))?;
  let limit = query.limit.unwrap_or(20);
  catalog::validate_search(&query.q, query.offset, limit)
    .map_err(|error| internal_err(StatusCode::BAD_REQUEST, &error))?;
  let page = tokio::task::spawn_blocking(move || catalog::search(&query.q, query.offset, limit))
    .await
    .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?
    .map_err(|error| {
      retired_manifest(&error).unwrap_or_else(|| {
        err(
          StatusCode::BAD_GATEWAY,
          "package catalog search unavailable",
        )
      })
    })?;
  ok(json!(page))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReleaseQuery {
  id: String,
  version: String,
}

pub(super) async fn release(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  query: Result<Query<ReleaseQuery>, axum::extract::rejection::QueryRejection>,
) -> ApiResult {
  authorized(&app, &headers)?;
  let Query(query) =
    query.map_err(|_| err(StatusCode::BAD_REQUEST, "invalid catalog release query"))?;
  catalog::validate_release(&query.id, &query.version)
    .map_err(|error| internal_err(StatusCode::BAD_REQUEST, &error))?;
  let release =
    tokio::task::spawn_blocking(move || catalog::find_release(&query.id, &query.version))
      .await
      .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?
      .map_err(|error| {
        retired_manifest(&error).unwrap_or_else(|| {
          err(
            StatusCode::BAD_GATEWAY,
            "package catalog release unavailable",
          )
        })
      })?
      .ok_or_else(|| {
        err(
          StatusCode::NOT_FOUND,
          "package release not found in catalog",
        )
      })?;
  ok(json!(release))
}

fn index_unavailable(error: anyhow::Error) -> (StatusCode, Json<Value>) {
  if let Some(response) = retired_manifest(&error) {
    return response;
  }
  tracing::warn!(%error, "IsOS cached Package Center query failed");
  fail(
    StatusCode::SERVICE_UNAVAILABLE,
    "package_index_unavailable",
    "verified package index is unavailable",
    Value::Null,
  )
}

fn source_edit_failure(error: anyhow::Error) -> (StatusCode, Json<Value>) {
  use catalog_index::SourceEditError;
  let Some(rejection) = error.downcast_ref::<SourceEditError>() else {
    tracing::warn!(%error, "IsOS Package Center source settings are unavailable");
    return fail(
      StatusCode::SERVICE_UNAVAILABLE,
      "package_sources_unavailable",
      "Package Center source settings are unavailable",
      Value::Null,
    );
  };
  let status = match rejection {
    SourceEditError::Invalid(_) => StatusCode::BAD_REQUEST,
    SourceEditError::Conflict(_) => StatusCode::CONFLICT,
    SourceEditError::Missing => StatusCode::NOT_FOUND,
  };
  err(status, rejection)
}

async fn source_operation(
  operation: impl FnOnce() -> anyhow::Result<Value> + Send + 'static,
) -> ApiResult {
  let value = tokio::task::spawn_blocking(operation)
    .await
    .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?
    .map_err(source_edit_failure)?;
  ok(value)
}

pub(super) async fn sources(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult {
  authorized(&app, &headers)?;
  source_operation(move || catalog_index::list_sources(&app.paths)).await
}

pub(super) async fn source_add(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  body: Result<Json<catalog_index::SourceInput>, axum::extract::rejection::JsonRejection>,
) -> ApiResult {
  authorized(&app, &headers)?;
  let Json(source) = body.map_err(|_| {
    err(
      StatusCode::BAD_REQUEST,
      "invalid Package Center source request",
    )
  })?;
  source_operation(move || catalog_index::add_source(&app.paths, source)).await
}

pub(super) async fn source_remove(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  axum::extract::Path(source): axum::extract::Path<String>,
) -> ApiResult {
  authorized(&app, &headers)?;
  source_operation(move || catalog_index::remove_source(&app.paths, &source)).await
}

pub(super) async fn index_sources(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult {
  authorized(&app, &headers)?;
  let sources = tokio::task::spawn_blocking(move || catalog_index::enabled_sources(&app.paths))
    .await
    .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?
    .map_err(index_unavailable)?;
  ok(json!({"sources":sources}))
}

pub(super) async fn signed_updates(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult {
  authorized(&app, &headers)?;
  let result =
    tokio::task::spawn_blocking(move || crate::domain::packages::updates::signed(&app.paths))
      .await
      .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?
      .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  ok(json!(result))
}

#[cfg(test)]
mod source_tests;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct IndexSearchQuery {
  source: String,
  #[serde(default)]
  q: String,
  #[serde(default)]
  offset: u32,
  limit: Option<u32>,
  #[serde(default)]
  revalidate: bool,
  owner: Option<String>,
  contribution: Option<String>,
  #[serde(default)]
  compatible_only: bool,
}

pub(super) async fn index_search(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  query: Result<Query<IndexSearchQuery>, axum::extract::rejection::QueryRejection>,
) -> ApiResult {
  authorized(&app, &headers)?;
  let Query(query) =
    query.map_err(|_| err(StatusCode::BAD_REQUEST, "invalid index search query"))?;
  let limit = query.limit.unwrap_or(20);
  let filters = catalog_index::CatalogFilters {
    owner: query.owner,
    contribution: query.contribution,
    compatible_only: query.compatible_only,
  };
  catalog_index::validate_source_id(&query.source)
    .and_then(|()| catalog::validate_search(&query.q, query.offset, limit))
    .and_then(|()| filters.validate())
    .map_err(|error| err(StatusCode::BAD_REQUEST, error))?;
  let page = tokio::task::spawn_blocking(move || {
    let cached = || {
      catalog_index::search(
        &app.paths,
        &query.source,
        &query.q,
        query.offset,
        limit,
        &filters,
      )
    };
    let page = cached();
    if !query.revalidate {
      return page;
    }
    if let Ok(cached) = page {
      if cached["index"]["stale"] != true {
        return Ok(cached);
      }
      let app = app.clone();
      let source = query.source.clone();
      tokio::task::spawn_blocking(move || {
        if let Err(error) = catalog_index::refresh_if_stale(&app.paths, &source, true) {
          tracing::debug!(%error, "cached Package Center index refresh skipped or failed");
        }
      });
      return Ok(cached);
    }
    catalog_index::refresh_if_stale(&app.paths, &query.source, false)?;
    cached()
  })
  .await
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?
  .map_err(index_unavailable)?;
  ok(page)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct IndexReleaseQuery {
  source: String,
  id: String,
  version: String,
}

pub(super) async fn index_release(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  query: Result<Query<IndexReleaseQuery>, axum::extract::rejection::QueryRejection>,
) -> ApiResult {
  authorized(&app, &headers)?;
  let Query(query) =
    query.map_err(|_| err(StatusCode::BAD_REQUEST, "invalid index release query"))?;
  catalog_index::validate_source_id(&query.source)
    .and_then(|()| catalog_index::validate_exact_pin(&query.id, &query.version))
    .map_err(|error| err(StatusCode::BAD_REQUEST, error))?;
  let release = tokio::task::spawn_blocking(move || {
    catalog_index::inspect(&app.paths, &query.source, &query.id, &query.version)
  })
  .await
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?
  .map_err(index_unavailable)?
  .ok_or_else(|| {
    err(
      StatusCode::NOT_FOUND,
      "package release not found in cached index",
    )
  })?;
  ok(release)
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum IndexRefreshRequest {
  Single { source: String },
  All {},
}

pub(super) async fn index_refresh(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  body: Result<Json<IndexRefreshRequest>, axum::extract::rejection::JsonRejection>,
) -> ApiResult {
  authorized(&app, &headers)?;
  let Json(body) =
    body.map_err(|_| err(StatusCode::BAD_REQUEST, "invalid index refresh request"))?;
  if let IndexRefreshRequest::Single { source } = &body {
    catalog_index::validate_source_id(source)
      .map_err(|error| err(StatusCode::BAD_REQUEST, error))?;
  }
  let result = tokio::task::spawn_blocking(move || match body {
    IndexRefreshRequest::Single { source } => catalog_index::refresh(&app.paths, &source),
    IndexRefreshRequest::All {} => Ok(serde_json::to_value(catalog_index::refresh_all(
      &app.paths,
    )?)?),
  })
  .await
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?
  .map_err(index_unavailable)?;
  ok(result)
}

#[cfg(test)]
mod tests {
  use super::*;
  use axum::body::{Body, to_bytes};
  use axum::http::{Request, header};
  use tower::ServiceExt;

  #[tokio::test]
  async fn configured_source_listing_exposes_only_enabled_ids_to_authorized_clients() {
    let temp = tempfile::tempdir().unwrap();
    let paths = crate::app::config::Paths::from_home(temp.path()).unwrap();
    std::fs::create_dir_all(&paths.config).unwrap();
    std::fs::write(
      paths.config.join("package-centers.toml"),
      r#"
[[sources]]
id = "lab"
url = "https://private.example.org"
public_key = "key"
namespaces = ["internal"]
[[sources]]
id = "disabled"
url = "https://disabled.example.org"
public_key = "other-key"
namespaces = ["disabled"]
enabled = false
"#,
    )
    .unwrap();
    let app = Arc::new(App {
      paths,
      deployment: "default".into(),
    });
    let request = |origin| {
      Request::get("/api/isos/v1/packages/index/sources")
        .header(header::HOST, "127.0.0.1:16000")
        .header(header::ORIGIN, origin)
        .body(Body::empty())
        .unwrap()
    };
    let response = super::super::router(app.clone())
      .oneshot(request("https://example.org"))
      .await
      .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let response = super::super::router(app.clone())
      .oneshot(request("https://os-island.com"))
      .await
      .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
    let json: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json["data"], json!({"sources":["lab"]}));

    std::fs::remove_file(app.paths.config.join("package-centers.toml")).unwrap();
    let response = super::super::router(app)
      .oneshot(request("https://os-island.com"))
      .await
      .unwrap();
    let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
    let json: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json["data"], json!({"sources":[]}));
  }

  #[tokio::test]
  async fn package_index_refresh_route_requires_valid_origin_and_configured_source() {
    let temp = tempfile::tempdir().unwrap();
    let paths = crate::app::config::Paths::from_home(temp.path()).unwrap();
    let app = Arc::new(App {
      paths,
      deployment: "default".into(),
    });
    for (origin, input, expected) in [
      (
        "https://example.org",
        r#"{"source":"lab"}"#,
        StatusCode::FORBIDDEN,
      ),
      (
        "https://os-island.com",
        r#"{"source":"../lab"}"#,
        StatusCode::BAD_REQUEST,
      ),
      (
        "https://os-island.com",
        r#"{"source":null}"#,
        StatusCode::BAD_REQUEST,
      ),
      (
        "https://os-island.com",
        r#"{"source":"lab","url":"https://attacker.invalid"}"#,
        StatusCode::BAD_REQUEST,
      ),
      (
        "https://os-island.com",
        r#"{"source":"lab"}"#,
        StatusCode::SERVICE_UNAVAILABLE,
      ),
    ] {
      let response = super::super::router(app.clone())
        .oneshot(
          Request::post("/api/isos/v1/packages/index/refresh")
            .header(header::HOST, "127.0.0.1:16000")
            .header(header::ORIGIN, origin)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(input))
            .unwrap(),
        )
        .await
        .unwrap();
      assert_eq!(response.status(), expected);
      if expected == StatusCode::SERVICE_UNAVAILABLE {
        let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
        let json: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["error"]["code"], "package_index_unavailable");
      }
    }
    assert!(!app.paths.data.exists());
  }
}
