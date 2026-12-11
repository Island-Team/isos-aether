//! Record and retrieve explicit package configuration checks for one installed slot.

use super::{VerifiedPackage, digest, lineage, validate_identity};
use crate::{
  app::config::Paths,
  runtime::{
    logs::{LogContext, LogStore},
    manager::next_correlation_id,
  },
};
use anyhow::{Result, ensure};
use serde_json::{Value, json};

const CODE: &str = "package_config_checked";
const LIMIT: usize = 20;
const MAX_MESSAGE_BYTES: usize = 2048;

pub(super) fn sanitize_reply(message: &str, config: &Value) -> String {
  fn collect<'a>(value: &'a Value, key: &str, redactions: &mut Vec<(&'a str, &'static str)>) {
    match value {
      Value::Object(fields) => {
        for (key, value) in fields {
          collect(value, key, redactions);
        }
      }
      Value::Array(items) => {
        for value in items {
          collect(value, key, redactions);
        }
      }
      Value::String(text) if text.len() > 1 && text.starts_with('/') => {
        redactions.push((text, "<redacted-path>"));
      }
      Value::String(text)
        if !text.is_empty()
          && island_foundation::logging::sanitize_value(&Value::Null, key, 0) == "<redacted>" =>
      {
        redactions.push((text, "<redacted>"));
      }
      _ => {}
    }
  }

  let mut redactions = Vec::new();
  collect(config, "", &mut redactions);
  redactions.sort_unstable_by_key(|(text, _)| std::cmp::Reverse(text.len()));
  let mut safe = message.to_owned();
  for (text, replacement) in redactions {
    safe = safe.replace(text, replacement);
    safe.truncate(safe.floor_char_boundary(MAX_MESSAGE_BYTES));
  }
  island_foundation::logging::sanitize_text(&safe, MAX_MESSAGE_BYTES)
}

pub(crate) fn record(
  paths: &Paths,
  deployment: &str,
  package: &VerifiedPackage,
  scope: &str,
  response: &Value,
) {
  let result = (|| -> Result<()> {
    let check = &response["package_check"];
    let message = check["message"].as_str().filter(|text| !text.is_empty());
    let package_id = package.release.id.as_str();
    let long_name = package_id.len() > 256;
    let level = if response["valid"] == true {
      "info"
    } else {
      "warn"
    };
    LogStore::new(paths, deployment)?.append_retained_event_context(
      "isos",
      level,
      CODE,
      message.unwrap_or("Package configuration check completed"),
      LogContext {
        run_id: None,
        correlation_id: next_correlation_id().as_deref(),
        node_path: None,
        fields: json!({
          "deployment":deployment,
          "package_id":(!long_name).then_some(package_id),
          "package_id_sha256":long_name.then(|| digest(package_id.as_bytes())),
          "package_version":package.release.version,
          "package_uuid":package.store_uuid(),
          "receipt_sha256":package.receipt_digest()?,
          "scope":scope,
          "status":check["state"],
          "reason":check["reason"],
        }),
      },
    )
  })();
  if let Err(error) = result {
    tracing::warn!(%error, "package check outcome could not be logged");
  }
}

pub(crate) fn valid_selector(id: &str, version: &str) -> bool {
  if lineage::validate_uuid(id).is_ok() {
    super::identity_store::validate_version(version).is_ok()
  } else {
    validate_identity(id, version).is_ok()
  }
}

pub(crate) fn recent(paths: &Paths, deployment: &str, id: &str, version: &str) -> Result<Value> {
  ensure!(valid_selector(id, version), "invalid package selector");
  let uuid_store = lineage::validate_uuid(id).is_ok();
  let long_name = (id.len() > 256).then(|| digest(id.as_bytes()));
  let entries = LogStore::recent_retained_records(paths, deployment, CODE, LIMIT, |event| {
    let fields = &event["fields"];
    if event["event_code"] != CODE
      || fields["deployment"] != deployment
      || fields["package_version"] != version
      || if uuid_store {
        fields["package_uuid"] != id
      } else {
        !fields["package_uuid"].is_null()
          || match &long_name {
            Some(digest) => fields["package_id_sha256"] != *digest,
            None => fields["package_id"] != id,
          }
      }
    {
      return None;
    }
    history_entry(&event)
  })?;
  Ok(json!({"entries":entries}))
}

fn history_entry(event: &Value) -> Option<Value> {
  let fields = &event["fields"];
  let timestamp = event["timestamp"].as_str()?;
  chrono::DateTime::parse_from_rfc3339(timestamp).ok()?;
  let scope = fields["scope"].as_str()?;
  let state = fields["status"].as_str()?;
  if !matches!(scope, "draft" | "selection")
    || !matches!(state, "passed" | "rejected" | "failed" | "skipped")
  {
    return None;
  }
  let mut entry = json!({"timestamp":timestamp,"scope":scope,"state":state});
  if matches!(state, "passed" | "rejected")
    && let Some(message) = event["message"]
      .as_str()
      .filter(|text| text.len() <= MAX_MESSAGE_BYTES && !text.chars().any(char::is_control))
  {
    entry["message"] = json!(message);
  }
  if let Some(reason) = fields["reason"].as_str() {
    if state == "failed" {
      if let Some(message) = super::package_config::check_failure_message(reason) {
        entry["reason"] = json!(reason);
        entry["message"] = json!(message);
      }
    } else if state == "skipped" && matches!(reason, "not_declared" | "static_invalid") {
      entry["reason"] = json!(reason);
    }
  }
  if let Some(id) = event["correlation_id"]
    .as_str()
    .filter(|id| island_foundation::identity::Id::parse(id).is_ok())
  {
    entry["correlation_id"] = json!(id);
  }
  if let Some(digest) = fields["receipt_sha256"].as_str().filter(|digest| {
    digest.len() == 64
      && digest
        .bytes()
        .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
  }) {
    entry["receipt_sha256"] = json!(digest);
  }
  Some(entry)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn checker_message_redacts_echoed_paths_and_credentials() {
    let config =
      json!({"host":{"reference":"/private/calibration.json","api_key":"configuration-secret"}});
    let reply = sanitize_reply(
      "Cannot load /private/calibration.json with configuration-secret or token=reply-secret",
      &config,
    );
    assert_eq!(
      reply,
      "Cannot load <redacted-path> with <redacted> or token=<redacted>"
    );
  }
}
