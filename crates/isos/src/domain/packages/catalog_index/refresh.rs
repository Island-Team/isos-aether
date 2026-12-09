//! Local refresh admission and conditional fetching shared by CLI and server.

use super::*;
use reqwest::{StatusCode, Url, blocking::Client, header::IF_NONE_MATCH, redirect::Policy};
use std::{
  fs::TryLockError,
  sync::atomic::{AtomicUsize, Ordering},
  thread,
  time::Duration,
};

const FAILURE_COOLDOWN_SECONDS: i64 = 5 * 60;
const MAX_ATTEMPT_BYTES: u64 = 4096;
const MAX_BATCH_WORKERS: usize = 4;

#[derive(Clone, Deserialize, Serialize)]
struct Attempt {
  configuration: String,
  sequence: u64,
  attempted_at: i64,
  successful: bool,
  #[serde(default)]
  successful_at: Option<i64>,
}

impl Attempt {
  fn read(path: &Path, fingerprint: &str) -> Result<Option<Self>> {
    let file = match fs::File::open(path) {
      Ok(file) => file,
      Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
      Err(error) => return Err(error.into()),
    };
    let attempt: Self = serde_json::from_slice(&bounded(file, MAX_ATTEMPT_BYTES)?)?;
    Ok((attempt.configuration == fingerprint).then_some(attempt))
  }

  fn sequence(value: Option<&Self>) -> u64 {
    value.map_or(0, |attempt| attempt.sequence)
  }

  fn last_success_at(&self) -> Option<i64> {
    self
      .successful_at
      .or_else(|| self.successful.then_some(self.attempted_at))
  }
}

#[derive(Clone, Copy)]
enum Mode {
  Explicit,
  Missing,
  Background,
}

fn last_success(snapshot: &Snapshot, attempt: Option<&Attempt>) -> i64 {
  attempt
    .and_then(Attempt::last_success_at)
    .unwrap_or(snapshot.generated_at)
}

fn stale(source: &Source, snapshot: &Snapshot, attempt: Option<&Attempt>, now: i64) -> bool {
  snapshot.expires_at <= now
    || (source.refresh_interval_seconds > 0
      && now.saturating_sub(last_success(snapshot, attempt)).max(0) as u64
        >= source.refresh_interval_seconds)
}

pub(super) fn metadata(paths: &Paths, source: &Source, snapshot: &Snapshot, now: i64) -> Value {
  let path = cache(paths, source).with_extension("attempt");
  let attempt = configuration_digest(source)
    .and_then(|fingerprint| Attempt::read(&path, &fingerprint))
    .ok()
    .flatten();
  let mut metadata = snapshot.metadata(now);
  metadata["stale"] = json!(stale(source, snapshot, attempt.as_ref(), now));
  metadata["last_attempt_at"] = json!(attempt.as_ref().map(|entry| entry.attempted_at));
  metadata["last_attempt_succeeded"] = json!(attempt.as_ref().map(|entry| entry.successful));
  metadata["last_success_at"] = json!(attempt.as_ref().and_then(Attempt::last_success_at));
  metadata["age_seconds"] = json!(
    now
      .saturating_sub(last_success(snapshot, attempt.as_ref()))
      .max(0)
  );
  metadata
}

fn should_fetch(
  mode: Mode,
  source: &Source,
  cache: Option<&Snapshot>,
  attempt: Option<&Attempt>,
  now: i64,
) -> bool {
  if matches!(mode, Mode::Explicit) {
    return true;
  }
  if source.refresh_interval_seconds == 0
    || attempt.is_some_and(|entry| {
      !entry.successful && now.saturating_sub(entry.attempted_at) < FAILURE_COOLDOWN_SECONDS
    })
  {
    return false;
  }
  cache.is_none_or(|snapshot| stale(source, snapshot, attempt, now))
}

pub(super) fn https_client(source: &Source) -> Result<(Client, Url)> {
  let base = sources::https_base(&source.url)?;
  let client = Client::builder()
    .https_only(true)
    .redirect(Policy::none())
    .timeout(Duration::from_secs(10))
    .build()?;
  Ok((client, base))
}

fn fetch(source: &Source, etag: Option<&str>) -> Result<Option<Vec<u8>>> {
  fetch_path(
    source,
    &format!("/api/packages/v{}/index", source.index_schema),
    etag,
  )
}

fn mirror_path(origin: &Source) -> Result<String> {
  ensure!(
    origin.index_schema == 2,
    "Package Center mirrors require index_schema = 2 for the origin"
  );
  Ok(format!("/api/packages/v2/mirrors/{}/2", origin.id))
}

fn fetch_path(carrier: &Source, path: &str, etag: Option<&str>) -> Result<Option<Vec<u8>>> {
  let (client, base) = https_client(carrier)?;
  let mut request = client.get(base.join(path)?);
  if let Some(etag) = etag {
    request = request.header(IF_NONE_MATCH, format!("\"{etag}\""));
  }
  let response = request.send()?;
  if response.status() == StatusCode::NOT_MODIFIED {
    return Ok(None);
  }
  ensure!(
    response.status().is_success(),
    "Package Center returned HTTP {}",
    response.status()
  );
  bounded(response, MAX_ENVELOPE).map(Some)
}

