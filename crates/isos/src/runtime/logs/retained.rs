//! Deployment-local event history independent of launch log replacement.

use super::*;

const RETENTION: isos_foundation::logging::WriteConfig = isos_foundation::logging::WriteConfig {
  max_bytes: 128 * 1024,
  backups: 3,
};

impl LogStore {
  pub(super) fn append_retained_record(&self, event_code: &str, event: &Value) -> Result<()> {
    let mut line = ordered_event(event)?;
    line.push(b'\n');
    let path = self.state.join(format!("{event_code}.jsonl"));
    isos_foundation::logging::append_bytes(&path, &line, RETENTION)?;
    Ok(())
  }

  pub(crate) fn recent_retained_records(
    paths: &Paths,
    deployment: &str,
    event_code: &str,
    limit: usize,
    mut select: impl FnMut(Value) -> Option<Value>,
  ) -> Result<Vec<Value>> {
    ensure!(source_valid(deployment), "invalid deployment for logs");
    ensure!(
      event_code_valid(event_code),
      "invalid retained event identity"
    );
    let state = paths.log_state(deployment);
    layout::inspect_directory(&state)?;
    let mut rows = Vec::new();
    let mut seen_files = std::collections::BTreeSet::new();
    for backup in 0..=RETENTION.backups {
      let filename = if backup == 0 {
        format!("{event_code}.jsonl")
      } else {
        format!("{event_code}.jsonl.{backup}")
      };
      let mut file = match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(state.join(filename))
      {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
        Err(error) => return Err(error.into()),
      };
      let meta = file.metadata()?;
      ensure!(
        meta.is_file() && meta.nlink() == 1 && meta.uid() == unsafe { libc::geteuid() },
        "unsafe manager event file"
      );
      if !seen_files.insert((meta.dev(), meta.ino())) {
        continue;
      }
      let budget = meta.len().min(RETENTION.max_bytes);
      if budget == 0 {
        continue;
      }
      let offset = meta.len() - budget;
      file.seek(SeekFrom::Start(offset))?;
      let mut buffer = Vec::with_capacity(budget as usize);
      file.take(budget).read_to_end(&mut buffer)?;
      for line in complete_lines(&buffer, offset != 0) {
        if line.len() < event_policy::MAX_STORED_LINE
          && let Ok(value) = serde_json::from_slice(line)
          && let Some(row) = select(value)
        {
          rows.push(row);
          if rows.len() == limit {
            return Ok(rows);
          }
        }
      }
    }
    Ok(rows)
  }
}

fn complete_lines(buffer: &[u8], truncated_start: bool) -> impl Iterator<Item = &[u8]> {
  // The read window can start inside a record or end during a concurrent append.
  let start = if truncated_start {
    buffer
      .iter()
      .position(|byte| *byte == b'\n')
      .map_or(buffer.len(), |at| at + 1)
  } else {
    0
  };
  let end = buffer.iter().rposition(|byte| *byte == b'\n').unwrap_or(0);
  buffer
    .get(start..end)
    .unwrap_or_default()
    .rsplit(|byte| *byte == b'\n')
    .filter(|line| !line.is_empty())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn retained_events_rotate_independently_of_launch_log_policy() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let paths = Paths {
      config: root.join("config"),
      data: root.join("data"),
      runtime: root.join("run"),
      qualification_projection: None,
    };
    let deployment = "default";
    let code = "test_retained";
    let recent = |limit| {
      LogStore::recent_retained_records(&paths, deployment, code, limit, |event| {
        Some(event["fields"]["index"].clone())
      })
      .unwrap()
    };
    assert!(recent(1).is_empty());
    assert!(!paths.log_state(deployment).exists());

    let log =
      LogStore::new(&paths, deployment)
        .unwrap()
        .with_policy(isos_foundation::logging::LogPolicy {
          level: "error".into(),
          ..Default::default()
        });
    let message = "x".repeat(2048);
    for index in 0..280 {
      log
        .append_retained_event_context(
          "isos",
          "info",
          code,
          &message,
          LogContext {
            run_id: None,
            correlation_id: None,
            node_path: None,
            fields: json!({"index":index}),
          },
        )
        .unwrap();
    }
    assert!(
      paths
        .log_state(deployment)
        .join("test_retained.jsonl.1")
        .exists()
    );
    assert!(
      !fs::read_to_string(log.root().join("isos.jsonl"))
        .unwrap()
        .contains(code)
    );
    let events = recent(280);
    let first_kept = events.last().unwrap().as_u64().unwrap();
    assert!(first_kept > 0);
    assert_eq!(
      events,
      (first_kept..280)
        .rev()
        .map(|index| json!(index))
        .collect::<Vec<_>>()
    );
  }

  #[test]
  fn scans_complete_lines_from_newest_to_oldest() {
    let fragment = b"first\nsecond\nthird\nincomplete";
    assert_eq!(
      complete_lines(fragment, false).collect::<Vec<_>>(),
      vec![&b"third"[..], &b"second"[..], &b"first"[..]]
    );
    assert_eq!(
      complete_lines(fragment, true).collect::<Vec<_>>(),
      vec![&b"third"[..], &b"second"[..]]
    );
    assert_eq!(complete_lines(b"incomplete", true).count(), 0);
  }
}
