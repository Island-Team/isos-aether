//! Direct reads of the manager and owner JSONL files.

use super::{CorrelationFilter, CurrentError, CurrentQuery, LogStore, cursor, level_rank, valid_source};
use crate::app::config::Paths;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
  fs::{self, OpenOptions},
  io::{BufRead, BufReader, Read, Seek, SeekFrom},
  os::unix::fs::{MetadataExt, OpenOptionsExt},
  path::PathBuf,
};

#[derive(Default, Serialize, Deserialize)]
struct Cursor {
  filter: String,
  run_id: String,
  files: std::collections::BTreeMap<String, FileCursor>,
}

#[derive(Default, Serialize, Deserialize)]
struct FileCursor {
  identity: String,
  offset: u64,
  discarding: bool,
}

struct Row {
  core: usize,
  end: u64,
  value: Value,
}

fn core_paths(store: &LogStore, rates: bool) -> Vec<(String, PathBuf)> {
  let mut files = fs::read_dir(store.root())
    .into_iter()
    .flatten()
    .filter_map(Result::ok)
    .filter_map(|entry| {
      let name = entry.file_name().into_string().ok()?;
      let stem = name.strip_suffix(".jsonl")?;
      let stem = if rates {
        stem.strip_prefix("port-rate-")?
      } else {
        stem
      };
      (matches!(stem, "isos" | "ei" | "eos" | "launcher")
        || stem.strip_prefix("eos-").is_some_and(valid_source))
      .then(|| (stem.to_owned(), entry.path()))
    })
    .collect::<Vec<_>>();
  files.sort_by(|a, b| a.0.cmp(&b.0));
  files
}

fn core_name(stem: &str) -> &str {
  if stem.starts_with("eos-") {
    "eos"
  } else {
    stem
  }
}

fn invalid(code: &'static str, path: &'static str, message: &'static str) -> CurrentError {
  CurrentError {
    code,
    path,
    message,
    status: 400,
  }
}

pub(super) fn source_matches(selected: &str, core: &str, actual: &str) -> bool {
  selected == "all"
    || selected == core
    || (selected == "services" && actual.starts_with("isos.runtime.service-"))
    || actual.contains(&format!(".{selected}."))
    || actual
      .split('@')
      .next()
      .is_some_and(|name| name.ends_with(&format!(".{selected}")))
}

pub(super) fn has_event_code(record: &Value) -> bool {
  record["event_code"].as_str().is_some_and(|code| {
    !code.is_empty()
      && code.len() <= 128
      && code
        .bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
  })
}

