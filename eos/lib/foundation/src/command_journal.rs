//! Durable command records with owner-supplied identity and recovery policy.
//!
//! This layer knows persistence order, not actuator admission or device state.
use std::{
  fs::File,
  io::{BufRead, BufReader, Write},
  path::Path,
};
use serde_json::{json, Value};

pub fn append(
  journal: Option<&mut File>,
  event_id: &str,
  source_node: &str,
  result: &Value,
) -> std::io::Result<()> {
  if let Some(journal) = journal {
    serde_json::to_writer(
      &mut *journal,
      &json!({"event_id":event_id,"source_node":source_node,"result":result}),
    )?;
    journal.write_all(b"\n")?;
    journal.sync_all()?;
  }
  Ok(())
}

/// Replay in persisted order. The consumer validates fences before applying state.
/// Errors retain the successfully consumed prefix, matching a streaming journal.
pub fn replay(
  path: &Path,
  mut consume: impl FnMut(&str, &str, &Value) -> std::io::Result<()>,
) -> std::io::Result<()> {
  if !path.exists() {
    return Ok(());
  }
  for line in BufReader::new(File::open(path)?).lines() {
    let entry: Value = serde_json::from_str(&line?)?;
    let event_id = entry["event_id"]
      .as_str()
      .ok_or_else(|| std::io::Error::other("journal event missing"))?;
    let source = entry["source_node"]
      .as_str()
      .ok_or_else(|| std::io::Error::other("journal source missing"))?;
    consume(event_id, source, &entry["result"])?;
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn append_preserves_record_boundaries_and_sync_failures() {
    let mut bytes = Vec::new();
    // With no durable journal configured callers retain explicit in-memory behavior.
    append(None, "event", "owner", &json!({"status":"accepted"})).unwrap();
    let path = std::env::temp_dir().join(format!(
      "eos-journal-{}-{}",
      std::process::id(),
      std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos()
    ));
    let mut file = std::fs::OpenOptions::new()
      .read(true)
      .write(true)
      .create_new(true)
      .open(&path)
      .unwrap();
    append(
      Some(&mut file),
      "first",
      "owner",
      &json!({"status":"accepted"}),
    )
    .unwrap();
    append(
      Some(&mut file),
      "second",
      "owner",
      &json!({"status":"succeeded"}),
    )
    .unwrap();
    replay(&path, |event, source, result| {
      bytes.push((event.to_owned(), source.to_owned(), result.clone()));
      Ok(())
    })
    .unwrap();
    assert_eq!(bytes.len(), 2);
    assert_eq!(bytes[0].0, "first");
    assert_eq!(bytes[1].2["status"], "succeeded");
    file.write_all(b"{broken\n").unwrap();
    let mut consumed = 0;
    assert!(replay(&path, |_, _, _| {
      consumed += 1;
      Ok(())
    })
    .is_err());
    assert_eq!(consumed, 2);
    drop(file);
    let mut readonly = File::open(&path).unwrap();
    assert!(append(Some(&mut readonly), "third", "owner", &json!({})).is_err());
    std::fs::remove_file(path).unwrap();
  }
}
