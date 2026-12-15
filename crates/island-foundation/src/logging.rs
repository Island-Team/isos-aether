//! Shared bounded sanitization, rendering and local log files. Owners retain
//! event admission and configuration; callers supply paths and rotation policy.
use serde_json::{Map, Value, json};
use std::{
  collections::BTreeMap,
  fs::{self, File, OpenOptions},
  io::{self, Write},
  os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
  path::{Path, PathBuf},
  sync::{Mutex, OnceLock},
  time::{Duration, Instant},
};

pub const MAX_RECORD_BYTES: usize = 65_536;
pub const MAX_RECORD_DEPTH: usize = 64;
const SECRET: &[&str] = &[
  "api_key",
  "apikey",
  "authorization",
  "cookie",
  "credential",
  "credentials",
  "passwd",
  "password",
  "secret",
  "token",
  "access_token",
  "refresh_token",
];
const EXCLUDED: &[&str] = &[
  "arguments",
  "audio",
  "body",
  "completion",
  "image",
  "images",
  "media",
  "payload",
  "prompt",
  "prompts",
  "provider_payload",
  "raw_provider_payload",
  "request",
  "response",
  "result",
  "transcript",
];
const EXCLUDED_PARTS: &[&str] = &[
  "arguments",
  "audio",
  "image",
  "media",
  "payload",
  "prompt",
  "transcript",
];

fn visible_controls(text: &str) -> String {
  let mut result = String::new();
  let canonical = text.replace("\r\n", "\n").replace('\r', "\n");
  for character in canonical.chars() {
    match character {
      '\n' => result.push_str("\\n"),
      '\r' => result.push_str("\\r"),
      '\t' => result.push_str("\\t"),
      other if other.is_control() => result.push_str(&format!("\\u{:04x}", other as u32)),
      other => result.push(other),
    }
  }
  result
}

pub fn sanitize_value(value: &Value, key: &str, depth: usize) -> Value {
  let key = key.to_ascii_lowercase().replace('-', "_");
  let parts: Vec<_> = key.split('_').collect();
  if EXCLUDED.contains(&key.as_str()) || parts.iter().any(|part| EXCLUDED_PARTS.contains(part)) {
    return json!("<excluded>");
  }
  if SECRET.contains(&key.as_str()) || parts.iter().any(|part| SECRET.contains(part)) {
    return json!("<redacted>");
  }
  if depth >= 6 {
    return json!("<max-depth>");
  }
  match value {
    Value::String(text) => {
      let lower = text.to_ascii_lowercase();
      if ["http://", "https://", "ws://", "wss://", "data:"]
        .iter()
        .any(|prefix| lower.starts_with(prefix))
      {
        return json!("<redacted-url>");
      }
      let mut chars = text.chars();
      let bounded: String = chars.by_ref().take(1024).collect();
      let bounded = if chars.next().is_some() {
        format!("{bounded}…<truncated>")
      } else {
        bounded
      };
      json!(sanitize_text(&visible_controls(&bounded), MAX_RECORD_BYTES))
    }
    Value::Array(items) => {
      let mut safe: Vec<_> = items
        .iter()
        .take(32)
        .map(|item| sanitize_value(item, "", depth + 1))
        .collect();
      if items.len() > 32 {
        safe.push(json!(format!("<truncated:{}>", items.len() - 32)));
      }
      Value::Array(safe)
    }
    Value::Object(items) => {
      let mut safe: Map<String, Value> = items
        .iter()
        .take(32)
        .map(|(key, item)| (key.clone(), sanitize_value(item, key, depth + 1)))
        .collect();
      if items.len() > 32 {
        safe.insert("_truncated_fields".into(), json!(items.len() - 32));
      }
      Value::Object(safe)
    }
    _ => value.clone(),
  }
}

fn skip_whitespace(text: &str, mut at: usize) -> usize {
  while let Some(character) = text[at..]
    .chars()
    .next()
    .filter(|character| character.is_whitespace())
  {
    at += character.len_utf8();
  }
  at
}

fn quoted_value_end(text: &str, start: usize) -> usize {
  let bytes = text.as_bytes();
  let quote = bytes[start];
  let width = if bytes
    .get(start..start + 3)
    .is_some_and(|value| value == [quote; 3])
  {
    3
  } else {
    1
  };
  let mut at = start + width;
  while at < bytes.len() {
    if bytes[at] == b'\\' {
      at = (at + 2).min(bytes.len());
    } else if bytes
      .get(at..at + width)
      .is_some_and(|value| value.iter().all(|value| *value == quote))
    {
      return at + width;
    } else {
      at += 1;
    }
  }
  // A parse failure can expose an unfinished value: no trailing text is safe
  // to distinguish from the credential until its closing quote is present.
  bytes.len()
}

fn redact_quoted_credentials(text: &str) -> String {
  let bytes = text.as_bytes();
  let mut output = String::new();
  let mut copied = 0;
  let mut at = 0;
  while at < bytes.len() {
    if !(bytes[at].is_ascii_alphanumeric() || matches!(bytes[at], b'_' | b'-')) {
      at += 1;
      continue;
    }
    let start = at;
    while at < bytes.len()
      && (bytes[at].is_ascii_alphanumeric() || matches!(bytes[at], b'_' | b'-'))
    {
      at += 1;
    }
    let key = text[start..at].to_ascii_lowercase().replace('-', "_");
    if !SECRET.iter().any(|secret| key.ends_with(secret)) {
      continue;
    }
    let mut delimiter = at;
    // JSON and TOML parser excerpts may quote the field name as well.
    if bytes
      .get(delimiter)
      .is_some_and(|byte| matches!(byte, b'\'' | b'"'))
    {
      delimiter += 1;
    }
    delimiter = skip_whitespace(text, delimiter);
    if !bytes
      .get(delimiter)
      .is_some_and(|byte| matches!(byte, b'=' | b':'))
    {
      continue;
    }
    let mut value = skip_whitespace(text, delimiter + 1);
    for scheme in ["bearer", "basic"] {
      if text
        .get(value..value + scheme.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(scheme))
      {
        let end = value + scheme.len();
        if bytes
          .get(end)
          .is_none_or(|byte| byte.is_ascii_whitespace() || matches!(byte, b'\'' | b'"'))
        {
          value = skip_whitespace(text, end);
          break;
        }
      }
    }
    if !bytes
      .get(value)
      .is_some_and(|byte| matches!(byte, b'\'' | b'"'))
    {
      continue;
    }
    output.push_str(&text[copied..value]);
    output.push_str("<redacted>");
    at = quoted_value_end(text, value);
    copied = at;
  }
  output.push_str(&text[copied..]);
  output
}