fn read(
  store: &LogStore,
  _paths: &Paths,
  scope_run_id: Option<&str>,
  query: CurrentQuery<'_>,
  rates: bool,
) -> Result<Value, CurrentError> {
  if !matches!(query.source, "all" | "services") && !valid_source(query.source) {
    return Err(invalid(
      "log_source_invalid",
      "/query/source",
      "Log source invalid",
    ));
  }
  let rank = level_rank(query.level)
    .ok_or_else(|| invalid("log_level_invalid", "/query/level", "Log level invalid"))?;
  if !(1..=200).contains(&query.limit) {
    return Err(invalid(
      "log_limit_invalid",
      "/query/limit",
      "Log limit invalid",
    ));
  }
  if query
    .node_path
    .is_some_and(|path| path.len() > 256 || !path.starts_with('/'))
  {
    return Err(invalid(
      "log_node_path_invalid",
      "/query/node_path",
      "Log node path invalid",
    ));
  }
  if query
    .correlation_id
    .is_some_and(|id| id.len() > 64 || id.is_empty())
  {
    return Err(invalid(
      "log_correlation_id_invalid",
      "/query/correlation_id",
      "Log correlation ID invalid",
    ));
  }
  let correlation = CorrelationFilter::new(query.correlation_id);
  let (run_id, known) = store.run_identity();
  let manager_id = store
    .manager_scope_id()
    .unwrap_or_else(|| crate::runtime::manager::manager_session_id().to_owned());
  let (kind, run_id) = match (scope_run_id, run_id, known) {
    (Some(id), _, _) if id.starts_with('m') => ("manager_session", id.to_owned()),
    (Some(id), _, _) => ("deployment_run", id.to_owned()),
    (None, Some(id), "known") => ("deployment_run", id),
    _ => ("manager_session", manager_id.clone()),
  };
  let filter = {
    use sha2::{Digest, Sha256};
    let fields = (
      query.source,
      query.level,
      query.node_path,
      query.correlation_id,
    );
    let mut hash = Sha256::new();
    if rates {
      hash.update(b"port-rates");
    }
    hash.update(serde_json::to_vec(&fields).expect("string fields serialize"));
    hex::encode(hash.finalize())
  };
  let mut cursor = if let Some(raw) = query.cursor {
    if raw.len() > 4096 || !raw.is_ascii() {
      return Err(invalid(
        "log_cursor_invalid",
        "/query/cursor",
        "Log cursor invalid",
      ));
    }
    let parts: Vec<_> = raw.split('.').collect();
    if parts.len() != 3 || parts[0] != "lf2" {
      return Err(invalid(
        "log_cursor_invalid",
        "/query/cursor",
        "Log cursor invalid",
      ));
    }
    let token = parts[1];
    let actual = URL_SAFE_NO_PAD
      .decode(parts[2])
      .map_err(|_| invalid("log_cursor_invalid", "/query/cursor", "Log cursor invalid"))?;
    let key = cursor::key(store)
      .map_err(|_| invalid("log_cursor_invalid", "/query/cursor", "Log cursor invalid"))?;
    let expected = cursor::mac(&key, token.as_bytes());
    if actual.len() != 32
      || actual
        .iter()
        .zip(expected)
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        != 0
    {
      return Err(invalid(
        "log_cursor_invalid",
        "/query/cursor",
        "Log cursor invalid",
      ));
    }
    let bytes = URL_SAFE_NO_PAD
      .decode(token)
      .map_err(|_| invalid("log_cursor_invalid", "/query/cursor", "Log cursor invalid"))?;
    if bytes.len() > 3000 {
      return Err(invalid(
        "log_cursor_invalid",
        "/query/cursor",
        "Log cursor invalid",
      ));
    }
    serde_json::from_slice::<Cursor>(&bytes)
      .map_err(|_| invalid("log_cursor_invalid", "/query/cursor", "Log cursor invalid"))?
  } else {
    Cursor::default()
  };
  if query.cursor.is_some() && cursor.filter != filter {
    return Err(invalid(
      "log_cursor_filter_mismatch",
      "/query/cursor",
      "Log cursor filters changed",
    ));
  }
  let run_changed = query.cursor.is_some() && cursor.run_id != run_id;
  if run_changed {
    cursor.files = Default::default();
  }
  cursor.filter = filter;
  cursor.run_id = run_id.clone();
  let mut rows = Vec::new();
  let mut rotated = false;
  let mut gaps = Vec::new();
  let files = core_paths(store, rates);
  cursor
    .files
    .retain(|stem, _| files.iter().any(|(current, _)| current == stem));
  for (index, (stem, path)) in files.iter().enumerate() {
    let Ok(mut file) = OpenOptions::new()
      .read(true)
      .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
      .open(path)
    else {
      continue;
    };
    let Ok(meta) = file.metadata() else { continue };
    if !meta.is_file() || meta.nlink() != 1 || meta.uid() != unsafe { libc::geteuid() } {
      continue;
    }
    let identity = format!("{:x}-{:x}", meta.dev(), meta.ino());
    let state = cursor.files.entry(stem.clone()).or_default();
    if !state.identity.is_empty() && (state.identity != identity || state.offset > meta.len()) {
      rotated = true;
      state.offset = 0;
      state.discarding = false;
    }
    state.identity = identity;
    if file.seek(SeekFrom::Start(state.offset)).is_err() {
      continue;
    }
    let mut reader = BufReader::new(file);
    let mut offset = state.offset;
    let mut scanned = 0usize;
    let mut matched = 0usize;
    let mut discarding = state.discarding;
    while scanned < 262_144 && matched < query.limit {
      let mut raw = Vec::new();
      let Ok(size) = Read::by_ref(&mut reader)
        .take(8193)
        .read_until(b'\n', &mut raw)
      else {
        break;
      };
      if size == 0 {
        break;
      }
      if discarding {
        offset += size as u64;
        scanned += size;
        if raw.last() == Some(&b'\n') {
          discarding = false;
        }
        continue;
      }
      if raw.last() != Some(&b'\n') {
        if size < 8193 {
          break;
        }
        offset += size as u64;
        scanned += size;
        discarding = true;
        gaps.push(json!({"code":"log_collector_gap","count":null}));
        continue;
      }
      offset += size as u64;
      scanned += size;
      if raw.len() > 8192 {
        gaps.push(json!({"code":"log_collector_gap","count":null}));
        continue;
      }
      let Ok(mut value) = serde_json::from_slice::<Value>(&raw) else {
        gaps.push(json!({"code":"log_collector_gap","count":null}));
        continue;
      };
      if rates && value["event_code"] != "port_rate_sample" {
        continue;
      }
      if !has_event_code(&value) {
        gaps.push(json!({"code":"log_collector_gap","count":null}));
        continue;
      }
      let core = if stem == "launcher" {
        "isos"
      } else {
        core_name(stem)
      };
      let Some(source) = value["source"].as_str() else {
        continue;
      };
      let Some(timestamp) = value["timestamp"].as_str() else {
        continue;
      };
      if chrono::DateTime::parse_from_rfc3339(timestamp).is_err()
        || !source.starts_with(&format!("{core}."))
        || !source.ends_with("@aether-v0.2.2")
      {
        continue;
      }
      if !source_matches(query.source, core, source) {
        continue;
      }
      if !value["level"]
        .as_str()
        .and_then(level_rank)
        .is_some_and(|level| level >= rank)
      {
        continue;
      }
      if query
        .node_path
        .is_some_and(|path| value["node_path"].as_str() != Some(path))
      {
        continue;
      }
      if !correlation.matches(value["correlation_id"].as_str()) {
        continue;
      }
      if !value["message"]
        .as_str()
        .is_some_and(|message| message.len() <= 4096)
      {
        continue;
      }
      value["core"] = json!(core);
      let record_run = value["run_id"].as_str();
      let initialization = record_run == Some(manager_id.as_str())
        || (value["run_id"].is_null() && (core != "isos" || stem == "launcher"));
      if record_run != Some(&run_id)
        && !initialization
        && !(core != "isos" && kind == "manager_session")
      {
        continue;
      }
      // This is a feed classification, not a field that producers can set.
      if let Some(fields) = value.get_mut("fields").and_then(Value::as_object_mut) {
        fields.remove("log_scope");
      }
      if initialization {
        if !value["fields"].is_object() {
          value["fields"] = json!({});
        }
        value["fields"]["log_scope"] = json!("manager_initialization");
      }
      rows.push(Row {
        core: index,
        end: offset,
        value,
      });
      matched += 1;
    }
    if matched == 0 {
      state.offset = offset;
      state.discarding = discarding;
    }
  }
  rows.sort_by(|a, b| {
    a.value["timestamp"]
      .as_str()
      .cmp(&b.value["timestamp"].as_str())
      .then(a.core.cmp(&b.core))
      .then(a.end.cmp(&b.end))
  });
  let mut output = Vec::new();
  for row in rows.into_iter().take(query.limit) {
    let file = cursor
      .files
      .get_mut(&files[row.core].0)
      .expect("scanned log file");
    file.offset = row.end;
    file.discarding = false;
    output.push(row.value);
  }
  if run_changed {
    gaps.push(json!({"code":"log_run_changed","count":null}));
  }
  if rotated {
    gaps.push(json!({"code":"log_cursor_expired","count":null}));
  }
  let token = URL_SAFE_NO_PAD.encode(
    serde_json::to_vec(&cursor)
      .map_err(|_| invalid("log_cursor_invalid", "/query/cursor", "Log cursor invalid"))?,
  );
  let key = cursor::key(store)
    .map_err(|_| invalid("log_cursor_invalid", "/query/cursor", "Log cursor invalid"))?;
  let signature = URL_SAFE_NO_PAD.encode(cursor::mac(&key, token.as_bytes()));
  Ok(json!({
    "scope":{"kind":kind,"run_id":run_id,"active_revision":query.active_revision},
    "anchor":{"kind":if kind == "deployment_run" {"first_ready_or_failure"} else {"first_prelaunch_failure"},"state":"pending","event":null},
    "lines":output,"next_cursor":format!("lf2.{token}.{signature}"),"rotated":rotated,"diagnostics":gaps
  }))
}

