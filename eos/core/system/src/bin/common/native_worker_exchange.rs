//! Bounded request/reply exchange with an EOS runtime worker.
use std::{
  io::{Read, Write},
  path::Path,
  time::Duration,
};
use serde_json::Value;

const MAX_NATIVE_REPLY: u64 = 24 * 1024 * 1024;

pub(crate) fn exchange(socket: &Path, body: &Value) -> Result<Value, String> {
  let bytes = serde_json::to_vec(body).map_err(|e| e.to_string())?;
  if bytes.len() > 64 * 1024 {
    return Err("native command too large".into());
  }
  let mut worker = isos_foundation::bridge::connect_bounded(socket, Duration::from_secs(2))
    .map_err(|e| e.to_string())?;
  worker
    .set_read_timeout(Some(Duration::from_secs(2)))
    .map_err(|e| e.to_string())?;
  worker
    .set_write_timeout(Some(Duration::from_secs(2)))
    .map_err(|e| e.to_string())?;
  worker.write_all(&bytes).map_err(|e| e.to_string())?;
  worker
    .shutdown(std::net::Shutdown::Write)
    .map_err(|e| e.to_string())?;
  let mut reply = Vec::new();
  worker
    .take(MAX_NATIVE_REPLY + 1)
    .read_to_end(&mut reply)
    .map_err(|e| e.to_string())?;
  if reply.len() as u64 > MAX_NATIVE_REPLY {
    return Err("native reply too large".into());
  }
  serde_json::from_slice(&reply).map_err(|e| e.to_string())
}