fn configuration_digest(source: &Source) -> Result<String> {
  let mut digest = Sha256::new();
  digest.update(serde_json::to_vec(&source.input)?);
  if source.rotation_proof_file.is_some() {
    digest.update(serde_json::to_vec(&source.rotation)?);
  }
  Ok(hex::encode(digest.finalize()))
}

fn lock_cache(source: &Source, path: &Path, background: bool) -> Result<Option<fs::File>> {
  fs::create_dir_all(path.parent().context("index cache parent missing")?)?;
  let lock = fs::OpenOptions::new()
    .read(true)
    .write(true)
    .create(true)
    .truncate(false)
    .open(path.with_file_name(format!("{}.lock", source.id)))?;
  if background {
    match lock.try_lock() {
      Ok(()) => {}
      Err(TryLockError::WouldBlock) => return Ok(None),
      Err(TryLockError::Error(error)) => return Err(error.into()),
    }
  } else {
    lock.lock()?;
  }
  Ok(Some(lock))
}

fn refresh_with(
  paths: &Paths,
  id: &str,
  mode: Mode,
  fetch: impl FnOnce(&Source, Option<&str>) -> Result<Option<Vec<u8>>>,
) -> Result<Option<Value>> {
  let selected = source(paths, id)?;
  if !matches!(mode, Mode::Explicit) && selected.refresh_interval_seconds == 0 {
    return Ok(None);
  }

  let fingerprint = configuration_digest(&selected)?;
  let path = cache(paths, &selected);
  let attempt_path = path.with_extension("attempt");
  let before = Attempt::read(&attempt_path, &fingerprint)?;
  let Some(_lock) = lock_cache(&selected, &path, matches!(mode, Mode::Background))? else {
    return Ok(None);
  };

  ensure!(
    configuration_digest(&source(paths, id)?)? == fingerprint,
    "Package Center configuration changed before refresh"
  );
  let now = chrono::Utc::now().timestamp();
  let previous = Attempt::read(&attempt_path, &fingerprint)?;
  let current = read_cache(&selected, &path, now)?;
  // Keep an older signed snapshot as a revision floor, without serving it or
  // letting a conditional request renew it under the current release policy.
  let current = current.as_ref().filter(|entry| {
    entry.current_key
      && super::require_current_official_releases(&selected, &entry.snapshot).is_ok()
  });
  let snapshot = current.map(|entry| &entry.snapshot);
  let sequence = Attempt::sequence(previous.as_ref());
  if Attempt::sequence(before.as_ref()) != sequence {
    let previous = previous.context("index refresh attempt disappeared")?;
    ensure!(
      previous.successful,
      "concurrent Package Center index refresh failed"
    );
    return Ok(snapshot.map(|snapshot| refresh_result(snapshot, now)));
  }
  if !should_fetch(mode, &selected, snapshot, previous.as_ref(), now) {
    return Ok(None);
  }
  let etag = current
    .filter(|entry| entry.snapshot.expires_at > now)
    .map(|entry| entry.digest.as_str());

  let fetched = fetch(&selected, etag);
  let _config_lock = sources::lock_read(paths)?;
  ensure!(
    configuration_digest(&source(paths, id)?)? == fingerprint,
    "Package Center configuration changed during refresh"
  );
  let result = (|| {
    let now = chrono::Utc::now().timestamp();
    match fetched? {
      Some(bytes) => {
        save(&selected, &path, &bytes, now).map(|snapshot| refresh_result(&snapshot, now))
      }
      None => snapshot
        .filter(|snapshot| snapshot.expires_at > now)
        .map(|snapshot| refresh_result(snapshot, now))
        .context("Package Center returned 304 without an unexpired verified cache"),
    }
  })();
  let attempted_at = chrono::Utc::now().timestamp();
  let attempt = Attempt {
    configuration: fingerprint,
    sequence: sequence
      .checked_add(1)
      .context("package index attempt counter exhausted")?,
    attempted_at,
    successful: result.is_ok(),
    successful_at: if result.is_ok() {
      Some(attempted_at)
    } else {
      previous.as_ref().and_then(Attempt::last_success_at)
    },
  };
  if let Err(error) = atomic_write(&attempt_path, &serde_json::to_vec(&attempt)?) {
    tracing::warn!(%error, source_id = id, "could not record package index refresh status");
  }
  result.map(Some)
}

fn refresh_result(snapshot: &Snapshot, now: i64) -> Value {
  json!({
    "source":snapshot.source_id,"revision":snapshot.revision,"expires_at":snapshot.expires_at,
    "releases":snapshot.releases.len(),"expired":snapshot.expires_at <= now,
  })
}

pub fn refresh(paths: &Paths, id: &str) -> Result<Value> {
  refresh_default(paths, id, Mode::Explicit)?.context("no verified index after refresh")
}

#[derive(Serialize)]
pub struct BatchRefresh {
  sources: Vec<SourceRefresh>,
}