/// Bound UTF-8 output by bytes, remove control characters, and redact common
/// inline credentials and URLs. Structured fields should use sanitize_value.
pub fn sanitize_text(text: &str, max_bytes: usize) -> String {
  let cleaned: String = text
    .chars()
    .map(|c| if c.is_control() { ' ' } else { c })
    .collect();
  let cleaned = redact_quoted_credentials(&cleaned);
  let words: Vec<_> = cleaned.split_whitespace().collect();
  let mut result = Vec::new();
  let mut skip = 0;
  for (index, word) in words.iter().enumerate() {
    if skip > 0 {
      skip -= 1;
      continue;
    }
    let lower = word.to_ascii_lowercase().replace('-', "_");
    if let Some(at) = ["http://", "https://", "ws://", "wss://", "data:"]
      .iter()
      .filter_map(|prefix| lower.find(prefix))
      .min()
    {
      result.push(format!("{}<redacted-url>", &word[..at]));
      continue;
    }
    let marker = SECRET.iter().find_map(|key| {
      [format!("{key}="), format!("{key}:")]
        .into_iter()
        .find_map(|marker| lower.find(&marker).map(|at| (at, marker.len())))
    });
    if let Some((at, len)) = marker {
      result.push(format!("{}<redacted>", &word[..at + len]));
      if word[at + len..].eq_ignore_ascii_case("bearer")
        || word[at + len..].eq_ignore_ascii_case("basic")
      {
        skip = 1;
      } else if at + len == word.len() {
        skip = if words.get(index + 1).is_some_and(|next| {
          next.eq_ignore_ascii_case("bearer") || next.eq_ignore_ascii_case("basic")
        }) {
          2
        } else {
          1
        };
      }
    } else if SECRET.contains(&lower.as_str())
      && words
        .get(index + 1)
        .is_some_and(|next| matches!(*next, "=" | ":"))
    {
      result.push(format!("{word}=<redacted>"));
      skip = if words.get(index + 2).is_some_and(|next| {
        next.eq_ignore_ascii_case("bearer") || next.eq_ignore_ascii_case("basic")
      }) {
        3
      } else {
        2
      };
    } else {
      result.push((*word).to_owned());
    }
  }
  let output = result.join(" ");
  let mut end = output.len().min(max_bytes.min(MAX_RECORD_BYTES));
  while !output.is_char_boundary(end) {
    end -= 1;
  }
  output[..end].to_owned()
}

fn valid_token(value: &str, max: usize) -> bool {
  !value.is_empty() && value.len() <= max && !value.chars().any(char::is_control)
}
fn validate_event(event: &Value) -> Result<(), String> {
  let mut pending = vec![(event, 0usize)];
  let mut visited = 0usize;
  while let Some((value, depth)) = pending.pop() {
    visited += 1;
    if depth > MAX_RECORD_DEPTH || visited > MAX_RECORD_BYTES {
      return Err("event nesting or complexity exceeds bound".into());
    }
    let remaining = MAX_RECORD_BYTES.saturating_sub(visited + pending.len());
    match value {
      Value::Array(items) => {
        if items.len() > remaining {
          return Err("event complexity exceeds bound".into());
        }
        pending.extend(items.iter().map(|child| (child, depth + 1)));
      }
      Value::Object(items) => {
        if items.len() > remaining {
          return Err("event complexity exceeds bound".into());
        }
        pending.extend(items.values().map(|child| (child, depth + 1)));
      }
      _ => {}
    }
  }
  let object = event.as_object().ok_or("event must be an object")?;
  if object.len() > 64 {
    return Err("too many event fields".into());
  }
  for (key, max) in [
    ("timestamp", 64),
    ("source", 256),
    ("event_code", 128),
    ("message", 16384),
  ] {
    if !event[key]
      .as_str()
      .is_some_and(|value| valid_token(value, max))
    {
      return Err(format!("invalid event {key}"));
    }
  }
  if !matches!(
    event["level"].as_str(),
    Some("trace" | "debug" | "info" | "warn" | "error")
  ) {
    return Err("invalid event level".into());
  }
  if let Some(fields) = event.get("fields") {
    if !fields.is_null() && !fields.is_object() {
      return Err("event fields must be an object".into());
    }
  }
  if let Some(stream) = event.pointer("/fields/stream_id") {
    if !stream.as_str().is_some_and(|value| valid_token(value, 256)) {
      return Err("invalid fields.stream_id".into());
    }
  }
  for key in ["run_id", "correlation_id", "node_path"] {
    if let Some(value) = event.get(key) {
      if !value.is_null() && !value.as_str().is_some_and(|value| valid_token(value, 512)) {
        return Err(format!("invalid {key}"));
      }
    }
  }
  if serde_json::to_vec(event).map_err(|e| e.to_string())?.len() + 1 > MAX_RECORD_BYTES {
    return Err("event exceeds 64 KiB".into());
  }
  Ok(())
}

