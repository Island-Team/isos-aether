//! Coordinate the authenticated loopback Catalog and record each exact attempt.

use serde_json::{Value, json};
use std::{
  env, fs,
  io::{self, Write},
  os::unix::fs::OpenOptionsExt,
  path::{Path, PathBuf},
  process::Command,
};

const PREFLIGHT: &str = "POST /api/packages/v2/submissions/preflight";
const SUBMISSION: &str = "POST /api/packages/v2/submissions";

pub(super) struct Catalog {
  proxy: reqwest::Url,
  ca: PathBuf,
  manifest: PathBuf,
  attempt: PathBuf,
  events: PathBuf,
}

impl Catalog {
  pub(super) fn from_env() -> Self {
    let proxy = reqwest::Url::parse(
      &env::var("ISOS_TEST_CHECKED_CATALOG_PROXY")
        .expect("set ISOS_TEST_CHECKED_CATALOG_PROXY to the loopback HTTPS CONNECT proxy URL"),
    )
    .unwrap();
    assert_eq!(proxy.scheme(), "http");
    assert_eq!(proxy.host_str(), Some("127.0.0.1"));
    assert!(proxy.port().is_some());
    let ca = fixture_path("ISOS_TEST_CHECKED_CATALOG_CA");
    let manifest = fixture_path("ISOS_TEST_CHECKED_CATALOG_MANIFEST");
    assert!(ca.is_file());
    assert!(!manifest.exists());
    Self {
      proxy,
      ca,
      manifest,
      attempt: fixture_path("ISOS_TEST_CHECKED_CATALOG_ATTEMPT"),
      events: fixture_path("ISOS_TEST_CHECKED_CATALOG_EVENTS"),
    }
  }

  pub(super) fn stage_manifest(&self, bytes: &[u8]) {
    fs::OpenOptions::new()
      .write(true)
      .create_new(true)
      .mode(0o600)
      .open(&self.manifest)
      .unwrap()
      .write_all(bytes)
      .unwrap();
  }

  pub(super) fn configure(&self, command: &mut Command, outcome: &str, refresh: bool) -> usize {
    fs::write(
      &self.attempt,
      serde_json::to_vec(&json!({"outcome":outcome,"refresh":refresh})).unwrap(),
    )
    .unwrap();
    let offset = match fs::metadata(&self.events) {
      Ok(metadata) => usize::try_from(metadata.len()).unwrap(),
      Err(error) if error.kind() == io::ErrorKind::NotFound => 0,
      Err(error) => panic!("cannot read Catalog evidence: {error}"),
    };
    for variable in [
      "https_proxy",
      "http_proxy",
      "HTTP_PROXY",
      "all_proxy",
      "ALL_PROXY",
      "no_proxy",
      "NO_PROXY",
      "SSL_CERT_DIR",
    ] {
      command.env_remove(variable);
    }
    command
      .env("HTTPS_PROXY", self.proxy.as_str())
      .env("SSL_CERT_FILE", &self.ca)
      .env("TEST_RELEASE_CATALOG_EVENTS", &self.events)
      .env("TEST_RELEASE_CATALOG_OFFSET", offset.to_string());
    offset
  }

  pub(super) fn assert_events(&self, offset: usize, outcome: &str, refresh: bool, submitted: bool) {
    let manifest: Value = serde_json::from_slice(&fs::read(&self.manifest).unwrap()).unwrap();
    let id = manifest["id"].as_str().unwrap();
    let version = manifest["version"].as_str().unwrap();
    let transcript = fs::read_to_string(&self.events).unwrap();
    let transcript = &transcript[offset..];
    let mut fingerprints = Vec::new();
    let events: Vec<_> = transcript
      .lines()
      .filter(|line| *line != "CONNECT www.os-island.com:443")
      .map(|line| {
        if line.starts_with(SUBMISSION) {
          let (event, digest) = line.rsplit_once(' ').unwrap();
          assert_eq!(digest.len(), 64, "{line}");
          assert!(
            digest
              .bytes()
              .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)),
            "{line}"
          );
          fingerprints.push(digest);
          return event;
        }
        line
      })
      .collect();
    let mut expected = vec![format!(
      "GET /api/packages/v2/packages/{id}/releases/{version}"
    )];
    if refresh {
      expected.extend([
        format!("{PREFLIGHT} expired"),
        "POST /api/auth/refresh".into(),
      ]);
    }
    expected.push(format!("{PREFLIGHT} {outcome}"));
    if submitted {
      expected.push(format!("{SUBMISSION} approved"));
    }
    assert_eq!(events, expected, "{transcript}");
    assert!(
      fingerprints.iter().all(|value| *value == fingerprints[0]),
      "{transcript}"
    );
  }
}

fn fixture_path(name: &str) -> PathBuf {
  let path = PathBuf::from(env::var_os(name).unwrap_or_else(|| panic!("set {name}")));
  assert!(path.is_absolute(), "{name} must be absolute");
  path
}

pub(super) fn auth(expired: bool) -> Value {
  let (access, refresh) = if expired {
    ("offline-fixture-expired", "offline-fixture-refresh")
  } else {
    ("offline-fixture-renewed", "offline-fixture-rotated")
  };
  json!({
    "access_token":access,"refresh_token":refresh,
    "user":{"id":"offline-fixture","role":"developer"}
  })
}

pub(super) fn write_auth(path: &Path, value: &Value) {
  let file = fs::OpenOptions::new()
    .write(true)
    .create(true)
    .truncate(true)
    .mode(0o600)
    .open(path)
    .unwrap();
  serde_json::to_writer(file, value).unwrap();
}
