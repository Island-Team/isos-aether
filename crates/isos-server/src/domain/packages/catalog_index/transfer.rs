//! Inspect a reviewed publisher transfer under the existing Center trust policy.

use super::{Source, bounded, refresh::https_client, source, verified_payload};
use crate::{app::config::Paths, domain::packages};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fs::File, path::Path};

const CONTRACT: &str = "isos.package-publisher-transfer@v1";
const MAX_STATEMENT: usize = 4096;
const MAX_ENVELOPE: u64 = 8192;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Statement {
  contract: String,
  source_id: String,
  issued_at: i64,
  expires_at: i64,
  transfer: Transfer,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Transfer {
  uuid: String,
  revision: u64,
  request_id: String,
  from_id: String,
  to_id: String,
  from_source_url: String,
  to_source_url: String,
  approved_at: i64,
  terms_sha256: String,
}

fn repository(url: &str) -> bool {
  let Some(repo) = url.strip_prefix("https://github.com/") else {
    return false;
  };
  let Some((owner, package)) = repo.split_once('/') else {
    return false;
  };
  [owner, package].into_iter().all(|part| {
    part.len() <= 100
      && part
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphanumeric)
      && part
        .as_bytes()
        .last()
        .is_some_and(u8::is_ascii_alphanumeric)
      && part
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
  })
}

fn check(source: &Source, bytes: &[u8], uuid: &str, revision: u64, now: i64) -> Result<Statement> {
  let payload = verified_payload(source, bytes, MAX_STATEMENT)?;
  let statement: Statement = serde_json::from_slice(&payload)?;
  let event = &statement.transfer;
  ensure!(
    statement.contract == CONTRACT
      && statement.source_id == source.id
      && event.uuid == uuid
      && event.revision == revision,
    "package transfer statement identity mismatch"
  );
  ensure!(
    event.approved_at >= 0
      && event.approved_at <= statement.issued_at
      && statement.issued_at <= now.saturating_add(300)
      && statement.expires_at > now
      && statement.expires_at > statement.issued_at
      && statement.expires_at - statement.issued_at <= super::MAX_LIFETIME_SECONDS,
    "invalid package transfer statement lifetime"
  );
  packages::lineage::validate_uuid(&event.request_id)?;
  let (from, _) = packages::validate_identity(&event.from_id, "1.0.0")?;
  let (to, _) = packages::validate_identity(&event.to_id, "1.0.0")?;
  ensure!(
    source
      .namespaces
      .iter()
      .any(|namespace| namespace == from || namespace == to),
    "package transfer lies outside the configured Center namespaces"
  );
  ensure!(
    repository(&event.from_source_url)
      && repository(&event.to_source_url)
      && event.terms_sha256.len() == 64
      && event
        .terms_sha256
        .bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)),
    "invalid package transfer statement"
  );
  Ok(statement)
}

pub fn inspect_transfer(
  paths: &Paths,
  source_id: &str,
  uuid: &str,
  revision: u64,
  statement: Option<&Path>,
) -> Result<Value> {
  packages::lineage::validate_uuid(uuid)?;
  ensure!(revision > 0, "package transfer revision must be positive");
  let source = source(paths, source_id)?;
  let bytes = if let Some(statement) = statement {
    bounded(File::open(statement)?, MAX_ENVELOPE)?
  } else {
    let (client, base) = https_client(&source)?;
    let url = base.join(&format!(
      "/api/packages/v2/transfer-history/{uuid}/{revision}"
    ))?;
    bounded(client.get(url).send()?.error_for_status()?, MAX_ENVELOPE)?
  };
  let statement = check(
    &source,
    &bytes,
    uuid,
    revision,
    chrono::Utc::now().timestamp(),
  )?;
  Ok(serde_json::to_value(statement)?)
}