pub fn normalize_event(event: &Value) -> Result<Value, String> {
  normalize_event_with_clock(event, &crate::time::SystemClock)
}

/// Inject an explicit clock for deterministic logging and unavailable-UTC tests.
pub fn normalize_event_with_clock(
  event: &Value,
  clock: &dyn crate::time::Clock,
) -> Result<Value, String> {
  let mut event = event.as_object().ok_or("event must be an object")?.clone();
  if event.len() > 64 {
    return Err("too many event fields".into());
  }
  if !event.contains_key("timestamp") {
    event.insert(
      "timestamp".into(),
      json!(crate::time::utc_timestamp_with(clock)?),
    );
  }
  let level = event
    .get("level")
    .and_then(Value::as_str)
    .unwrap_or("info")
    .to_ascii_lowercase();
  event.insert(
    "level".into(),
    json!(if level == "warning" { "warn" } else { &level }),
  );
  for (key, value) in &mut event {
    if key == "message" {
      let text = value.as_str().ok_or("event message must be a string")?;
      *value = json!(sanitize_text(&visible_controls(text), 4096));
    } else if ![
      "timestamp",
      "level",
      "source",
      "event_code",
      "run_id",
      "correlation_id",
      "node_path",
    ]
    .contains(&key.as_str())
    {
      *value = sanitize_value(value, key, 0);
    }
  }
  let event = Value::Object(event);
  validate_event(&event)?;
  Ok(event)
}

/// Render an already-normalized event without rewriting source fields.
pub fn render_readable(event: &Value) -> Result<String, String> {
  let mut event = event.as_object().ok_or("event must be an object")?.clone();
  if let Some(message) = event.get_mut("message") {
    *message = json!(visible_controls(
      message.as_str().ok_or("event message must be a string")?
    ));
  }
  let event = Value::Object(event);
  validate_event(&event)?;
  let source = event["source"].as_str().unwrap();
  let module = source.split('@').next().unwrap_or(source);
  let node = event["node_path"]
    .as_str()
    .map(|path| format!("[{path}] "))
    .unwrap_or_default();
  Ok(format!(
    "{}@IsOS-aether-v{}[{}][{}]: {node}{}\n",
    module,
    env!("CARGO_PKG_VERSION"),
    event["level"].as_str().unwrap().to_ascii_uppercase(),
    event["timestamp"].as_str().unwrap(),
    event["message"].as_str().unwrap(),
  ))
}

/// Color the severity token for an interactive terminal. Files stay plain text.
pub fn color_readable(line: &str, level: &str) -> String {
  let color = match level.to_ascii_lowercase().as_str() {
    "error" => "31",
    "warn" | "warning" => "33",
    "info" => "32",
    "debug" => "34",
    "trace" => "90",
    _ => return line.to_owned(),
  };
  let marker = format!(
    "[{}]",
    if level.eq_ignore_ascii_case("warning") {
      "WARN".into()
    } else {
      level.to_ascii_uppercase()
    }
  );
  line.replacen(&marker, &format!("\x1b[{color}m{marker}\x1b[0m"), 1)
}

/// Resolved owner policy. The writer never reads environment or configuration.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct LogPolicy {
  pub level: String,
  pub detail: String,
  pub flow_interval_ms: u64,
}

impl Default for LogPolicy {
  fn default() -> Self {
    Self {
      level: "info".into(),
      detail: "standard".into(),
      flow_interval_ms: 1000,
    }
  }
}

impl LogPolicy {
  pub fn validate(&self) -> Result<(), String> {
    if level_rank(&self.level).is_none() {
      return Err("log level must be trace, debug, info, warn, or error".into());
    }
    if !matches!(self.detail.as_str(), "minimal" | "standard" | "verbose") {
      return Err("log detail must be minimal, standard, or verbose".into());
    }
    if !(100..=60_000).contains(&self.flow_interval_ms) {
      return Err("log flow_interval_ms must be 100..60000".into());
    }
    Ok(())
  }
}

/// Map canonical log levels to their ordering for filtering.
pub fn level_rank(level: &str) -> Option<u8> {
  match level {
    "trace" => Some(0),
    "debug" => Some(1),
    "info" => Some(2),
    "warn" => Some(3),
    "error" => Some(4),
    _ => None,
  }
}

fn log_kind(event: &Value) -> &str {
  event
    .pointer("/fields/log_kind")
    .and_then(Value::as_str)
    .unwrap_or("status")
}

/// Readable files contain operational status; data/flow observations stay JSONL.
/// Explicit flow/detail classification is retained even for warning/error data;
/// the owning runtime emits its operational failure separately.
pub fn should_write_readable(event: &Value, policy: &LogPolicy) -> bool {
  let Some(level) = event["level"].as_str().and_then(level_rank) else {
    return false;
  };
  level >= level_rank(&policy.level).unwrap_or(u8::MAX)
    && !matches!(log_kind(event), "flow" | "detail" | "measurement")
}

const MAX_FLOW_KEYS: usize = 256;

#[derive(Default)]
struct FlowWindow {
  last: Option<Duration>,
  suppressed: u64,
  reported: u64,
}

/// Process-local bounded sampling state, separate from domain event authority.
pub struct RecordFilter {
  epoch: Instant,
  flows: BTreeMap<String, FlowWindow>,
}

impl Default for RecordFilter {
  fn default() -> Self {
    Self {
      epoch: Instant::now(),
      flows: BTreeMap::new(),
    }
  }
}