pub(super) fn read_current(
  store: &LogStore,
  paths: &Paths,
  run_id: Option<&str>,
  query: CurrentQuery<'_>,
) -> Result<Value, CurrentError> {
  read(store, paths, run_id, query, false)
}

pub(super) fn read_rates(
  store: &LogStore,
  paths: &Paths,
  run_id: &str,
  query: CurrentQuery<'_>,
) -> Result<Value, CurrentError> {
  read(store, paths, Some(run_id), query, true)
}

pub(super) fn tail(
  store: &LogStore,
  source: &str,
  level: &str,
  limit: usize,
) -> anyhow::Result<Vec<Value>> {
  anyhow::ensure!((1..=1000).contains(&limit), "log limit must be 1..1000");
  let rank = level_rank(level).ok_or_else(|| anyhow::anyhow!("invalid log level"))?;
  anyhow::ensure!(
    matches!(
      source,
      "all" | "isos" | "eos" | "ei" | "launcher" | "install"
    ),
    "invalid log source"
  );
  let mut files = core_paths(store, false);
  files.push(("install".to_owned(), store.root().join("install.jsonl")));
  let mut output = Vec::new();
  for (stem, path) in files {
    let core = core_name(&stem);
    if source != "all" && source != core {
      continue;
    }
    let Ok(file) = OpenOptions::new()
      .read(true)
      .custom_flags(libc::O_NOFOLLOW)
      .open(&path)
    else {
      continue;
    };
    let mut reader = BufReader::new(file);
    let mut consumed = 0usize;
    while consumed < 8_388_608 {
      let mut raw = Vec::new();
      let size = Read::by_ref(&mut reader)
        .take(8193)
        .read_until(b'\n', &mut raw)?;
      if size == 0 {
        break;
      }
      consumed += size;
      if raw.last() != Some(&b'\n') || raw.len() > 8192 {
        continue;
      }
      let Ok(value) = serde_json::from_slice::<Value>(&raw) else {
        continue;
      };
      if !has_event_code(&value) {
        continue;
      }
      if !value["source"].as_str().is_some_and(|text| {
        let module = text.split('@').next().unwrap_or("");
        let expected = if matches!(core, "launcher" | "install") {
          format!("isos.{core}")
        } else {
          core.to_owned()
        };
        module == expected || module.starts_with(&format!("{expected}."))
      }) {
        continue;
      }
      if !value["level"]
        .as_str()
        .and_then(level_rank)
        .is_some_and(|value| value >= rank)
      {
        continue;
      }
      if value["timestamp"]
        .as_str()
        .and_then(|text| chrono::DateTime::parse_from_rfc3339(text).ok())
        .is_none()
      {
        continue;
      }
      output.push(value);
    }
  }
  output.sort_by(|a, b| a["timestamp"].as_str().cmp(&b["timestamp"].as_str()));
  Ok(
    output
      .into_iter()
      .rev()
      .take(limit)
      .collect::<Vec<_>>()
      .into_iter()
      .rev()
      .collect(),
  )
}

