//! Nonblocking delivery of bounded, host-attributed EOS node diagnostics.
use std::path::Path;
use std::sync::{OnceLock, mpsc};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use serde_json::{Value, json};

#[derive(Clone)]
pub(super) struct NodeDiagnostics {
  pointer: String,
  run_id: String,
  revision: String,
  instance: String,
}

enum Entry {
  Record(Value),
  Flush(mpsc::SyncSender<()>),
}

static LOST: AtomicU64 = AtomicU64::new(0);

fn queue() -> Option<&'static mpsc::SyncSender<Entry>> {
  static QUEUE: OnceLock<Option<mpsc::SyncSender<Entry>>> = OnceLock::new();
  QUEUE
    .get_or_init(|| {
      let dir = eos_lib::diagnostics::directory().ok()?;
      let (send, recv) = mpsc::sync_channel(256);
      std::thread::Builder::new()
        .name("eos-node-logs".into())
        .spawn(move || {
          while let Ok(entry) = recv.recv() {
            match entry {
              Entry::Record(record) => {
                write_losses(&dir);
                if eos_lib::diagnostics::append_record(&dir, &record).is_err() {
                  LOST.fetch_add(1, Ordering::Relaxed);
                }
              }
              Entry::Flush(done) => {
                write_losses(&dir);
                let _ = done.try_send(());
              }
            }
          }
        })
        .ok()?;
      Some(send)
    })
    .as_ref()
}

fn write_losses(dir: &Path) {
  let dropped = LOST.swap(0, Ordering::Relaxed);
  if dropped != 0
    && eos_lib::diagnostics::write(
      dir,
      "node_runtime",
      "warn",
      "eos_node_log_loss",
      &format!("Dropped {dropped} EOS node log records"),
      None,
    )
    .is_err()
  {
    LOST.fetch_add(dropped, Ordering::Relaxed);
  }
}

fn flush() {
  if let Some(queue) = queue() {
    let (done, reply) = mpsc::sync_channel(1);
    if queue.try_send(Entry::Flush(done)).is_ok() {
      let _ = reply.recv_timeout(Duration::from_millis(250));
    }
  }
}

pub(super) struct FlushOnExit;
impl Drop for FlushOnExit {
  fn drop(&mut self) {
    flush();
  }
}

impl NodeDiagnostics {
  pub(super) fn new(path: &str, run_id: &str, revision: &str, instance: &str) -> Option<Self> {
    let mut parts = path.split('/');
    let ("eos", Some(layer), Some(group), Some(node), None) = (
      parts.next()?,
      parts.next(),
      parts.next(),
      parts.next(),
      parts.next(),
    ) else {
      return None;
    };
    if ![layer, group, node].iter().all(|part| {
      !part.is_empty()
        && part.len() <= 48
        && part
          .bytes()
          .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    }) {
      return None;
    }
    Some(Self {
      pointer: format!("/cores/eos/layers/{layer}/groups/{group}/nodes/{node}"),
      run_id: run_id.to_owned(),
      revision: revision.to_owned(),
      instance: instance.to_owned(),
    })
  }

  pub(super) fn from_config(config: &Value) -> Option<Self> {
    Self::new(
      config["instance"]["path"].as_str()?,
      config["run_id"].as_str()?,
      config["revision"].as_str()?,
      config["eos_instance"].as_str().unwrap_or("eos"),
    )
  }

  pub(super) fn record(&self, level: &str, code: &str, message: &str, port: Option<&str>) {
    let mut fields = json!({});
    if let Some(port) = port {
      fields["port"] = json!(port);
    }
    self.record_fields(level, code, message, fields);
  }

  pub(super) fn record_fields(&self, level: &str, code: &str, message: &str, mut fields: Value) {
    let Some(queue) = queue() else {
      return;
    };
    let Ok(timestamp) = island_foundation::time::utc_timestamp() else {
      return;
    };
    fields["eos_instance"] = json!(self.instance);
    fields["revision"] = json!(self.revision);
    let record = json!({
      "timestamp": timestamp,
      "core": "eos",
      "source": concat!("eos.node_runtime@aether-v", env!("CARGO_PKG_VERSION")),
      "level": level,
      "event_code": code,
      "message": island_foundation::logging::sanitize_text(message, 4096),
      "run_id": self.run_id,
      "node_path": self.pointer,
      "fields": fields
    });
    if queue.try_send(Entry::Record(record)).is_err() {
      LOST.fetch_add(1, Ordering::Relaxed);
    }
  }

  pub(super) fn native(&self, severity: u32, message: &[u8]) {
    let level = match severity {
      0 | 1 => "debug",
      2 => "info",
      3 => "warn",
      4 => "error",
      _ => return,
    };
    if let Ok(message) = std::str::from_utf8(message) {
      self.record(level, "node_message", message, None);
    }
  }
}