impl RecordFilter {
  fn key(event: &Value) -> String {
    // Length-prefix components prevent source/node/run identities from aliasing.
    let mut key = String::new();
    for field in ["source", "event_code", "node_path", "run_id"] {
      let value = event[field].as_str().unwrap_or("");
      key.push_str(&format!("{}:{}", value.len(), value));
    }
    let stream = event
      .pointer("/fields/stream_id")
      .and_then(Value::as_str)
      .filter(|value| valid_token(value, 256))
      .unwrap_or("");
    key.push_str(&format!("{}:{}", stream.len(), stream));
    key
  }

  pub fn admit(&mut self, event: &Value, policy: &LogPolicy) -> bool {
    self.admit_at(event, policy, self.epoch.elapsed())
  }

  /// Supply elapsed monotonic time explicitly for deterministic owner tests.
  pub fn admit_at(&mut self, event: &Value, policy: &LogPolicy, now: Duration) -> bool {
    if policy.validate().is_err() {
      return false;
    }
    let Some(level) = event["level"].as_str().and_then(level_rank) else {
      return false;
    };
    if level < level_rank(&policy.level).unwrap_or(u8::MAX) {
      return false;
    }
    if level >= 3 {
      return true;
    }
    match (policy.detail.as_str(), log_kind(event)) {
      ("minimal", "flow" | "detail") | ("standard", "detail") => false,
      ("standard", "flow") => {
        let key = Self::key(event);
        if !self.flows.contains_key(&key) && self.flows.len() >= MAX_FLOW_KEYS - 1 {
          // Overflow shares one bounded window instead of evicting identities
          // and allowing a high-cardinality source to bypass the rate bound.
          return self.admit_overflow(policy, now);
        }
        Self::admit_window(self.flows.entry(key).or_default(), policy, now)
      }
      _ => true,
    }
  }

  fn admit_window(window: &mut FlowWindow, policy: &LogPolicy, now: Duration) -> bool {
    if window
      .last
      .is_some_and(|last| now.saturating_sub(last) < Duration::from_millis(policy.flow_interval_ms))
    {
      window.suppressed = window.suppressed.saturating_add(1);
      return false;
    }
    window.last = Some(now);
    window.reported = std::mem::take(&mut window.suppressed);
    true
  }

  fn admit_overflow(&mut self, policy: &LogPolicy, now: Duration) -> bool {
    // The empty key cannot be produced by length-prefixed event identities.
    let window = self.flows.entry(String::new()).or_default();
    Self::admit_window(window, policy, now)
  }

  /// Return an admitted copy with the count omitted since its last flow sample.
  pub fn filter_record(&mut self, event: &Value, policy: &LogPolicy) -> Option<Value> {
    self.filter_record_at(event, policy, self.epoch.elapsed())
  }

  pub fn filter_record_at(
    &mut self,
    event: &Value,
    policy: &LogPolicy,
    now: Duration,
  ) -> Option<Value> {
    if !self.admit_at(event, policy, now) {
      return None;
    }
    let mut record = event.clone();
    if policy.detail == "standard"
      && log_kind(event) == "flow"
      && event["level"]
        .as_str()
        .and_then(level_rank)
        .is_some_and(|level| level < 3)
    {
      let exact = self.flows.get(&Self::key(event));
      let window = exact.or_else(|| self.flows.get(""))?;
      if window.reported > 0 || exact.is_none() {
        if !record["fields"].is_object() {
          record["fields"] = json!({});
        }
        if window.reported > 0 {
          record["fields"]["flow_suppressed"] = json!(window.reported);
        }
        if exact.is_none() {
          record["fields"]["flow_overflow"] = json!(true);
        }
      }
    }
    Some(record)
  }
}

#[derive(Clone, Copy, Debug)]
pub struct WriteConfig {
  pub max_bytes: u64,
  pub backups: u8,
}
impl Default for WriteConfig {
  fn default() -> Self {
    Self {
      max_bytes: 8_388_608,
      backups: 5,
    }
  }
}
impl WriteConfig {
  fn validate(self) -> io::Result<()> {
    if !(1..=1_073_741_824).contains(&self.max_bytes) || self.backups > 16 {
      Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        "invalid log rotation bounds",
      ))
    } else {
      Ok(())
    }
  }
}

struct FileLock(File);
impl Drop for FileLock {
  fn drop(&mut self) {
    use std::os::fd::AsRawFd;
    unsafe { libc::flock(self.0.as_raw_fd(), libc::LOCK_UN) };
  }
}
fn open_private(path: &Path) -> io::Result<File> {
  let file = OpenOptions::new()
    .create(true)
    .append(true)
    .mode(0o600)
    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
    .open(path)?;
  let metadata = file.metadata()?;
  if !metadata.is_file() || metadata.nlink() != 1 || metadata.uid() != unsafe { libc::geteuid() } {
    return Err(io::Error::new(
      io::ErrorKind::InvalidInput,
      "log destination must be regular",
    ));
  }
  file.set_permissions(fs::Permissions::from_mode(0o600))?;
  Ok(file)
}
fn reject_symlink_ancestors(path: &Path) -> io::Result<()> {
  let mut current = std::path::PathBuf::new();
  for component in path.components() {
    current.push(component.as_os_str());
    match fs::symlink_metadata(&current) {
      Ok(metadata) if metadata.file_type().is_symlink() => {
        return Err(io::Error::new(
          io::ErrorKind::InvalidInput,
          "log path cannot contain symlinks",
        ));
      }
      Ok(_) => {}
      Err(error) if error.kind() == io::ErrorKind::NotFound => {}
      Err(error) => return Err(error),
    }
  }
  Ok(())
}
fn parent(path: &Path) -> io::Result<&Path> {
  if !path.is_absolute()
    || path
      .components()
      .any(|p| matches!(p, std::path::Component::ParentDir))
  {
    return Err(io::Error::new(
      io::ErrorKind::InvalidInput,
      "log path must be absolute and contained",
    ));
  }
  let directory = path
    .parent()
    .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "log parent missing"))?;
  reject_symlink_ancestors(directory)?;
  use std::os::unix::fs::DirBuilderExt;
  fs::DirBuilder::new()
    .recursive(true)
    .mode(0o700)
    .create(directory)?;
  reject_symlink_ancestors(directory)?;
  let metadata = fs::symlink_metadata(directory)?;
  if !metadata.is_dir()
    || metadata.uid() != unsafe { libc::geteuid() }
    || metadata.permissions().mode() & 0o777 != 0o700
  {
    return Err(io::Error::new(
      io::ErrorKind::PermissionDenied,
      "log directory must be privately owned with mode 0700",
    ));
  }
  Ok(directory)
}

