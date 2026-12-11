//! Bounded request/reply exchange with an EOS runtime worker.
use std::{path::Path, time::Duration};
use serde_json::Value;

const MAX_NATIVE_REPLY: usize = 24 * 1024 * 1024;

pub(crate) fn exchange(socket: &Path, body: &Value) -> Result<Value, String> {
  let bytes = serde_json::to_vec(body).map_err(|e| e.to_string())?;
  if bytes.len() > 64 * 1024 {
    return Err("native command too large".into());
  }
  let reply = island_foundation::unix_stream::exchange_to_eof(
    socket,
    &bytes,
    MAX_NATIVE_REPLY,
    Duration::from_secs(2),
  )
  .map_err(|error| error.to_string())?;
  serde_json::from_slice(&reply).map_err(|e| e.to_string())
}
