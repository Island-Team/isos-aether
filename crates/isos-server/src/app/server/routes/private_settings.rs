//! Owner-local private settings storage. Profile writes never edit a graph.
use super::*;
use axum::extract::{DefaultBodyLimit, rejection::JsonRejection};
use island_node_sdk::private_settings::{Profile, encode_profile};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::Path;
use std::sync::Mutex;

const MAX_REQUEST_BYTES: usize = 256 * 1024;

pub(super) fn route() -> axum::routing::MethodRouter<Arc<App>> {
  post(save)
    .options(preflight)
    .layer(DefaultBodyLimit::max(MAX_REQUEST_BYTES))
}

// Keep same-process writers serialized because config::atomic_write uses a
// process-specific temporary pathname. Independent processes have different
// temporary names and the final rename is atomic.
static WRITES: Mutex<()> = Mutex::new(());

pub(super) fn write_private_file(directory: &Path, filename: &str, contents: &[u8]) -> Result<()> {
  let _guard = WRITES
    .lock()
    .map_err(|_| anyhow::anyhow!("private settings storage unavailable"))?;
  anyhow::ensure!(
    Path::new(filename)
      .file_name()
      .is_some_and(|name| name == filename),
    "private settings filename is unsafe"
  );
  match fs::DirBuilder::new().mode(0o700).create(directory) {
    Ok(()) => (),
    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => (),
    Err(error) => return Err(error.into()),
  }
  let metadata = fs::symlink_metadata(directory)?;
  anyhow::ensure!(
    metadata.is_dir()
      && metadata.permissions().mode() & 0o777 == 0o700
      && metadata.uid() == unsafe { libc::geteuid() },
    "private settings directory is unsafe"
  );
  crate::app::config::atomic_write(&directory.join(filename), contents)
}

async fn save(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  request: std::result::Result<Json<Profile>, JsonRejection>,
) -> ApiResult {
  authorized(&app, &headers)?;
  let Json(profile) = request.map_err(|rejection| {
    let status = if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
      StatusCode::PAYLOAD_TOO_LARGE
    } else {
      StatusCode::BAD_REQUEST
    };
    err(status, "invalid private settings profile")
  })?;
  let encoded = encode_profile(&profile)
    .map_err(|_| err(StatusCode::BAD_REQUEST, "invalid private settings profile"))?;
  let profile = profile.profile;
  graph::graph_work(move || {
    write_private_file(
      &app.paths.data.join("private-settings"),
      &format!(".env.{profile}"),
      &encoded,
    )
    .map_err(|_| {
      err(
        StatusCode::SERVICE_UNAVAILABLE,
        "could not store private settings",
      )
    })?;
    ok(json!({"profile":profile}))
  })
  .await
}

#[cfg(test)]
mod tests {
  use super::*;
  use axum::body::to_bytes;
  use tower::ServiceExt;

  fn request(body: String) -> Request<Body> {
    Request::post("/api/isos/v1/private-settings")
      .header(header::HOST, format!("127.0.0.1:{}", local_port().unwrap()))
      .header(header::CONTENT_TYPE, "application/json")
      .body(Body::from(body))
      .unwrap()
  }

  #[tokio::test]
  async fn private_settings_replacement_keeps_graph_bytes_and_private_permissions() {
    let home = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(home.path()).unwrap();
    paths.prepare().unwrap();
    let pool = paths.config.join("graph-pool");
    fs::create_dir(&pool).unwrap();
    let graph_path = pool.join("demo.nodes.json");
    let graph = br#"{"private_profile":"demo"}"#;
    fs::write(&graph_path, graph).unwrap();
    let directory = paths.data.join("private-settings");
    let router = super::super::router(Arc::new(App {
      paths,
      deployment: "default".into(),
    }));
    for (key, model) in [
      ("first-private-value", "one"),
      ("second-private-value", "two"),
    ] {
      let response = router
        .clone()
        .oneshot(request(
          json!({
            "profile":"demo","values":{"api_key":key,"model":model,"port":9000}
          })
          .to_string(),
        ))
        .await
        .unwrap();
      assert_eq!(response.status(), StatusCode::OK);
      let body = to_bytes(response.into_body(), 4096).await.unwrap();
      assert_eq!(
        serde_json::from_slice::<Value>(&body).unwrap()["data"],
        json!({"profile":"demo"})
      );
      assert!(!String::from_utf8_lossy(&body).contains(key));
      let file = directory.join(".env.demo");
      assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o600
      );
      assert_eq!(
        fs::read_to_string(&file).unwrap(),
        format!("api_key=\"{key}\"\nmodel=\"{model}\"\nport=9000\n"),
      );
      assert_eq!(
        fs::metadata(&directory).unwrap().permissions().mode() & 0o777,
        0o700
      );
      assert_eq!(fs::read(&graph_path).unwrap(), graph);
    }
    assert_eq!(fs::read_dir(&directory).unwrap().count(), 1);
  }

  #[tokio::test]
  async fn malformed_private_settings_requests_do_not_echo_values_or_write_files() {
    let home = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(home.path()).unwrap();
    paths.prepare().unwrap();
    let directory = paths.data.join("private-settings");
    let router = super::super::router(Arc::new(App {
      paths,
      deployment: "default".into(),
    }));
    for body in [
      r#"{"profile":"../escape","values":{"token":"private-value"}}"#,
      r#"{"profile":"demo","values":{"token":["private-value"]}}"#,
      r#"{"profile":"demo","values":{"token":"private-value","token":"second"}}"#,
      r#"{"profile":"demo","values":{},"extra":"private-value"}"#,
      r#"{"profile":"demo","values":"private-value"}"#,
    ] {
      let response = router.clone().oneshot(request(body.into())).await.unwrap();
      assert_eq!(response.status(), StatusCode::BAD_REQUEST);
      let body = to_bytes(response.into_body(), 4096).await.unwrap();
      assert!(!String::from_utf8_lossy(&body).contains("private-value"));
    }
    assert!(!directory.exists());
  }

  #[test]
  fn private_settings_store_rejects_symlink_or_public_directory() {
    use std::os::unix::fs::symlink;
    let home = tempfile::tempdir().unwrap();
    let target = home.path().join("real");
    let link = home.path().join("link");
    fs::DirBuilder::new().mode(0o700).create(&target).unwrap();
    symlink(&target, &link).unwrap();
    assert!(write_private_file(&link, ".env.demo", b"key=\"private\"\n").is_err());
    assert!(!target.join(".env.demo").exists());
    fs::set_permissions(&target, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(write_private_file(&target, ".env.demo", b"key=\"private\"\n").is_err());
    assert!(!target.join(".env.demo").exists());
  }
}