fn locked_append(path: &Path, line: &[u8], config: WriteConfig) -> io::Result<()> {
  let file = open_private(path)?;
  if file.metadata()?.len().saturating_add(line.len() as u64) > config.max_bytes {
    drop(file);
    if config.backups == 0 {
      let file = OpenOptions::new()
        .write(true)
        .truncate(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)?;
      drop(file);
    } else {
      for index in (1..=config.backups).rev() {
        let target = path.with_file_name(format!(
          "{}.{}",
          path.file_name().unwrap().to_string_lossy(),
          index
        ));
        let source = if index == 1 {
          path.to_path_buf()
        } else {
          path.with_file_name(format!(
            "{}.{}",
            path.file_name().unwrap().to_string_lossy(),
            index - 1
          ))
        };
        match fs::symlink_metadata(&source) {
          Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {
            fs::rename(source, target)?
          }
          Ok(_) => {
            return Err(io::Error::new(
              io::ErrorKind::InvalidInput,
              "unsafe rotated log",
            ));
          }
          Err(e) if e.kind() == io::ErrorKind::NotFound => {}
          Err(e) => return Err(e),
        }
      }
    }
  } else {
    drop(file);
  }
  open_private(path)?.write_all(line)
}

/// Append exact bytes under an interprocess lock. The caller owns event
/// validation; size, rotation and file containment remain enforced here.
pub fn append_bytes(path: &Path, line: &[u8], config: WriteConfig) -> io::Result<()> {
  config.validate()?;
  if path
    .file_name()
    .and_then(|name| name.to_str())
    .is_none_or(|name| name.is_empty())
    || fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir())
  {
    return Err(io::Error::new(
      io::ErrorKind::InvalidInput,
      "log destination must name a UTF-8 regular file",
    ));
  }
  if line.len() > MAX_RECORD_BYTES {
    return Err(io::Error::new(
      io::ErrorKind::InvalidInput,
      "log record exceeds 64 KiB",
    ));
  }
  with_log_lock(path, || locked_append(path, line, config))
}

/// Run log maintenance under the same interprocess lock as a producer append.
pub fn with_log_lock<T>(path: &Path, operation: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
  use std::os::fd::AsRawFd;
  parent(path)?;
  let lock = open_private(&path.with_extension(format!(
    "{}.lock",
    path.extension().unwrap_or_default().to_string_lossy()
  )))?;
  let deadline = std::time::Instant::now() + std::time::Duration::from_millis(100);
  loop {
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
      break;
    }
    let error = io::Error::last_os_error();
    if !matches!(
      error.kind(),
      io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
    ) {
      return Err(error);
    }
    if std::time::Instant::now() >= deadline {
      return Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "log writer lock timed out",
      ));
    }
    std::thread::sleep(std::time::Duration::from_millis(1));
  }
  let _lock = FileLock(lock);
  operation()
}