impl BatchRefresh {
  pub fn failed(&self) -> bool {
    self.sources.iter().any(|source| source.error.is_some())
  }
}

#[derive(Serialize)]
struct SourceRefresh {
  source: String,
  status: &'static str,
  index: Option<Value>,
  #[serde(skip_serializing_if = "Option::is_none")]
  error: Option<SourceRefreshError>,
}

#[derive(Serialize)]
struct SourceRefreshError {
  code: &'static str,
  message: &'static str,
}

/// Explicitly refresh each enabled source using its configured transport.
pub fn refresh_all(paths: &Paths) -> Result<BatchRefresh> {
  refresh_all_with(paths, refresh)
}

fn refresh_all_with(
  paths: &Paths,
  update: impl Fn(&Paths, &str) -> Result<Value> + Sync,
) -> Result<BatchRefresh> {
  let ids = enabled_sources(paths)?;
  let next = AtomicUsize::new(0);
  let mut sources = thread::scope(|scope| -> Result<_> {
    let mut workers = Vec::new();
    for _ in 0..ids.len().min(MAX_BATCH_WORKERS) {
      workers.push(thread::Builder::new().spawn_scoped(scope, || {
        let mut outcomes = Vec::new();
        while let Some(id) = ids.get(next.fetch_add(1, Ordering::Relaxed)) {
          outcomes.push(refresh_outcome(paths, id, &update));
        }
        outcomes
      })?);
    }
    let mut outcomes = Vec::with_capacity(ids.len());
    for worker in workers {
      outcomes.extend(
        worker
          .join()
          .map_err(|_| anyhow::anyhow!("Package Center refresh worker failed"))?,
      );
    }
    Ok(outcomes)
  })?;
  sources.sort_unstable_by(|a, b| a.source.cmp(&b.source));
  Ok(BatchRefresh { sources })
}

fn refresh_outcome(
  paths: &Paths,
  id: &str,
  update: &impl Fn(&Paths, &str) -> Result<Value>,
) -> SourceRefresh {
  let (status, error) = match update(paths, id) {
    Ok(_) => ("refreshed", None),
    Err(error) => {
      tracing::warn!(%error, source_id = id, "could not refresh Package Center index");
      (
        "failed",
        Some(SourceRefreshError {
          code: "package_index_refresh_failed",
          message: "Could not refresh the signed Package Center index",
        }),
      )
    }
  };
  let index = load(paths, id)
    .ok()
    .map(|(source, snapshot, _, now)| metadata(paths, &source, &snapshot, now));
  SourceRefresh {
    source: id.to_owned(),
    status,
    index,
    error,
  }
}

fn refresh_default(paths: &Paths, id: &str, mode: Mode) -> Result<Option<Value>> {
  let selected = source(paths, id)?;
  if !matches!(mode, Mode::Explicit) && selected.refresh_interval_seconds == 0 {
    return Ok(None);
  }
  let expected = configuration_digest(&selected)?;
  if let Some(mirror) = selected.mirror.as_deref() {
    return refresh_mirrored(paths, id, mirror, mode, Some(&expected), fetch_path);
  }
  refresh_with(paths, id, mode, |selected, etag| {
    ensure!(
      configuration_digest(selected)? == expected,
      "Package Center configuration changed before selecting the transport"
    );
    fetch(selected, etag)
  })
}

/// Refresh an origin's cache using an explicitly configured carrier.
pub fn refresh_via(paths: &Paths, origin: &str, mirror: &str) -> Result<Value> {
  refresh_mirrored(paths, origin, mirror, Mode::Explicit, None, fetch_path)?
    .context("no verified origin index after mirror refresh")
}

fn refresh_mirrored(
  paths: &Paths,
  origin: &str,
  mirror: &str,
  mode: Mode,
  expected: Option<&str>,
  download: impl FnOnce(&Source, &str, Option<&str>) -> Result<Option<Vec<u8>>>,
) -> Result<Option<Value>> {
  ensure!(
    origin != mirror,
    "a Package Center mirror must be a separate configured source"
  );
  let carrier = source(paths, mirror)?;
  let fingerprint = configuration_digest(&carrier)?;
  let mut result = refresh_with(paths, origin, mode, |selected, etag| {
    if let Some(expected) = expected {
      ensure!(
        configuration_digest(selected)? == expected,
        "Package Center configuration changed before selecting the mirror"
      );
    }
    ensure!(
      configuration_digest(&source(paths, mirror)?)? == fingerprint,
      "Package Center mirror configuration changed before refresh"
    );
    let candidate = download(&carrier, &mirror_path(selected)?, etag)?;
    ensure!(
      configuration_digest(&source(paths, mirror)?)? == fingerprint,
      "Package Center mirror configuration changed during refresh"
    );
    Ok(candidate)
  })?;
  if let Some(result) = &mut result {
    result["via"] = json!(mirror);
  }
  Ok(result)
}