#[cfg(test)]
mod tests {
  #[test]
  fn browser_source_filter_matches_terminal_component_before_version() {
    assert!(super::source_matches(
      "browser",
      "isos",
      "isos.ui.browser@aether-v0.2.2"
    ));
    assert!(!super::source_matches(
      "browser",
      "isos",
      "isos.ui.browser_other@aether-v0.2.2"
    ));
  }

  use super::*;
  use std::{fs, io::Write};

  fn query<'a>(cursor: Option<&'a str>, limit: usize) -> CurrentQuery<'a> {
    CurrentQuery {
      source: "all",
      level: "info",
      node_path: None,
      correlation_id: None,
      cursor,
      limit,
      active_revision: None,
    }
  }

  #[test]
  fn rate_feed_uses_separate_files_and_returns_cursor_deltas() {
    let (_temp, paths, store) = startup_store();
    let run = "run_a";
    let mut record = json!({
      "timestamp":"2026-12-15T00:00:00Z", "source":"ei.node.runtime@aether-v0.2.2",
      "level":"info", "event_code":"node_started", "run_id":run, "message":"Started"
    });
    fs::write(store.root().join("ei.jsonl"), format!("{record}\n")).unwrap();
    let general = read_current(&store, &paths, Some(run), query(None, 10)).unwrap();
    crate::interfaces::client::validate("CurrentLogPage", &general).unwrap();
    assert!(general["lines"][0].get("fields").is_none());
    record["event_code"] = json!("port_rate_sample");
    record["fields"] = json!({"rate_hz":2.0});
    let rate_path = store.root().join("port-rate-ei.jsonl");
    fs::write(&rate_path, format!("{record}\n")).unwrap();
    let first = read_rates(&store, &paths, run, query(None, 1)).unwrap();
    assert_eq!(first["lines"][0]["fields"]["rate_hz"], 2.0);
    let cursor = first["next_cursor"].as_str();
    let empty = read_rates(&store, &paths, run, query(cursor, 1)).unwrap();
    assert!(empty["lines"].as_array().unwrap().is_empty());
    record["fields"]["rate_hz"] = json!(4.0);
    writeln!(
      OpenOptions::new().append(true).open(&rate_path).unwrap(),
      "{record}"
    )
    .unwrap();
    let next = read_rates(&store, &paths, run, query(cursor, 1)).unwrap();
    assert_eq!(next["lines"][0]["fields"]["rate_hz"], 4.0);
  }

  fn startup_store() -> (tempfile::TempDir, Paths, LogStore) {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data/isos"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    fs::create_dir_all(&paths.runtime).unwrap();
    let store = LogStore::new(&paths, "demo").unwrap();
    (temp, paths, store)
  }

  const ROOT: &str = "id1_0123456789abcdef0123456789abcdef";

  #[test]
  fn correlation_scope_matches_only_parsed_descendants_or_exact_legacy() {
    let child = format!("{ROOT}_1");
    let descendant = format!("{child}_2");
    let tenth = format!("{ROOT}_10");
    let malformed = format!("{ROOT}_01");
    let other = "id1_ffffffffffffffffffffffffffffffff_1";
    let scope = CorrelationFilter::new(Some(&child));
    assert!(scope.matches(Some(&child)));
    assert!(scope.matches(Some(&descendant)));
    for value in [ROOT, &tenth, &malformed, other, "legacy"] {
      assert!(!scope.matches(Some(value)), "{value}");
    }
    assert!(!scope.matches(None));
    let root = CorrelationFilter::new(Some(ROOT));
    assert!(root.matches(Some(ROOT)));
    assert!(root.matches(Some(&descendant)));
    assert!(!root.matches(Some(&malformed)));
    assert!(!root.matches(Some(other)));
    let legacy = CorrelationFilter::new(Some("legacy"));
    assert!(legacy.matches(Some("legacy")));
    assert!(!legacy.matches(Some("legacy_1")));
    let malformed_scope = CorrelationFilter::new(Some(&malformed));
    assert!(malformed_scope.matches(Some(&malformed)));
    assert!(!malformed_scope.matches(Some(&format!("{malformed}_2"))));
    assert!(!malformed_scope.matches(Some(&descendant)));
    assert!(CorrelationFilter::new(None).matches(None));
  }

  #[test]
  fn correlation_scope_paginates_without_prefix_collisions_and_keeps_cursor_filters() {
    let (_temp, paths, store) = startup_store();
    let scope = store.startup_scope_id();
    let child = format!("{ROOT}_1");
    let tenth = format!("{ROOT}_10");
    let descendant = format!("{child}_2");
    let malformed = format!("{ROOT}_01");
    for id in [
      &child,
      &tenth,
      &descendant,
      &malformed,
      "legacy",
      "legacy_1",
    ] {
      store
        .append_event_context(
          "isos",
          "info",
          "operation_progress",
          "Fixture operation",
          super::super::LogContext {
            run_id: Some(&scope),
            correlation_id: Some(id),
            node_path: None,
            fields: json!({}),
          },
        )
        .unwrap();
    }
    let filtered = |cursor, limit, correlation_id| CurrentQuery {
      correlation_id: Some(correlation_id),
      ..query(cursor, limit)
    };
    let first = read_current(&store, &paths, Some(&scope), filtered(None, 1, &child)).unwrap();
    assert_eq!(first["lines"].as_array().unwrap().len(), 1);
    assert_eq!(first["lines"][0]["correlation_id"], child);
    let next = read_current(
      &store,
      &paths,
      Some(&scope),
      filtered(first["next_cursor"].as_str(), 1, &child),
    )
    .unwrap();
    assert_eq!(next["lines"].as_array().unwrap().len(), 1);
    assert_eq!(next["lines"][0]["correlation_id"], descendant);
    let done = read_current(
      &store,
      &paths,
      Some(&scope),
      filtered(next["next_cursor"].as_str(), 1, &child),
    )
    .unwrap();
    assert!(done["lines"].as_array().unwrap().is_empty());
    let changed = read_current(
      &store,
      &paths,
      Some(&scope),
      filtered(done["next_cursor"].as_str(), 1, ROOT),
    )
    .unwrap_err();
    assert_eq!(changed.code, "log_cursor_filter_mismatch");
    assert_eq!(changed.path, "/query/cursor");
    let all = read_current(&store, &paths, Some(&scope), filtered(None, 10, ROOT)).unwrap();
    assert_eq!(all["lines"].as_array().unwrap().len(), 3);
    let legacy = read_current(&store, &paths, Some(&scope), filtered(None, 10, "legacy")).unwrap();
    assert_eq!(legacy["lines"].as_array().unwrap().len(), 1);
    assert_eq!(legacy["lines"][0]["correlation_id"], "legacy");
  }

  #[test]
  fn launcher_and_installer_root_and_child_modules_are_visible() {
    let (_temp, _paths, store) = startup_store();
    for stem in ["launcher", "install"] {
      for module in [format!("isos.{stem}"), format!("isos.{stem}.build")] {
        let event = json!({"timestamp":"2026-11-29T00:00:00Z","level":"info",
          "source":format!("{module}@aether-v0.2.2"),"event_code":"diagnostic_message","message":"ready"});
        island_foundation::logging::append_record(
          store.root(),
          stem,
          &event,
          Default::default(),
          &Default::default(),
        )
        .unwrap();
      }
      assert_eq!(tail(&store, stem, "info", 10).unwrap().len(), 2);
    }
    assert_eq!(tail(&store, "all", "info", 10).unwrap().len(), 4);
  }

  #[test]
  fn startup_manager_progress_is_visible_after_a_previous_stopped_run() {
    let (_temp, paths, store) = startup_store();
    store.publish_run("rold").unwrap();
    store
      .append_event_context(
        "isos",
        "info",
        "deployment_stopped",
        "Previous run stopped",
        super::super::LogContext {
          run_id: Some("rold"),
          correlation_id: None,
          node_path: None,
          fields: json!({}),
        },
      )
      .unwrap();
    store
      .append_event("isos", "info", "operation_progress", "Checking graph")
      .unwrap();
    let scope = store.startup_scope_id();
    let page = read_current(&store, &paths, Some(&scope), query(None, 10)).unwrap();
    assert_eq!(page["scope"]["kind"], "manager_session");
    assert_eq!(page["scope"]["run_id"], scope);
    assert_eq!(page["anchor"]["state"], "pending");
    assert_eq!(page["lines"].as_array().unwrap().len(), 1);
    assert_eq!(page["lines"][0]["message"], "Checking graph");
    // Leaving startup retains the last admitted run's historical view.
    let stopped = read_current(&store, &paths, None, query(None, 10)).unwrap();
    assert_eq!(stopped["scope"]["run_id"], "rold");
    assert_eq!(stopped["lines"][0]["message"], "Previous run stopped");
  }

  #[test]
  fn pending_receipt_progress_changes_scope_before_any_owner_is_ready() {
    let (_temp, paths, store) = startup_store();
    store.publish_run("rold").unwrap();
    store
      .append_event("isos", "info", "operation_progress", "Checking graph")
      .unwrap();
    let manager_scope = store.startup_scope_id();
    let preparing = read_current(&store, &paths, Some(&manager_scope), query(None, 10)).unwrap();
    let cursor = preparing["next_cursor"].as_str().unwrap();
    fs::write(
      paths.runtime.join("demo.owner-run.json"),
      br#"{"run_id":"rnew","pending":true}"#,
    )
    .unwrap();
    store
      .append_event(
        "isos",
        "info",
        "operation_progress",
        "Waiting for simulator readiness",
      )
      .unwrap();
    let pending_scope = store.startup_scope_id();
    let page = read_current(
      &store,
      &paths,
      Some(&pending_scope),
      query(Some(cursor), 10),
    )
    .unwrap();
    assert_eq!(page["scope"]["kind"], "deployment_run");
    assert_eq!(page["scope"]["run_id"], "rnew");
    assert!(page["scope"]["active_revision"].is_null());
    assert_eq!(page["anchor"]["state"], "pending");
    assert_eq!(page["lines"].as_array().unwrap().len(), 2);
    assert_eq!(page["lines"][0]["message"], "Checking graph");
    assert_eq!(
      page["lines"][1]["message"],
      "Waiting for simulator readiness"
    );
    assert!(
      page["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["code"] == "log_run_changed")
    );
    // Active status with the same run keeps the diagnostic scope and cursor.
    let ready = read_current(
      &store,
      &paths,
      Some("rnew"),
      query(page["next_cursor"].as_str(), 10),
    )
    .unwrap();
    assert!(ready["diagnostics"].as_array().unwrap().is_empty());
    assert!(ready["lines"].as_array().unwrap().is_empty());
  }

  #[test]
  fn startup_scope_ignores_oversized_or_symlinked_receipts() {
    let (_temp, paths, store) = startup_store();
    let receipt = paths.runtime.join("demo.owner-run.json");
    let manager = store.startup_scope_id();
    fs::write(&receipt, vec![b' '; 32_769]).unwrap();
    assert_eq!(store.startup_scope_id(), manager);
    fs::remove_file(&receipt).unwrap();
    let target = paths.runtime.join("other-receipt.json");
    fs::write(&target, br#"{"run_id":"rforeign"}"#).unwrap();
    std::os::unix::fs::symlink(target, &receipt).unwrap();
    assert_eq!(store.startup_scope_id(), manager);
  }

  #[test]
  fn merges_three_local_files_with_signed_cursor() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data/isos"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let store = LogStore::new(&paths, "demo").unwrap();
    let run_id = store.manager_scope_id().unwrap();
    for (stem, time) in [
      ("isos", "2026-11-09T09:00:00Z"),
      ("eos-primary", "2026-11-09T09:00:01Z"),
      ("ei", "2026-11-09T09:00:02Z"),
    ] {
      let core = core_name(stem);
      let path = store.root().join(format!("{stem}.jsonl"));
      fs::create_dir_all(path.parent().unwrap()).unwrap();
      let mut file = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
        .unwrap();
      writeln!(file, "{}", json!({"timestamp":time,"level":"info","source":format!("{core}.runtime.health.worker@aether-v0.2.2"),"event_code":"diagnostic_message","message":core,"run_id":run_id})).unwrap();
    }
    let mut cursor = None;
    let mut seen = Vec::new();
    for _ in 0..3 {
      let page = read_current(&store, &paths, None, query(cursor.as_deref(), 1)).unwrap();
      seen.push(page["lines"][0]["message"].as_str().unwrap().to_owned());
      cursor = page["next_cursor"].as_str().map(str::to_owned);
      assert!(cursor.as_ref().unwrap().len() <= 4096);
    }
    assert_eq!(seen, ["isos", "eos", "ei"]);
    let page = read_current(&store, &paths, None, query(cursor.as_deref(), 1)).unwrap();
    assert!(page["lines"].as_array().unwrap().is_empty());
    let mut bad = cursor.unwrap();
    bad.push('x');
    assert_eq!(
      read_current(&store, &paths, None, query(Some(&bad), 1))
        .unwrap_err()
        .code,
      "log_cursor_invalid"
    );
  }

  #[test]
  fn ignores_other_core_prefix_and_symlink() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data/isos"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let store = LogStore::new(&paths, "demo").unwrap();
    let eos = store.root().join("eos.jsonl");
    fs::create_dir_all(eos.parent().unwrap()).unwrap();
    let target = temp.path().join("outside");
    fs::write(&target, format!("{}\n", json!({"timestamp":"2026-11-09T09:00:00Z","level":"error","source":"eos.fake@aether-v0.2.2","event_code":"diagnostic_message","message":"outside"}))).unwrap();
    std::os::unix::fs::symlink(&target, &eos).unwrap();
    let page = read_current(&store, &paths, None, query(None, 10)).unwrap();
    assert!(page["lines"].as_array().unwrap().is_empty());
  }

  #[test]
  fn current_scope_skips_previous_run_and_oversized_line() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data/isos"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let store = LogStore::new(&paths, "demo").unwrap();
    store.publish_run("rnew").unwrap();
    let eos = store.root().join("eos.jsonl");
    fs::create_dir_all(eos.parent().unwrap()).unwrap();
    let mut file = fs::OpenOptions::new()
      .append(true)
      .create(true)
      .open(eos)
      .unwrap();
    writeln!(file, "{}", json!({"timestamp":"2026-11-09T09:00:00Z","level":"error","source":"eos.owner_service.rs@aether-v0.2.2","event_code":"diagnostic_message","message":"old","run_id":"rold"})).unwrap();
    writeln!(file, "{}", "x".repeat(20_000)).unwrap();
    writeln!(file, "{}", json!({"timestamp":"2026-11-09T09:00:01Z","level":"error","source":"eos.owner_service.rs@aether-v0.2.2","event_code":"diagnostic_message","message":"new","run_id":"rnew"})).unwrap();
    let page = read_current(&store, &paths, None, query(None, 10)).unwrap();
    assert_eq!(page["lines"].as_array().unwrap().len(), 1);
    assert_eq!(page["lines"][0]["message"], "new");
    assert_eq!(page["diagnostics"][0]["code"], "log_collector_gap");
  }

  #[test]
  fn launch_scope_replays_initialization_and_excludes_retired_runs() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data/isos"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let store = LogStore::new(&paths, "demo").unwrap();
    let session = store.startup_scope_id();
    for (file, source, message, run_id, second) in [
      ("launcher", "isos.launcher", "launcher init", None, 0),
      (
        "isos",
        "isos.setup",
        "manager init",
        Some(session.as_str()),
        1,
      ),
      ("eos", "eos.owner", "owner init", None, 2),
      ("eos", "eos.owner", "old run", Some("rold"), 3),
      ("eos", "eos.owner", "new run", Some("rnew"), 4),
    ] {
      let mut log = OpenOptions::new()
        .append(true)
        .create(true)
        .open(store.root().join(format!("{file}.jsonl")))
        .unwrap();
      writeln!(
        log,
        "{}",
        json!({
          "timestamp":format!("2026-12-13T04:05:0{second}Z"),
          "level":"info", "source":format!("{source}@aether-v0.2.2"),
          "event_code":"diagnostic_message", "message":message, "run_id":run_id
        })
      )
      .unwrap();
    }
    let before = read_current(&store, &paths, Some(&session), query(None, 10)).unwrap();
    store.publish_run("rnew").unwrap();
    let after = read_current(
      &store,
      &paths,
      None,
      query(before["next_cursor"].as_str(), 10),
    )
    .unwrap();
    assert_eq!(after["scope"]["run_id"], "rnew");
    let messages = after["lines"]
      .as_array()
      .unwrap()
      .iter()
      .map(|line| line["message"].as_str().unwrap())
      .collect::<Vec<_>>();
    assert_eq!(
      messages,
      ["launcher init", "manager init", "owner init", "new run"]
    );
    assert!(
      after["lines"].as_array().unwrap()[..3]
        .iter()
        .all(|line| line["fields"]["log_scope"] == "manager_initialization")
    );
    let next = read_current(
      &store,
      &paths,
      None,
      query(after["next_cursor"].as_str(), 10),
    )
    .unwrap();
    assert_eq!(next["lines"], json!([]));
  }

  #[test]
  fn idle_manager_scope_includes_retained_owner_history() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data/isos"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let store = LogStore::new(&paths, "demo").unwrap();
    let eos = store.root().join("eos.jsonl");
    fs::write(
      eos,
      format!(
        "{}\n",
        json!({"timestamp":"2026-11-09T09:00:00Z","level":"info","source":"eos.owner_service.rs@aether-v0.2.2","event_code":"diagnostic_message","message":"retained","run_id":"m-previous"})
      ),
    )
    .unwrap();
    let page = read_current(&store, &paths, None, query(None, 10)).unwrap();
    assert_eq!(page["scope"]["kind"], "manager_session");
    assert_eq!(page["lines"][0]["message"], "retained");
  }

  #[test]
  fn isos_records_attach_owner_run_identity() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data/isos"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    fs::create_dir_all(&paths.runtime).unwrap();
    fs::write(
      paths.runtime.join("demo.owner-run.json"),
      br#"{"run_id":"ractive"}"#,
    )
    .unwrap();
    let store = LogStore::new(&paths, "demo").unwrap();
    store
      .append_process("ui", "error", "ui_exit", "frontend exited")
      .unwrap();
    store
      .append_diagnostic("error", "owner_failed", "owner stopped")
      .unwrap();
    let page = read_current(&store, &paths, Some("ractive"), query(None, 10)).unwrap();
    let lines = page["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 2);
    assert!(lines.iter().all(|line| line["run_id"] == "ractive"));
  }

  #[test]
  fn direct_owner_files_keep_history_for_later_ui_reads() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data/isos"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let store = LogStore::new(&paths, "demo").unwrap();
    let entry = json!({
      "timestamp":"2026-11-15T12:00:00Z",
      "level":"warn",
      "source":"ei.runtime.owner.service@aether-v0.2.2",
      "event_code":"diagnostic_message","message":"worker unavailable"
    });
    let mut later_entry = entry.clone();
    later_entry["message"] = json!("worker restarted");
    fs::write(
      store.root().join("ei.jsonl"),
      format!("{entry}\nnot-json\n{later_entry}\n"),
    )
    .unwrap();
    let reopened = LogStore::new(&paths, "demo").unwrap();
    let page = read_current(&reopened, &paths, None, query(None, 10)).unwrap();
    assert_eq!(page["lines"][0]["message"], "worker unavailable");
    assert_eq!(page["lines"][0]["core"], "ei");
    let lines = page["lines"].as_array().unwrap();
    assert!(
      lines
        .iter()
        .any(|line| line["message"] == "worker restarted")
    );
    assert_eq!(page["diagnostics"][0]["code"], "log_collector_gap");
  }
}