/// Append a normalized record using explicit severity, detail and sampling.
/// File/rotation policy is validated even when the record is filtered out.
pub fn append_record(
  directory: &Path,
  stem: &str,
  event: &Value,
  config: WriteConfig,
  policy: &LogPolicy,
) -> io::Result<()> {
  if stem.is_empty()
    || stem.len() > 64
    || !stem
      .bytes()
      .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
  {
    return Err(io::Error::new(
      io::ErrorKind::InvalidInput,
      "invalid log stem",
    ));
  }
  config.validate()?;
  policy
    .validate()
    .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
  validate_event(event).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
  let path = directory.join(format!("{stem}.jsonl"));
  parent(&path)?;
  static FILTERS: OnceLock<Mutex<BTreeMap<PathBuf, RecordFilter>>> = OnceLock::new();
  let selected = {
    let mut filters = FILTERS
      .get_or_init(Mutex::default)
      .lock()
      .map_err(|_| io::Error::other("log filter lock poisoned"))?;
    // A process normally owns only a handful of sinks. Excess sinks share one
    // filter without retaining unbounded paths or silently disabling sampling.
    let key = if filters.contains_key(&path) || filters.len() < 63 {
      path.clone()
    } else {
      PathBuf::new()
    };
    filters.entry(key).or_default().filter_record(event, policy)
  };
  let Some(record) = selected else {
    return Ok(());
  };
  let mut line = serde_json::to_vec(&record)?;
  line.push(b'\n');
  append_bytes(&path, &line, config)?;
  if should_write_readable(&record, policy) {
    append_bytes(
      &directory.join(format!("{stem}.log")),
      render_readable(&record)
        .map_err(io::Error::other)?
        .as_bytes(),
      config,
    )?;
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn rejects_deep_admitted_records_without_recursing() {
    let mut nested = json!(0);
    for _ in 0..65 {
      nested = json!([nested]);
    }
    let record = json!({"timestamp":"2026-11-27T00:00:00.000Z","level":"info","source":"test","event_code":"test","message":"test","fields":{"nested":nested}});
    assert!(render_readable(&record).is_err());
  }

  #[test]
  fn secrets_payloads_and_unicode_are_bounded_before_rendering() {
    let event=normalize_event(&json!({"timestamp":"2026-11-27T00:00:00.000Z","level":"WARNING","source":"test","event_code":"test","message":"password=hidden https://private.test/path café\nnext","fields":{"api_key":"hidden","image":"raw","nested":{"token":"hidden"}}})).unwrap();
    let text = serde_json::to_string(&event).unwrap();
    assert!(!text.contains("hidden"));
    assert!(!text.contains("private.test"));
    assert!(text.contains("<excluded>"));
    assert!(render_readable(&event)
      .unwrap()
      .starts_with("test@IsOS-aether-v0.2.2[WARN]"));
    assert_eq!(sanitize_text("ééé", 3), "é");
  }
  #[test]
  fn rejects_nonobjects_and_invalid_destinations() {
    assert!(normalize_event(&json!([])).is_err());
    assert!(append_record(
      Path::new("relative"),
      "test",
      &json!({}),
      WriteConfig::default(),
      &LogPolicy::default()
    )
    .is_err());
  }
  #[test]
  fn renders_canonical_records_without_line_or_terminal_injection() {
    let event = json!({"timestamp":"2026-11-27T00:00:00Z","level":"info","source":"test","event_code":"diagnostic_message","message":"line\nsecond\u{1b}[31m","fields":{"unsafe\nkey":"value\nforged"}});
    let rendered = render_readable(&event).unwrap();
    assert_eq!(rendered.lines().count(), 1);
    assert!(!rendered.contains("[diagnostic_message]"));
    assert!(rendered.contains("line\\nsecond\\u001b[31m"));
    assert!(!rendered.contains('\u{1b}'));
    assert_eq!(
      sanitize_text("你好 token=private Authorization:Bearer other", 100),
      "你好 token=<redacted> Authorization:<redacted>"
    );
  }

  #[test]
  fn canonical_rendering_rejects_missing_event_identity() {
    let record =
      json!({"timestamp":"2026-11-27T00:00:00Z","level":"info","source":"test","message":"ready"});
    assert!(render_readable(&record).unwrap_err().contains("event_code"));
    assert!(normalize_event(&record).unwrap_err().contains("event_code"));
  }

  #[test]
  fn exact_writer_rotates_and_filters_debug_unless_explicitly_enabled() {
    let temp = tempfile::tempdir().unwrap();
    fs::set_permissions(temp.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let path = temp.path().join("events.jsonl");
    let config = WriteConfig {
      max_bytes: 12,
      backups: 2,
    };
    append_bytes(&path, b"first\n", config).unwrap();
    append_bytes(&path, b"second\n", config).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"second\n");
    assert_eq!(
      fs::read(temp.path().join("events.jsonl.1")).unwrap(),
      b"first\n"
    );
    assert_eq!(
      fs::metadata(&path).unwrap().permissions().mode() & 0o777,
      0o600
    );
    let record = json!({"timestamp":"2026-11-27T00:00:00Z","level":"debug","source":"test","event_code":"trace","message":"debug","fields":{"payload_sequence":7,"token_count":3}});
    append_record(
      temp.path(),
      "debug",
      &record,
      WriteConfig::default(),
      &LogPolicy::default(),
    )
    .unwrap();
    assert!(!temp.path().join("debug.log").exists());
    assert!(!temp.path().join("debug.jsonl").exists());
    let policy = LogPolicy {
      level: "debug".into(),
      ..LogPolicy::default()
    };
    append_record(
      temp.path(),
      "debug",
      &record,
      WriteConfig::default(),
      &policy,
    )
    .unwrap();
    let written: Value =
      serde_json::from_slice(&fs::read(temp.path().join("debug.jsonl")).unwrap()).unwrap();
    assert_eq!(written, record);
    assert!(fs::read_to_string(temp.path().join("debug.log"))
      .unwrap()
      .contains("[DEBUG]"));
  }

  fn policy_event(level: &str, kind: &str) -> Value {
    json!({"timestamp":"2026-11-29T00:00:00.000Z","level":level,"source":"eos.runtime@aether-v0.2.2","event_code":"sample_status","message":"Stream status","node_path":"/nodes/camera","run_id":"run_a","fields":{"log_kind":kind,"sequence":17}})
  }

  #[test]
  fn readable_header_is_compact_and_details_remain_structured() {
    let event = policy_event("info", "status");
    assert_eq!(
      render_readable(&event).unwrap(),
      "eos.runtime@IsOS-aether-v0.2.2[INFO][2026-11-29T00:00:00.000Z]: [/nodes/camera] Stream status\n"
    );
    assert_eq!(event["source"], "eos.runtime@aether-v0.2.2");
    assert!(!render_readable(&event).unwrap().contains("sequence="));
    assert!(!render_readable(&event).unwrap().contains("run_id="));
    assert!(!render_readable(&event).unwrap().contains('\u{1b}'));
  }

  #[test]
  fn terminal_colors_only_the_severity_token() {
    for (level, color) in [
      ("error", "31"),
      ("warn", "33"),
      ("info", "32"),
      ("debug", "34"),
    ] {
      let plain = render_readable(&policy_event(level, "status")).unwrap();
      let colored = color_readable(&plain, level);
      assert!(colored.contains(&format!(
        "\x1b[{color}m[{}]\x1b[0m",
        level.to_ascii_uppercase()
      )));
      assert!(colored.starts_with("eos.runtime@IsOS-aether-v0.2.2"));
      assert!(colored.ends_with(": [/nodes/camera] Stream status\n"));
    }
  }

  #[test]
  fn detail_severity_and_readable_classification_are_independent() {
    let mut filter = RecordFilter::default();
    let minimal = LogPolicy {
      detail: "minimal".into(),
      ..LogPolicy::default()
    };
    let standard = LogPolicy::default();
    let verbose = LogPolicy {
      detail: "verbose".into(),
      ..LogPolicy::default()
    };
    for kind in ["flow", "detail"] {
      let event = policy_event("info", kind);
      assert!(!filter.admit(&event, &minimal));
      assert!(filter.admit(&event, &verbose));
      assert!(!should_write_readable(&event, &verbose));
    }
    assert!(!filter.admit(&policy_event("info", "detail"), &standard));
    assert!(filter.admit(&policy_event("info", "status"), &minimal));
    assert!(!filter.admit(&policy_event("debug", "status"), &verbose));
    let debug = LogPolicy {
      level: "debug".into(),
      ..verbose
    };
    assert!(filter.admit(&policy_event("debug", "status"), &debug));
    assert!(should_write_readable(
      &policy_event("debug", "status"),
      &debug
    ));
    for level in ["warn", "error"] {
      let event = policy_event(level, "flow");
      assert!(filter.admit(&event, &minimal));
      assert!(!should_write_readable(&event, &minimal));
    }
    let errors = LogPolicy {
      level: "error".into(),
      ..standard
    };
    assert!(!filter.admit(&policy_event("warn", "status"), &errors));
  }

  #[test]
  fn flow_sampling_uses_monotonic_windows_and_reports_omitted_records() {
    let mut filter = RecordFilter::default();
    let policy = LogPolicy::default();
    let event = policy_event("info", "flow");
    assert!(filter
      .filter_record_at(&event, &policy, Duration::ZERO)
      .is_some());
    for time in 1..1000 {
      assert!(filter
        .filter_record_at(&event, &policy, Duration::from_millis(time))
        .is_none());
    }
    let next = filter
      .filter_record_at(&event, &policy, Duration::from_secs(1))
      .unwrap();
    assert_eq!(next["fields"]["flow_suppressed"], 999);
    assert_eq!(next["fields"]["sequence"], 17);
    assert_eq!(next["timestamp"], event["timestamp"]);
    assert!(filter.admit_at(
      &policy_event("warn", "flow"),
      &policy,
      Duration::from_secs(1)
    ));
    assert!(!filter.admit_at(&event, &policy, Duration::from_millis(500)));
    let next = filter
      .filter_record_at(&event, &policy, Duration::from_secs(2))
      .unwrap();
    assert_eq!(next["fields"]["flow_suppressed"], 1);
    let mut different_run = event.clone();
    different_run["run_id"] = json!("run_b");
    assert!(filter.admit_at(&different_run, &policy, Duration::from_secs(2)));
    let mut stream = event.clone();
    stream["fields"]["stream_id"] = json!("camera-depth");
    assert!(filter.admit_at(&stream, &policy, Duration::from_secs(2)));
    stream["fields"]["stream_id"] = json!("camera-rgb");
    assert!(filter.admit_at(&stream, &policy, Duration::from_secs(2)));
  }

  #[test]
  fn high_cardinality_flow_sampling_state_is_bounded_without_rate_bypass() {
    let mut filter = RecordFilter::default();
    let policy = LogPolicy::default();
    let mut accepted = 0;
    for number in 0..1000 {
      let mut event = policy_event("info", "flow");
      event["node_path"] = json!(format!("/nodes/camera-{number}"));
      accepted += usize::from(filter.admit_at(&event, &policy, Duration::ZERO));
    }
    assert_eq!(filter.flows.len(), MAX_FLOW_KEYS);
    assert_eq!(accepted, MAX_FLOW_KEYS);
    let event = policy_event("info", "flow");
    let overflow = filter
      .filter_record_at(&event, &policy, Duration::from_secs(1))
      .unwrap();
    assert_eq!(overflow["fields"]["flow_overflow"], true);
    assert_eq!(overflow["fields"]["flow_suppressed"], 744);
  }

  #[test]
  fn flow_and_detail_stay_out_of_readable_files_and_invalid_policy_rejects() {
    let temp = tempfile::tempdir().unwrap();
    fs::set_permissions(temp.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let policy = LogPolicy {
      detail: "verbose".into(),
      ..LogPolicy::default()
    };
    append_record(
      temp.path(),
      "flow",
      &policy_event("info", "flow"),
      WriteConfig::default(),
      &policy,
    )
    .unwrap();
    assert!(temp.path().join("flow.jsonl").exists());
    assert!(!temp.path().join("flow.log").exists());
    append_record(
      temp.path(),
      "flow",
      &policy_event("warn", "flow"),
      WriteConfig::default(),
      &policy,
    )
    .unwrap();
    assert!(!temp.path().join("flow.log").exists());
    append_record(
      temp.path(),
      "flow",
      &policy_event("warn", "status"),
      WriteConfig::default(),
      &policy,
    )
    .unwrap();
    assert!(temp.path().join("flow.log").exists());
    for policy in [
      LogPolicy {
        level: "all".into(),
        ..LogPolicy::default()
      },
      LogPolicy {
        detail: "all".into(),
        ..LogPolicy::default()
      },
      LogPolicy {
        flow_interval_ms: 99,
        ..LogPolicy::default()
      },
      LogPolicy {
        flow_interval_ms: 60_001,
        ..LogPolicy::default()
      },
    ] {
      assert!(policy.validate().is_err());
      assert!(append_record(
        temp.path(),
        "invalid",
        &policy_event("info", "status"),
        WriteConfig::default(),
        &policy
      )
      .is_err());
    }
    assert!(serde_json::from_value::<LogPolicy>(json!({"typo":true})).is_err());
  }

  #[test]
  fn writer_rejects_symlinks_hardlinks_and_fifo_without_blocking() {
    let temp = tempfile::tempdir().unwrap();
    fs::set_permissions(temp.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let outside = temp.path().join("outside");
    fs::create_dir(&outside).unwrap();
    let link = temp.path().join("link");
    std::os::unix::fs::symlink(&outside, &link).unwrap();
    assert!(append_bytes(&link.join("nested/file"), b"line\n", WriteConfig::default()).is_err());
    assert!(!outside.join("nested").exists());
    let original = temp.path().join("original");
    fs::write(&original, b"untouched").unwrap();
    let hard = temp.path().join("hard");
    fs::hard_link(&original, &hard).unwrap();
    assert!(append_bytes(&hard, b"new", WriteConfig::default()).is_err());
    assert_eq!(fs::read(&original).unwrap(), b"untouched");
    let fifo = temp.path().join("fifo");
    let name = std::ffi::CString::new(fifo.as_os_str().as_encoded_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
    assert!(append_bytes(&fifo, b"line", WriteConfig::default()).is_err());
  }

  #[test]
  fn log_lock_has_a_total_deadline() {
    use std::os::fd::AsRawFd;
    let temp = tempfile::tempdir().unwrap();
    fs::set_permissions(temp.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let lock = open_private(&temp.path().join("events.jsonl.lock")).unwrap();
    assert_eq!(unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) }, 0);
    let started = std::time::Instant::now();
    let error = append_bytes(
      &temp.path().join("events.jsonl"),
      b"line\n",
      WriteConfig::default(),
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    assert!(started.elapsed() < std::time::Duration::from_secs(1));
    drop(lock);
  }
  #[test]
  fn existing_shared_directory_permissions_are_not_changed() {
    let temp = tempfile::tempdir().unwrap();
    fs::set_permissions(temp.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let directory = temp.path().join("shared");
    fs::create_dir(&directory).unwrap();
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
      append_bytes(&directory.join("file"), b"line\n", WriteConfig::default())
        .unwrap_err()
        .kind(),
      io::ErrorKind::PermissionDenied
    );
    assert_eq!(
      fs::metadata(&directory).unwrap().permissions().mode() & 0o777,
      0o755
    );
  }
  #[test]
  fn root_and_directory_destinations_are_invalid_without_panicking() {
    for path in [Path::new("/"), Path::new("/tmp/."), Path::new("/tmp")] {
      assert_eq!(
        append_bytes(path, b"line\n", WriteConfig::default())
          .unwrap_err()
          .kind(),
        io::ErrorKind::InvalidInput
      );
    }
  }
  #[test]
  fn spaced_authorization_and_nested_inline_credentials_are_redacted() {
    for text in [
      "Authorization = Bearer MYTOKEN",
      "Authorization : Basic MYTOKEN",
      "api-key = MYTOKEN",
    ] {
      assert!(!sanitize_text(text, 1024).contains("MYTOKEN"));
    }
    let value = sanitize_value(
      &json!({"detail":"token=MYTOKEN", "nested":["prefix password = MYTOKEN suffix"]}),
      "",
      0,
    );
    assert!(!value.to_string().contains("MYTOKEN"));
  }

  #[test]
  fn quoted_credential_values_are_redacted_through_their_closing_quote() {
    for input in [
      r#"password = "FIRST MIDDLE LAST" status=ready"#,
      "password: 'FIRST MIDDLE LAST' status=ready",
      r#"{"password": "FIRST MIDDLE LAST", "status": "ready"}"#,
      r#"{"api-key": "FIRST \"MIDDLE\" LAST", "status": "ready"}"#,
      r#"Authorization: Bearer "FIRST MIDDLE LAST" status=ready"#,
      "Authorization = Basic 'FIRST MIDDLE LAST' status=ready",
      r#"session_token="FIRST MIDDLE LAST" status=ready"#,
      r#"password="""FIRST "MIDDLE" LAST""" status=ready"#,
      "password='''FIRST 'MIDDLE' LAST''' status=ready",
    ] {
      let rendered = sanitize_text(input, 4096);
      for secret in ["FIRST", "MIDDLE", "LAST"] {
        assert!(!rendered.contains(secret), "{input}: {rendered}");
      }
      assert!(rendered.contains("ready"), "{input}: {rendered}");
    }
  }

  #[test]
  fn unterminated_quoted_credentials_drop_the_remaining_value_conservatively() {
    for input in [
      r#"password = "FIRST MIDDLE LAST"#,
      "{\"token\": 'FIRST MIDDLE LAST",
      r#"Authorization: "Bearer FIRST MIDDLE LAST"#,
    ] {
      let rendered = sanitize_text(input, 4096);
      assert!(rendered.contains("<redacted>"));
      assert!(!rendered.contains("FIRST"));
      assert!(!rendered.contains("MIDDLE"));
      assert!(!rendered.contains("LAST"));
    }
    assert_eq!(
      sanitize_text("user='public name' status=ready", 4096),
      "user='public name' status=ready"
    );
    let rendered = sanitize_text("é password = \"秘密 空白\" status=ready", 3);
    assert!(rendered.is_char_boundary(rendered.len()));
    assert!(rendered.len() <= 3);
  }

  #[test]
  fn normalization_does_not_fabricate_missing_utc() {
    let event = json!({"level":"info","source":"test","event_code":"test","message":"ready"});
    assert!(normalize_event_with_clock(&event, &crate::time::ManualClock::new(0, None)).is_err());
    let normalized =
      normalize_event_with_clock(&event, &crate::time::ManualClock::new(0, Some(0))).unwrap();
    assert_eq!(normalized["timestamp"], "1970-01-01T00:00:00.000Z");
  }
}