/// Save a portable index envelope under its configured original authority.
pub fn import(paths: &Paths, origin: &str, file: &Path) -> Result<Value> {
  ensure!(
    fs::metadata(file)?.is_file(),
    "signed package index must be a regular file"
  );
  let bytes = bounded(fs::File::open(file)?, MAX_ENVELOPE)?;
  let selected = source(paths, origin)?;
  let path = cache(paths, &selected);
  let _lock = lock_cache(&selected, &path, false)?;
  let _config_lock = sources::lock_read(paths)?;
  ensure!(
    configuration_digest(&source(paths, origin)?)? == configuration_digest(&selected)?,
    "Package Center configuration changed before import"
  );
  let now = chrono::Utc::now().timestamp();
  let snapshot = save(&selected, &path, &bytes, now)?;
  Ok(refresh_result(&snapshot, now))
}

pub fn refresh_if_stale(paths: &Paths, id: &str, background: bool) -> Result<()> {
  let mode = if background {
    Mode::Background
  } else {
    Mode::Missing
  };
  refresh_default(paths, id, mode)?;
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair},
  };

  fn fixture(interval: u64) -> (tempfile::TempDir, Paths, Ed25519KeyPair) {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(temp.path()).unwrap();
    fs::create_dir_all(&paths.config).unwrap();
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    let key = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
    let config = format!(
      "[[sources]]\nid = \"lab\"\nurl = \"https://registry.invalid\"\npublic_key = \"{}\"\nnamespaces = [\"lab\"]\nrefresh_interval_seconds = {interval}\n",
      hex::encode(key.public_key())
    );
    fs::write(paths.config.join("package-centers.toml"), config).unwrap();
    (temp, paths, key)
  }

  fn signed(key: &Ed25519KeyPair, revision: u64) -> Vec<u8> {
    signed_schema(key, revision, 1)
  }

  fn signed_schema(key: &Ed25519KeyPair, revision: u64, schema: u32) -> Vec<u8> {
    let now = chrono::Utc::now().timestamp();
    let mut snapshot = json!({
      "schema_version":schema,"source_id":"lab","revision":revision,
      "generated_at":now,"expires_at":now+172800,"releases":[],
    });
    if schema == 2 {
      snapshot["package_names"] = json!([]);
    }
    sign_snapshot(key, &snapshot)
  }

  fn sign_snapshot(key: &Ed25519KeyPair, snapshot: &Value) -> Vec<u8> {
    let payload = serde_json::to_vec(snapshot).unwrap();
    serde_json::to_vec(&json!({"success":true,"data":{
      "algorithm":"ed25519","key_id":hex::encode(Sha256::digest(key.public_key())),
      "payload":STANDARD.encode(&payload),"signature":STANDARD.encode(key.sign(&payload)),
    }}))
    .unwrap()
  }

  #[test]
  fn batch_refresh_reports_each_enabled_source_and_retains_its_verified_cache() {
    let (_temp, paths, key) = fixture(0);
    let config = paths.config.join("package-centers.toml");
    let original = fs::read_to_string(&config).unwrap();
    let entry = |id| original.replace("id = \"lab\"", &format!("id = \"{id}\""));
    fs::write(
      config,
      format!(
        "{original}{}{}{}enabled = false\n",
        entry("empty"),
        entry("cached"),
        entry("disabled")
      ),
    )
    .unwrap();
    let signed_index = |id: &str, revision| {
      let now = chrono::Utc::now().timestamp();
      sign_snapshot(
        &key,
        &json!({"schema_version":1,"source_id":id,"revision":revision,
        "generated_at":now,"expires_at": now + 60,"releases":[]}),
      )
    };
    let retained = signed_index("cached", 5);
    refresh_with(&paths, "cached", Mode::Explicit, |_, _| {
      Ok(Some(retained.clone()))
    })
    .unwrap();

    let outcome = refresh_all_with(&paths, |paths, id| {
      refresh_with(paths, id, Mode::Explicit, |_, _| match id {
        "cached" => Ok(Some(signed_index(id, 4))),
        "empty" => anyhow::bail!("network error with private details"),
        "lab" => Ok(Some(signed_index(id, 1))),
        other => panic!("unexpected refresh for {other}"),
      })?
      .context("no verified index after refresh")
    })
    .unwrap();
    assert!(outcome.failed());
    let report = serde_json::to_value(outcome).unwrap();
    let rows = report["sources"].as_array().unwrap();
    assert_eq!(
      rows
        .iter()
        .map(|row| row["source"].as_str().unwrap())
        .collect::<Vec<_>>(),
      ["cached", "empty", "lab"]
    );
    assert_eq!(rows[0]["status"], "failed");
    assert_eq!(rows[0]["index"]["revision"], 5);
    assert_eq!(rows[0]["index"]["last_attempt_succeeded"], false);
    assert!(rows[0]["index"]["last_success_at"].is_i64());
    assert!(rows[0]["index"]["age_seconds"].is_u64());
    assert!(rows[1]["index"].is_null());
    assert_eq!(rows[1]["error"]["code"], "package_index_refresh_failed");
    assert!(!report.to_string().contains("private details"));
    assert_eq!(rows[2]["status"], "refreshed");
    assert!(rows[2].get("error").is_none());
    assert_eq!(rows[2]["index"]["revision"], 1);
    assert_eq!(
      fs::read(cache(&paths, &source(&paths, "cached").unwrap())).unwrap(),
      retained
    );
  }

  #[test]
  fn batch_refresh_bounds_workers_and_treats_no_sources_as_success() {
    let (_temp, paths, _) = fixture(0);
    let config = paths.config.join("package-centers.toml");
    let original = fs::read_to_string(&config).unwrap();
    fs::write(&config, "sources = []\n").unwrap();
    let empty = refresh_all_with(&paths, |_, _| panic!("unexpected source")).unwrap();
    assert!(!empty.failed());
    assert!(empty.sources.is_empty());

    let total = MAX_BATCH_WORKERS * 3;
    fs::write(
      &config,
      (0..total)
        .map(|index| original.replace("id = \"lab\"", &format!("id = \"lab-{index}\"")))
        .collect::<String>(),
    )
    .unwrap();
    let active = AtomicUsize::new(0);
    let peak = AtomicUsize::new(0);
    let refreshed = refresh_all_with(&paths, |_, _| {
      let count = active.fetch_add(1, Ordering::SeqCst) + 1;
      peak.fetch_max(count, Ordering::SeqCst);
      thread::sleep(Duration::from_millis(5));
      active.fetch_sub(1, Ordering::SeqCst);
      Ok(json!({}))
    })
    .unwrap();
    assert!(!refreshed.failed());
    assert_eq!(refreshed.sources.len(), total);
    assert!(peak.load(Ordering::SeqCst) <= MAX_BATCH_WORKERS);
  }

  #[test]
  fn index_key_rotation_preserves_revision_and_recovers_from_a_cache_write_failure() {
    let (_temp, paths, old) = fixture(1);
    let next = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
    let newest = Ed25519KeyPair::from_seed_unchecked(&[8; 32]).unwrap();
    let config = paths.config.join("package-centers.toml");
    let proof = paths.config.join("rotation.json");
    let original_config = fs::read_to_string(&config).unwrap();
    let configure = |key: &Ed25519KeyPair, links: &[Value]| {
      fs::write(&proof, serde_json::to_vec(links).unwrap()).unwrap();
      let rotated = original_config.replace(
        &hex::encode(old.public_key()),
        &hex::encode(key.public_key()),
      );
      fs::write(
        &config,
        format!("{rotated}rotation_proof_file = \"rotation.json\"\n"),
      )
      .unwrap();
    };

    let accepted = signed(&old, 2);
    refresh_with(&paths, "lab", Mode::Explicit, |_, _| {
      Ok(Some(accepted.clone()))
    })
    .unwrap();
    let path = cache(&paths, &source(&paths, "lab").unwrap());
    assert!(!path.with_extension("rotation").exists());
    let link = rotation::test_link(&old, &next);
    let mut forged = link.clone();
    forged["previous_signature"] = json!(STANDARD.encode([0; 64]));
    configure(&next, &[forged]);
    assert!(source(&paths, "lab").is_err());
    configure(&next, std::slice::from_ref(&link));
    assert!(load(&paths, "lab").is_err());
    let before = refresh_with(&paths, "lab", Mode::Explicit, |_, etag| {
      assert!(etag.is_none());
      Ok(None)
    });
    assert!(before.unwrap_err().to_string().contains("returned 304"));

    let artifact = paths.config.join("rotated-index.json");
    for (key, revision) in [(&old, 3), (&next, 1), (&next, 2)] {
      fs::write(&artifact, signed(key, revision)).unwrap();
      assert!(import(&paths, "lab", &artifact).is_err());
    }
    assert!(!path.with_extension("rotation").exists());
    assert_eq!(fs::read(&path).unwrap(), accepted);

    let revised = signed(&next, 3);
    let collision = path.with_file_name(format!(".lab.json.{}.tmp", std::process::id()));
    fs::write(&collision, b"block cache write").unwrap();
    fs::write(&artifact, &revised).unwrap();
    assert!(import(&paths, "lab", &artifact).is_err());
    assert!(path.with_extension("rotation").exists());
    assert_eq!(fs::read(&path).unwrap(), accepted);
    fs::write(&config, &original_config).unwrap();
    assert!(load(&paths, "lab").is_err());

    fs::remove_file(&collision).unwrap();
    configure(&next, std::slice::from_ref(&link));
    assert_eq!(import(&paths, "lab", &artifact).unwrap()["revision"], 3);
    assert_eq!(fs::read(&path).unwrap(), revised);

    let later = rotation::test_link(&next, &newest);
    configure(&newest, std::slice::from_ref(&later));
    assert!(source(&paths, "lab").is_err());
    configure(&newest, &[rotation::test_link(&old, &newest)]);
    assert!(source(&paths, "lab").is_err());
    configure(&old, &[link.clone(), rotation::test_link(&next, &old)]);
    assert!(source(&paths, "lab").is_err());

    configure(&newest, &[link, later]);
    let latest = refresh_with(&paths, "lab", Mode::Explicit, |_, etag| {
      assert!(etag.is_none());
      Ok(Some(signed(&newest, 4)))
    })
    .unwrap()
    .unwrap();
    assert_eq!(latest["revision"], 4);
    assert_eq!(load(&paths, "lab").unwrap().1.revision, 4);
  }

  #[test]
  fn index_key_rotation_accepts_a_proof_at_bootstrap_or_the_existing_local_anchor() {
    let (_temp, paths, original) = fixture(1);
    let next = Ed25519KeyPair::from_seed_unchecked(&[17; 32]).unwrap();
    let newest = Ed25519KeyPair::from_seed_unchecked(&[18; 32]).unwrap();
    let config = paths.config.join("package-centers.toml");
    let proof = paths.config.join("rotation.json");
    let original_config = fs::read_to_string(&config).unwrap();
    let configure = |target: &Paths, key: &Ed25519KeyPair, proof_file: bool| {
      let mut options = original_config.replace(
        &hex::encode(original.public_key()),
        &hex::encode(key.public_key()),
      );
      if proof_file {
        options.push_str(&format!("rotation_proof_file = {}\n", json!(proof)));
      }
      fs::write(target.config.join("package-centers.toml"), options).unwrap();
    };
    let (_other_home, existing, _) = fixture(1);
    configure(&existing, &next, false);
    refresh_with(&existing, "lab", Mode::Explicit, |_, _| {
      Ok(Some(signed(&next, 2)))
    })
    .unwrap();

    let first = rotation::test_link(&original, &next);
    fs::write(&proof, serde_json::to_vec(&[&first]).unwrap()).unwrap();
    configure(&paths, &next, true);
    refresh_with(&paths, "lab", Mode::Explicit, |_, _| {
      Ok(Some(signed(&next, 2)))
    })
    .unwrap();
    assert!(
      cache(&paths, &source(&paths, "lab").unwrap())
        .with_extension("rotation")
        .exists()
    );

    let second = rotation::test_link(&next, &newest);
    fs::write(&proof, serde_json::to_vec(&[&first, &second]).unwrap()).unwrap();
    configure(&paths, &newest, true);
    configure(&existing, &newest, true);
    assert!(
      refresh_with(&existing, "lab", Mode::Explicit, |_, _| {
        panic!("the proof must start at the local anchor before the first rotation")
      })
      .is_err()
    );
    refresh_with(&paths, "lab", Mode::Explicit, |_, _| {
      Ok(Some(signed(&newest, 3)))
    })
    .unwrap();

    fs::write(&proof, serde_json::to_vec(&[&second]).unwrap()).unwrap();
    assert!(source(&paths, "lab").is_err());
    refresh_with(&existing, "lab", Mode::Explicit, |_, _| {
      Ok(Some(signed(&newest, 3)))
    })
    .unwrap();
  }

  #[test]
  fn index_key_rotation_anchors_both_schemas_without_mixing_revisions() {
    let (_temp, paths, old) = fixture(1);
    let next = Ed25519KeyPair::from_seed_unchecked(&[21; 32]).unwrap();
    let unrelated = Ed25519KeyPair::from_seed_unchecked(&[22; 32]).unwrap();
    let config = paths.config.join("package-centers.toml");
    let proof = paths.config.join("rotation.json");
    let original_config = fs::read_to_string(&config).unwrap();
    let rotated_config = original_config.replace(
      &hex::encode(old.public_key()),
      &hex::encode(next.public_key()),
    );
    let configure = |schema, proof_file: bool| {
      let mut options = format!("{rotated_config}index_schema = {schema}\n");
      if schema == 2 {
        options = options.replace("namespaces = [\"lab\"]", "namespaces = [\"vendor\"]");
      }
      if proof_file {
        options.push_str("rotation_proof_file = \"rotation.json\"\n");
      }
      fs::write(&config, options).unwrap();
    };
    let now = chrono::Utc::now().timestamp();
    let old_snapshot = sign_snapshot(
      &old,
      &json!({
        "schema_version": 1, "source_id": "lab", "revision": 8,
        "generated_at": now, "expires_at": now + 172800,
        "releases": [{"id": "lab/preserved", "version": "1.0.0"}]
      }),
    );
    refresh_with(&paths, "lab", Mode::Explicit, |_, _| {
      Ok(Some(old_snapshot.clone()))
    })
    .unwrap();
    let v1 = cache(&paths, &source(&paths, "lab").unwrap());
    let v2 = v1.with_file_name("lab.v2.json");
    let rotated_v2 = signed_schema(&next, 1, 2);
    configure(2, false);
    assert!(
      refresh_with(&paths, "lab", Mode::Explicit, |_, _| Ok(Some(
        rotated_v2.clone()
      )))
      .is_err()
    );
    fs::write(
      &proof,
      serde_json::to_vec(&[rotation::test_link(&unrelated, &next)]).unwrap(),
    )
    .unwrap();
    configure(2, true);
    assert!(
      refresh_with(&paths, "lab", Mode::Explicit, |_, _| Ok(Some(
        rotated_v2.clone()
      )))
      .is_err()
    );
    assert!(!v2.exists());
    assert!(!v1.with_extension("rotation").exists());

    fs::write(
      &proof,
      serde_json::to_vec(&[rotation::test_link(&old, &next)]).unwrap(),
    )
    .unwrap();
    refresh_with(&paths, "lab", Mode::Explicit, |_, _| {
      Ok(Some(rotated_v2.clone()))
    })
    .unwrap();
    assert_eq!(fs::read(&v1).unwrap(), old_snapshot);
    assert!(v1.with_extension("rotation").exists());
    fs::write(&config, &original_config).unwrap();
    assert!(load(&paths, "lab").is_err());

    configure(1, true);
    assert!(
      refresh_with(&paths, "lab", Mode::Explicit, |_, _| Ok(Some(signed(
        &next, 8
      ))))
      .is_err()
    );
    refresh_with(&paths, "lab", Mode::Explicit, |_, _| {
      Ok(Some(signed(&next, 9)))
    })
    .unwrap();
    assert_eq!(load(&paths, "lab").unwrap().1.revision, 9);
    assert_eq!(fs::read(v2).unwrap(), rotated_v2);
  }

  #[test]
  fn mirror_refresh_and_offline_import_keep_the_original_trust_and_revision() {
    let (_temp, paths, key) = fixture(1);
    assert!(mirror_path(&source(&paths, "lab").unwrap()).is_err());
    let carrier_key = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
    let config = paths.config.join("package-centers.toml");
    let options = fs::read_to_string(&config).unwrap();
    fs::write(
      config,
      format!(
        "{options}index_schema = 2\nmirror = \"carrier\"\n[[sources]]\nid = \"carrier\"\nurl = \"https://carrier.invalid\"\npublic_key = \"{}\"\nnamespaces = [\"other\"]\n",
        hex::encode(carrier_key.public_key())
      ),
    )
    .unwrap();
    let origin = source(&paths, "lab").unwrap();
    assert_eq!(origin.mirror.as_deref(), Some("carrier"));
    let accepted = signed_schema(&key, 2, 2);
    let result = refresh_mirrored(
      &paths,
      "lab",
      "carrier",
      Mode::Explicit,
      Some(&configuration_digest(&origin).unwrap()),
      |carrier, path, etag| {
        assert_eq!(carrier.id, "carrier");
        assert_eq!(path, "/api/packages/v2/mirrors/lab/2");
        assert!(etag.is_none());
        Ok(Some(accepted.clone()))
      },
    )
    .unwrap()
    .unwrap();
    assert_eq!(result["source"], "lab");
    assert_eq!(result["via"], "carrier");
    assert_eq!(result["revision"], 2);
    let artifact = paths.config.join("carried-index.json");
    fs::write(&artifact, signed_schema(&key, 1, 2)).unwrap();
    assert!(import(&paths, "lab", &artifact).is_err());
    assert!(
      refresh_mirrored(&paths, "lab", "carrier", Mode::Explicit, None, |_, _, _| {
        Ok(Some(signed_schema(&carrier_key, 3, 2)))
      })
      .is_err()
    );
    assert_eq!(fs::read(cache(&paths, &origin)).unwrap(), accepted);
    let newer = signed_schema(&key, 3, 2);
    fs::write(&artifact, &newer).unwrap();
    assert_eq!(import(&paths, "lab", &artifact).unwrap()["revision"], 3);
    assert_eq!(fs::read(cache(&paths, &origin)).unwrap(), newer);
    assert!(!cache(&paths, &source(&paths, "carrier").unwrap()).exists());
  }

  #[test]
  fn retired_official_manifests_remain_a_revision_floor_until_replaced() {
    let (_temp, paths, key) = fixture(1);
    let config = paths.config.join("package-centers.toml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(
      &config,
      text.replace("https://registry.invalid", super::super::super::CATALOG),
    )
    .unwrap();
    let origin = source(&paths, "lab").unwrap();
    assert_eq!(origin.index_schema, 2);
    let path = cache(&paths, &origin);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let now = chrono::Utc::now().timestamp();
    let retired = |revision| {
      sign_snapshot(
        &key,
        &json!({
          "schema_version":2,"source_id":"lab","revision":revision,
          "generated_at":now,"expires_at":now+60,"package_names":[],
          "releases":[{"id":"lab/camera","version":"1.0.0","schema_version":"0.2.3"}],
        }),
      )
    };
    let cached = retired(4);
    fs::write(&path, &cached).unwrap();
    let error = load(&paths, "lab").err().unwrap();
    assert!(format!("{error:#}").contains("0.2.4"));
    for rejected in [retired(5), signed_schema(&key, 3, 2)] {
      assert!(
        refresh_with(&paths, "lab", Mode::Explicit, |_, etag| {
          assert!(etag.is_none());
          Ok(Some(rejected))
        })
        .is_err()
      );
      assert_eq!(fs::read(&path).unwrap(), cached);
    }
    let current = sign_snapshot(
      &key,
      &json!({
        "schema_version":2,"source_id":"lab","revision":5,
        "generated_at":now,"expires_at":now+60,"package_names":[],
        "releases":[{
          "id":"lab/camera","version":"1.0.1",
          "schema_version":crate::domain::registry::release::UUID_DEPENDENCY_SCHEMA
        }],
      }),
    );
    let result = refresh_with(&paths, "lab", Mode::Explicit, |_, etag| {
      assert!(etag.is_none());
      Ok(Some(current.clone()))
    })
    .unwrap()
    .unwrap();
    assert_eq!(result["revision"], 5);
    assert_eq!(load(&paths, "lab").unwrap().1.revision, 5);
    assert_eq!(fs::read(path).unwrap(), current);
  }

  #[test]
  fn package_index_refresh_retains_cache_on_failure_without_automatic_retry() {
    let (_temp, paths, key) = fixture(1);
    let bytes = signed(&key, 3);
    refresh_with(&paths, "lab", Mode::Missing, |_, etag| {
      assert!(etag.is_none());
      Ok(Some(bytes.clone()))
    })
    .unwrap();
    assert!(
      refresh_with(&paths, "lab", Mode::Explicit, |_, etag| {
        assert_eq!(etag.unwrap().len(), 64);
        anyhow::bail!("Center unavailable")
      })
      .is_err()
    );
    let source = source(&paths, "lab").unwrap();
    assert_eq!(fs::read(cache(&paths, &source)).unwrap(), bytes);
    let status = Attempt::read(
      &cache(&paths, &source).with_extension("attempt"),
      &configuration_digest(&source).unwrap(),
    )
    .unwrap()
    .unwrap();
    assert!(!status.successful);
    let page = super::super::search(&paths, "lab", "", 0, 20, &CatalogFilters::default()).unwrap();
    assert_eq!(page["index"]["revision"], 3);
    assert_eq!(page["index"]["last_attempt_succeeded"], false);
    assert!(
      refresh_with(&paths, "lab", Mode::Background, |_, _| {
        panic!("automatic refresh must respect failure cooldown")
      })
      .unwrap()
      .is_none()
    );
    let same = refresh_with(&paths, "lab", Mode::Explicit, |_, etag| {
      assert!(etag.is_some());
      Ok(None)
    })
    .unwrap()
    .unwrap();
    assert_eq!(same["revision"], 3);
  }

  #[test]
  fn package_index_refresh_background_skips_source_already_in_flight() {
    let (_temp, paths, key) = fixture(1);
    let (started, running) = std::sync::mpsc::channel();
    let (release, wait) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
      let worker = scope.spawn(|| {
        refresh_with(&paths, "lab", Mode::Explicit, move |_, _| {
          started.send(()).unwrap();
          wait.recv_timeout(Duration::from_secs(2)).unwrap();
          Ok(Some(signed(&key, 1)))
        })
      });
      running.recv_timeout(Duration::from_secs(2)).unwrap();
      let skipped = refresh_with(&paths, "lab", Mode::Background, |_, _| {
        panic!("another request already holds the source lock")
      })
      .unwrap();
      assert!(skipped.is_none());
      release.send(()).unwrap();
      assert_eq!(worker.join().unwrap().unwrap().unwrap()["revision"], 1);
    });
  }

  #[test]
  fn removing_a_source_during_fetch_fences_cache_publication() {
    let (_temp, paths, key) = fixture(1);
    let accepted = signed(&key, 1);
    refresh_with(&paths, "lab", Mode::Explicit, |_, _| {
      Ok(Some(accepted.clone()))
    })
    .unwrap();
    let path = cache(&paths, &source(&paths, "lab").unwrap());
    let attempt = path.with_extension("attempt");
    let accepted_attempt = fs::read(&attempt).unwrap();

    let result = refresh_with(&paths, "lab", Mode::Explicit, |_, _| {
      remove_source(&paths, "lab")?;
      Ok(Some(signed(&key, 2)))
    });
    assert!(result.is_err());
    assert_eq!(fs::read(path).unwrap(), accepted);
    assert_eq!(fs::read(attempt).unwrap(), accepted_attempt);
    assert_eq!(list_sources(&paths).unwrap(), json!({"sources": []}));
  }

  #[test]
  fn package_index_refresh_never_contacts_unknown_or_automatically_disabled_sources() {
    let (_temp, paths, key) = fixture(0);
    assert!(
      refresh_with(&paths, "lab", Mode::Missing, |_, _| {
        panic!("automatic refresh is disabled")
      })
      .unwrap()
      .is_none()
    );
    assert!(
      refresh_with(&paths, "unknown", Mode::Explicit, |_, _| {
        panic!("unknown source must fail before fetch")
      })
      .is_err()
    );
    assert!(refresh_with(&paths, "lab", Mode::Explicit, |_, _| Ok(None)).is_err());
    assert_eq!(
      refresh_with(&paths, "lab", Mode::Explicit, |_, _| {
        Ok(Some(signed(&key, 4)))
      })
      .unwrap()
      .unwrap()["revision"],
      4
    );
  }
}
