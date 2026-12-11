//! Bounded UI diagnostics persisted through the same deployment log writer.
use super::*;
use axum::extract::DefaultBodyLimit;
use chrono::DateTime;
use std::sync::Mutex;
use std::time::Duration;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
  schema_version: String,
  entries: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
  timestamp: String,
  level: String,
  event_code: String,
  message: String,
}

pub(super) fn route() -> axum::routing::MethodRouter<Arc<App>> {
  post(ingest)
    .options(preflight)
    .layer(DefaultBodyLimit::max(32_768))
}

fn valid(entry: &Entry) -> bool {
  entry.timestamp.len() <= 32
    && entry.timestamp.ends_with('Z')
    && DateTime::parse_from_rfc3339(&entry.timestamp).is_ok()
    && crate::runtime::logs::level_rank(&entry.level).is_some()
    && !entry.message.is_empty()
    && entry.message.len() <= 2048
    && !entry.message.chars().any(|c| c.is_control())
    && !entry.event_code.is_empty()
    && entry.event_code.len() <= 64
    && entry
      .event_code
      .bytes()
      .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

// Stop at the first credential assignment rather than guessing where a
// quoted value or an Authorization scheme ends. UI diagnostics are bounded text.
fn redact(message: &str) -> String {
  let lower = message.to_ascii_lowercase();
  let mut boundary = message.len();
  for key in ["password", "token", "secret", "api_key", "authorization"] {
    for (index, _) in lower.match_indices(key) {
      let after = index + key.len();
      let tail = lower[after..].trim_start_matches(['\"', '\'']).trim_start();
      if tail.starts_with([':', '=']) {
        boundary = boundary.min(index);
      }
    }
  }
  if boundary < message.len() {
    format!("{}[REDACTED]", &message[..boundary])
  } else {
    message.to_owned()
  }
}

async fn ingest(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  batch: std::result::Result<Json<Batch>, axum::extract::rejection::JsonRejection>,
) -> ApiResult {
  authorized(&app, &headers)?;
  let Json(batch) = batch.map_err(|rejection| {
    let status = if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
      StatusCode::PAYLOAD_TOO_LARGE
    } else {
      StatusCode::BAD_REQUEST
    };
    err(status, "invalid UI log body")
  })?;
  if batch.schema_version != "0.1.0"
    || batch.entries.is_empty()
    || batch.entries.len() > 16
    || !batch.entries.iter().all(valid)
  {
    return Err(err(StatusCode::BAD_REQUEST, "invalid UI log batch"));
  }
  // Bound disk work across tabs. The browser never retries a rejected batch.
  static WINDOW: OnceLock<Mutex<(Instant, usize)>> = OnceLock::new();
  {
    let mut window = WINDOW
      .get_or_init(|| Mutex::new((Instant::now(), 0)))
      .lock()
      .unwrap();
    if window.0.elapsed() >= Duration::from_secs(1) {
      *window = (Instant::now(), 0);
    }
    if window.1 + batch.entries.len() > 64 {
      return Err(err(StatusCode::TOO_MANY_REQUESTS, "UI log rate exceeded"));
    }
    window.1 += batch.entries.len();
  }
  let count = batch.entries.len();
  tokio::task::spawn_blocking(move || -> Result<()> {
    let logs = LogStore::new(&app.paths, &app.deployment)?;
    for entry in batch.entries {
      logs.append_event_context(
        "browser",
        &entry.level,
        &entry.event_code,
        &redact(&entry.message),
        crate::runtime::logs::LogContext {
          run_id: None,
          correlation_id: None,
          node_path: None,
          fields: json!({"client_timestamp": entry.timestamp}),
        },
      )?;
    }
    Ok(())
  })
  .await
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?
  .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?;
  ok(json!({"accepted": count}))
}

#[cfg(test)]
mod tests {
  use super::*;
  use tower::ServiceExt;

  #[test]
  fn credential_assignments_are_redacted_before_storage() {
    for message in [
      "Authorization: Bearer secret-value",
      "token = value with spaces",
      "{\"api_key\":\"private\"}",
    ] {
      let safe = redact(message);
      assert!(!safe.contains("secret-value"));
      assert!(!safe.contains("value with spaces"));
      assert!(!safe.contains("private"));
      assert!(safe.contains("[REDACTED]"));
    }
  }

  #[tokio::test]
  async fn malformed_and_oversized_browser_batches_use_shared_errors() {
    let temp = tempfile::tempdir().unwrap();
    let paths = crate::app::config::Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data/isos"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let router = super::super::router(Arc::new(App {
      paths,
      deployment: "default".into(),
    }));
    for (body, expected) in [
      ("{broken".to_owned(), StatusCode::BAD_REQUEST),
      (
        r#"{"schema_version":"0.1.0","entries":[],"extra":true}"#.to_owned(),
        StatusCode::BAD_REQUEST,
      ),
      ("x".repeat(40_000), StatusCode::PAYLOAD_TOO_LARGE),
    ] {
      let response = router
        .clone()
        .oneshot(
          Request::builder()
            .method("POST")
            .uri("/api/isos/v1/runtime/logs/browser")
            .header(header::HOST, format!("127.0.0.1:{}", local_port().unwrap()))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body))
            .unwrap(),
        )
        .await
        .unwrap();
      assert_eq!(response.status(), expected);
      let bytes = axum::body::to_bytes(response.into_body(), 4096)
        .await
        .unwrap();
      let envelope: Value = serde_json::from_slice(&bytes).unwrap();
      assert_eq!(envelope["ok"], false);
      assert!(envelope["error"]["correlation_id"].is_string());
    }
  }

  #[tokio::test]
  async fn browser_logs_validate_and_persist_in_selected_root() {
    let temp = tempfile::tempdir().unwrap();
    let paths = crate::app::config::Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data/isos"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let log_root = LogStore::new(&paths, "default")
      .unwrap()
      .root()
      .to_path_buf();
    let store = LogStore::new(&paths, "default").unwrap();
    let router = super::super::router(Arc::new(App {
      paths,
      deployment: "default".into(),
    }));
    for (level, message, expected) in [
      ("info", "Workbench connected", StatusCode::OK),
      ("debug", "Canvas measured", StatusCode::OK),
      ("fatal", "Bad severity", StatusCode::BAD_REQUEST),
      ("info", "Injected\nline", StatusCode::BAD_REQUEST),
    ] {
      let response = router
        .clone()
        .oneshot(
          Request::builder()
            .method("POST")
            .uri("/api/isos/v1/runtime/logs/browser")
            .header(header::HOST, format!("127.0.0.1:{}", local_port().unwrap()))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
              json!({"schema_version":"0.1.0","entries":[{
                "timestamp":"2026-11-22T07:30:00.123Z", "level":level,
                "event_code":"ui_message", "message":message,
              }]})
              .to_string(),
            ))
            .unwrap(),
        )
        .await
        .unwrap();
      assert_eq!(response.status(), expected);
    }
    assert_eq!(
      store
        .tail_filtered("isos", 10, Some("debug"))
        .unwrap()
        .len(),
      1
    );
    let debug = fs::read_to_string(log_root.join("isos.jsonl")).unwrap();
    assert!(!debug.contains("Canvas measured"));
    assert!(debug.contains("isos.ui.browser@aether-v0.2.2"));
    let human = fs::read_to_string(log_root.join("isos.log")).unwrap();
    assert!(human.contains("Workbench connected"));
    assert!(!human.contains("Canvas measured"));
    assert!(!debug.contains("Bad severity"));
  }
}
