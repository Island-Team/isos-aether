use super::*;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, header};
use tower::ServiceExt;

const BASE: &str = "/api/isos/v1/packages/sources";
const ENTRY: &str = "/api/isos/v1/packages/sources/lab";
const TRUSTED_ORIGIN: &str = "https://os-island.com";
const UNTRUSTED_ORIGIN: &str = "https://example.org";

async fn request(
  app: &Arc<App>,
  method: Method,
  path: &str,
  origin: &str,
  input: Value,
) -> (StatusCode, Value) {
  let body = if input.is_null() {
    Body::empty()
  } else {
    Body::from(input.to_string())
  };
  let response = super::super::router(app.clone())
    .oneshot(
      Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, "127.0.0.1:16000")
        .header(header::ORIGIN, origin)
        .header(header::CONTENT_TYPE, "application/json")
        .body(body)
        .unwrap(),
    )
    .await
    .unwrap();
  let status = response.status();
  let body = to_bytes(response.into_body(), 8192).await.unwrap();
  (status, serde_json::from_slice(&body).unwrap())
}

#[tokio::test]
async fn source_settings_routes_require_authorized_origin_and_share_discovery_configuration() {
  let temp = tempfile::tempdir().unwrap();
  let app = Arc::new(App {
    paths: crate::app::config::Paths::from_home(temp.path()).unwrap(),
    deployment: "default".into(),
  });
  let input = json!({
    "id":"lab", "url":"https://center.invalid", "public_key":"a".repeat(64),
    "namespaces":["lab"], "index_schema":2, "refresh_interval_seconds":0,
  });
  let (status, _) = request(&app, Method::POST, BASE, UNTRUSTED_ORIGIN, input.clone()).await;
  assert_eq!(status, StatusCode::FORBIDDEN);
  let (status, body) = request(&app, Method::GET, BASE, TRUSTED_ORIGIN, Value::Null).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(body["data"], json!({"sources":[]}));
  let mut invalid = input.clone();
  invalid["url"] = json!("http://center.invalid");
  let (status, _) = request(&app, Method::POST, BASE, TRUSTED_ORIGIN, invalid).await;
  assert_eq!(status, StatusCode::BAD_REQUEST);

  let (status, body) = request(&app, Method::POST, BASE, TRUSTED_ORIGIN, input.clone()).await;
  assert!(status.is_success(), "{status}: {body}");
  let saved = &body["data"];
  assert_eq!(saved["id"], "lab");
  assert_eq!(saved["enabled"], true);
  assert_eq!(saved["index_schema"], 2);
  assert_eq!(saved["refresh_interval_seconds"], 0);
  let (status, _) = request(&app, Method::POST, BASE, TRUSTED_ORIGIN, input).await;
  assert_eq!(status, StatusCode::CONFLICT);
  let (status, body) = request(&app, Method::GET, BASE, TRUSTED_ORIGIN, Value::Null).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(body["data"], json!({"sources":[saved]}));
  let (status, body) = request(
    &app,
    Method::GET,
    "/api/isos/v1/packages/index/sources",
    TRUSTED_ORIGIN,
    Value::Null,
  )
  .await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(body["data"], json!({"sources":["lab"]}));

  let (status, _) = request(&app, Method::DELETE, ENTRY, UNTRUSTED_ORIGIN, Value::Null).await;
  assert_eq!(status, StatusCode::FORBIDDEN);
  let preflight = super::super::router(app.clone())
    .oneshot(
      Request::builder()
        .method(Method::OPTIONS)
        .uri(ENTRY)
        .header(header::HOST, "127.0.0.1:16000")
        .header(header::ORIGIN, TRUSTED_ORIGIN)
        .header(header::ACCESS_CONTROL_REQUEST_METHOD, "DELETE")
        .body(Body::empty())
        .unwrap(),
    )
    .await
    .unwrap();
  assert_eq!(preflight.status(), StatusCode::NO_CONTENT);
  let methods = preflight.headers()[header::ACCESS_CONTROL_ALLOW_METHODS]
    .to_str()
    .unwrap();
  assert!(methods.split(',').any(|name| name.trim() == "DELETE"));
  let (status, body) = request(&app, Method::DELETE, ENTRY, TRUSTED_ORIGIN, Value::Null).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(body["data"], saved.clone());
  let (status, _) = request(&app, Method::DELETE, ENTRY, TRUSTED_ORIGIN, Value::Null).await;
  assert_eq!(status, StatusCode::NOT_FOUND);
  let (status, body) = request(&app, Method::GET, BASE, TRUSTED_ORIGIN, Value::Null).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(body["data"], json!({"sources":[]}));
  let path = app.paths.config.join("package-centers.toml");
  std::fs::write(
    &path,
    "[[sources]]\nid = \"lab\"\nurl = \"https://operator:placeholder@center.invalid/private?token=placeholder\"\npublic_key = \"abc\"\nnamespaces = [\"lab\"]",
  )
  .unwrap();
  let (status, body) = request(&app, Method::GET, BASE, TRUSTED_ORIGIN, Value::Null).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(body["data"]["sources"][0]["url"], "https://center.invalid");
  let (status, body) = request(&app, Method::DELETE, ENTRY, TRUSTED_ORIGIN, Value::Null).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(body["data"]["url"], "https://center.invalid");
  std::fs::write(
    &path,
    "[[sources]]\nid = \"bad id\"\nurl = \"https://center.invalid\"\npublic_key = \"abc\"\nnamespaces = [\"lab\"]",
  )
  .unwrap();
  let (status, body) = request(&app, Method::GET, BASE, TRUSTED_ORIGIN, Value::Null).await;
  assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
  assert_eq!(body["error"]["code"], "package_sources_unavailable");
}
