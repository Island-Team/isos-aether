//! Send structured manager events to the owner-only deployment log stream.

use crate::runtime::logs::LogStore;
use anyhow::Result;
use tracing::{
  Event, Subscriber,
  field::{Field, Visit},
};
use tracing_subscriber::{
  Layer,
  layer::{Context, SubscriberExt},
};

struct EventFields {
  code: String,
  message: String,
  cause: String,
}

impl Visit for EventFields {
  fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
    match field.name() {
      "message" => self.message = format!("{value:?}"),
      "event_code" => self.code = format!("{value:?}"),
      "error" => self.cause = format!("{value:?}"),
      _ => {}
    }
  }

  fn record_str(&mut self, field: &Field, value: &str) {
    match field.name() {
      "message" => self.message = value.to_owned(),
      "event_code" => self.code = value.to_owned(),
      "error" => self.cause = value.to_owned(),
      _ => {}
    }
  }
}

struct ManagerLayer(LogStore);

impl<S: Subscriber> Layer<S> for ManagerLayer {
  fn on_event(&self, event: &Event<'_>, _context: Context<'_, S>) {
    let mut fields = EventFields {
      code: "manager_event".into(),
      message: String::new(),
      cause: String::new(),
    };
    event.record(&mut fields);
    let level = event.metadata().level().as_str().to_ascii_lowercase();
    // Tracing messages may contain error chains and paths. Only the
    // internal code selects a reviewed, fixed shared-stream template.
    let message = match fields.code.as_str() {
      "manager_shutdown" => "IsOS manager shutdown requested",
      "manager_stopped" => "IsOS manager stopped",
      "manager_request_failed" => "IsOS manager request failed",
      "manager_client_failed" => "IsOS manager client failed",
      "manager_accept_failed" => "IsOS manager accept failed",
      "deployment_graph_validation_started" => "Validating deployment graph",
      "deployment_owners_starting" => "Starting deployment owners",
      "deployment_supervisor_failed" => "Deployment supervisor failed",
      "service_supervisor_failed" => "Service supervisor failed",
      "workbench_failed" => "IsOS workbench failed",
      "graph_catalog_unavailable" => "Graph catalog unavailable; see JSONL diagnostics",
      _ => "IsOS manager event",
    };
    // Private diagnostics retain the actual cause; the shared event stays sanitized.
    let cause = if fields.cause.is_empty() {
      String::new()
    } else {
      format!(": {}", fields.cause)
    };
    if let Err(error) = self.0.append_diagnostic(
      &level,
      &fields.code,
      &format!("{}: {}{cause}", event.metadata().target(), fields.message),
    ) {
      eprintln!("isos log sink failed: {error:#}");
    }
    if let Err(error) = self.0.append_event("isos", &level, &fields.code, message) {
      eprintln!("isos event sink failed: {error:#}");
    }
  }
}

pub fn install(store: LogStore) -> Result<()> {
  tracing::subscriber::set_global_default(
    tracing_subscriber::registry().with(ManagerLayer(store)),
  )?;
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn error_causes_reach_private_jsonl_without_exposing_secrets_in_readable_status() {
    let temp = tempfile::tempdir().unwrap();
    let paths = crate::app::config::Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let store = LogStore::new(&paths, "default").unwrap();
    let subscriber = tracing_subscriber::registry().with(ManagerLayer(store.clone()));
    tracing::subscriber::with_default(subscriber, || {
      let error =
        anyhow::anyhow!("missing package service; password = \"private value with spaces\"")
          .context("package source lookup failed");
      tracing::warn!(event_code="graph_catalog_unavailable", error=%format!("{error:#}"), "Saved graph remains readable");
    });
    let diagnostic = std::fs::read_to_string(store.root().join("isos.jsonl")).unwrap();
    assert!(diagnostic.contains("missing package service"));
    assert!(diagnostic.contains("package source lookup failed"));
    assert!(!diagnostic.contains("private value"));
    assert!(!diagnostic.contains("value with spaces"));
    let readable = std::fs::read_to_string(store.root().join("isos.log")).unwrap();
    assert!(readable.contains("[WARN]"));
    assert!(readable.contains("Graph catalog unavailable; see JSONL diagnostics"));
    assert!(!readable.contains("missing package service"));
    assert!(!readable.contains('\u{1b}'));
  }
}
