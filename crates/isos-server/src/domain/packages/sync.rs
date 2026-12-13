//! Explicit graph-driven package acquisition. Graph pins never grant source-build authority.

use super::*;

const MAX_SOURCES: usize = 256;
const MAX_SOURCE_BYTES: u64 = 1_048_576;

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Sources {
  sources: BTreeMap<String, PathBuf>,
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  lineages: BTreeMap<String, String>,
}

fn source_file(paths: &Paths) -> PathBuf {
  paths.config.join("package-sources.json")
}

fn sources(paths: &Paths) -> Result<Sources> {
  let file = source_file(paths);
  if !file.exists() {
    return Ok(Sources::default());
  }
  let sources: Sources = serde_json::from_slice(&read_bounded(&file, MAX_SOURCE_BYTES)?)?;
  ensure!(
    sources.sources.len() <= MAX_SOURCES,
    "too many package sources"
  );
  for (id, source) in &sources.sources {
    validate_identity(id, "0.2.0")?;
    ensure!(
      source.is_absolute(),
      "package source must be an absolute checkout path"
    );
  }
  let mut uuids = BTreeSet::new();
  for (id, uuid) in &sources.lineages {
    lineage::validate_uuid(uuid)?;
    ensure!(
      sources.sources.contains_key(id) && uuids.insert(uuid),
      "package source lineages require one registered package ID per UUID"
    );
  }
  Ok(sources)
}

pub(super) enum Authorization<'a> {
  Explicit { rebind_from: Option<&'a Path> },
  Registered,
  Refresh,
}

pub(super) fn ensure_registered_source(paths: &Paths, id: &str, source: &Path) -> Result<()> {
  ensure!(
    source_path(paths, id)?.as_deref() == Some(source),
    "registered source for {id} changed; prepare a new install plan"
  );
  Ok(())
}

fn verified_legacy_lineage(
  paths: &Paths,
  id: &str,
  checkout: &Path,
  expected: Option<&str>,
) -> Option<String> {
  let receipt = read_receipt(paths, id, "source").ok()?;
  let uuid = receipt.package_uuid.as_deref()?;
  if receipt.source_checkout.as_deref() != Some(checkout)
    || expected.is_some_and(|expected| expected != uuid)
  {
    return None;
  }
  verify(paths, id, "source").ok()?.receipt.package_uuid
}

/// Check the verified claim against deployment-local build authority before publishing.
/// Callers hold the manager and package-store locks until payload and binding are committed.
pub(super) fn prepare_source_binding(
  paths: &Paths,
  receipt: &Receipt,
  source: &Path,
  previous: Option<&Receipt>,
  authorization: Authorization<'_>,
) -> Result<Option<Vec<u8>>> {
  let id = &receipt.id;
  let mut values = sources(paths)?;
  let registered = values.sources.get(id).map(PathBuf::as_path);
  let registered_uuid = values.lineages.get(id).map(String::as_str);
  let previous = previous.filter(|receipt| receipt.source_kind.as_deref() == Some("local_source"));
  let previous_uuid = previous.and_then(|receipt| receipt.package_uuid.as_deref());
  let uuid = receipt.package_uuid.as_deref();
  let legacy_uuid = registered
    .filter(|_| registered_uuid.or(previous_uuid).is_none())
    .and_then(|checkout| verified_legacy_lineage(paths, id, checkout, None));
  let known_uuid = registered_uuid.or(previous_uuid).or(legacy_uuid.as_deref());
  if let Some(known_uuid) = known_uuid {
    ensure!(
      uuid == Some(known_uuid),
      "source package lineage changed; choose a different package ID"
    );
  }
  if let Some(uuid) = uuid
    && let Some((owner, _)) = values.sources.iter().find(|(owner, checkout)| {
      *owner != id
        && match values.lineages.get(*owner) {
          Some(known_uuid) => known_uuid == uuid,
          None => {
            verified_legacy_lineage(paths, owner, checkout, Some(uuid)).as_deref() == Some(uuid)
          }
        }
    })
  {
    anyhow::bail!(
      "package UUID {uuid} is already bound to {owner}; use a distinct UUID for a fork"
    );
  }
  let previous_path = registered.or_else(|| {
    previous
      .filter(|receipt| receipt.package_uuid.is_some())
      .and_then(|receipt| receipt.source_checkout.as_deref())
  });
  match authorization {
    Authorization::Registered | Authorization::Refresh => ensure!(
      registered == Some(source),
      "registered source for {id} changed; prepare a new install plan"
    ),
    Authorization::Explicit {
      rebind_from: Some(old),
    } => ensure!(
      known_uuid.is_some() && old.is_absolute() && previous_path == Some(old) && old != source,
      "--rebind-from must match the previous absolute checkout path of a lineaged package"
    ),
    Authorization::Explicit { rebind_from: None } => {
      if let Some(old) = previous_path.filter(|old| *old != source)
        && uuid.is_some()
      {
        anyhow::bail!(
          "source package {id} is bound to {}; use --rebind-from to move it",
          old.display()
        );
      }
    }
  }
  if registered == Some(source) && registered_uuid == uuid {
    return Ok(None);
  }
  values.sources.insert(id.clone(), source.to_owned());
  if let Some(uuid) = uuid {
    values.lineages.insert(id.clone(), uuid.to_owned());
  }
  ensure!(
    values.sources.len() <= MAX_SOURCES,
    "too many package sources"
  );
  let bytes = serde_json::to_vec_pretty(&values)?;
  ensure!(
    bytes.len() as u64 <= MAX_SOURCE_BYTES,
    "package source configuration is too large"
  );
  Ok(Some(bytes))
}

pub(super) fn commit_source_binding(paths: &Paths, bytes: &[u8]) -> Result<()> {
  config::atomic_write(&source_file(paths), bytes)
}

#[cfg(test)]
pub(super) fn register_source(paths: &Paths, id: &str, source: &Path) -> Result<()> {
  let source = checked_root(source)?;
  let mut values = sources(paths)?;
  values.sources.insert(id.to_owned(), source);
  commit_source_binding(paths, &serde_json::to_vec_pretty(&values)?)
}

/// Synchronize selected exact pins without editing the graph, applying it, or starting workers.
/// Catalog consent is supplied by the caller; a selected source build never falls back to catalog.
#[cfg(test)]
fn graph_packages(
  paths: &Paths,
  graph: &serde_json::Value,
  mut install_catalog: impl FnMut(&str, &str) -> Result<()>,
) -> Result<Vec<pin::PackagePin>> {
  let pins = collect_pins(graph)?;
  let sources = sources(paths)?;
  for pin in &pins {
    let root = package_path(paths, &pin.id, &pin.version)?;
    if root.exists() {
      // Corrupt installed bytes must fail verification rather than selecting a different origin.
      verify(paths, &pin.id, &pin.version)?;
      continue;
    }
    if let Some(source) = sources.sources.get(&pin.id) {
      tracing::info!(
        event_code = "package_sync_build",
        "Building selected package {}@{}",
        pin.id,
        pin.version
      );
      install_registered_source(paths, source, &pin.id, &pin.version, |_| Ok(()))?;
    } else {
      tracing::info!(
        event_code = "package_sync_resolve",
        "Resolving exact package {}@{}",
        pin.id,
        pin.version
      );
      install_catalog(&pin.id, &pin.version)?;
    }
    verify(paths, &pin.id, &pin.version)?;
  }
  crate::domain::profiles::commit(paths, graph)?;
  Ok(pins)
}

/// Rebuild installed development slots using only the selected home's registered checkouts.
pub fn refresh_source_slots(paths: &Paths) -> Result<()> {
  for (id, source) in sources(paths)?.sources {
    let slot = package_path(paths, &id, "source")?;
    if !slot.try_exists()?
      || read_receipt(paths, &id, "source")?.source_kind.as_deref() != Some("local_source")
    {
      continue;
    }
    ensure_registered_source(paths, &id, &source)?;
    crate::domain::profiles::ensure_source_refresh_safe(paths, &id, "source")
      .with_context(|| format!("rebuild {id}@source"))?;
    println!("Rebuilding {id}@source");
    install_source_candidate(
      paths,
      &source,
      Some(&id),
      Some("source"),
      Authorization::Refresh,
      false,
      |_| Ok(()),
    )
    .with_context(|| format!("rebuild {id}@source"))?;
  }
  Ok(())
}

/// Return an explicitly registered local build source without executing it.
pub fn source_path(paths: &Paths, id: &str) -> Result<Option<PathBuf>> {
  Ok(sources(paths)?.sources.get(id).cloned())
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  fn paths(root: &Path) -> Paths {
    Paths {
      config: root.join("config"),
      data: root.join("data"),
      runtime: root.join("run"),
      qualification_projection: None,
    }
  }

  fn graph() -> serde_json::Value {
    json!({"cores":{"eos":{"layers":{"hardware":{"groups":{"camera":{"nodes":{
      "one":{"package":{"id":"vendor/camera","version":"0.2.8"},
        "adapter":{"package":{"id":"vendor/camera","version":"0.2.8"}}}
    }}}}}}}})
  }

  #[test]
  fn missing_exact_pin_is_deduplicated_without_graph_mutation() {
    let home = tempfile::tempdir().unwrap();
    let paths = paths(home.path());
    let graph = graph();
    let original = graph.clone();
    let mut selected = Vec::new();
    let error = graph_packages(&paths, &graph, |id, version| {
      selected.push((id.to_owned(), version.to_owned()));
      anyhow::bail!("approval required")
    })
    .unwrap_err();
    assert!(error.to_string().contains("approval required"));
    assert_eq!(selected, [("vendor/camera".into(), "0.2.8".into())]);
    assert_eq!(graph, original);
    assert!(!paths.data.join("state/packages").exists());
  }

  #[test]
  fn failed_selected_source_never_falls_back_to_catalog() {
    let home = tempfile::tempdir().unwrap();
    let paths = paths(home.path());
    let source = home.path().join("checkout");
    fs::create_dir(&source).unwrap();
    register_source(&paths, "vendor/camera", &source).unwrap();
    let error =
      graph_packages(&paths, &graph(), |_, _| panic!("source must not fall back")).unwrap_err();
    assert_eq!(
      error.downcast_ref::<std::io::Error>().unwrap().kind(),
      std::io::ErrorKind::NotFound
    );
    assert!(
      !paths
        .data
        .join("state/packages/vendor/camera/0.2.8")
        .exists()
    );
  }

  #[test]
  fn corrupt_installed_pin_is_not_replaced_from_catalog() {
    let home = tempfile::tempdir().unwrap();
    let paths = paths(home.path());
    fs::create_dir_all(package_path(&paths, "vendor/camera", "0.2.8").unwrap()).unwrap();
    assert!(graph_packages(&paths, &graph(), |_, _| panic!("corrupt pin must reject")).is_err());
  }

  #[test]
  fn registration_is_package_scoped_and_unselected_missing_source_does_not_block() {
    let home = tempfile::tempdir().unwrap();
    let paths = paths(home.path());
    let source = home.path().join("checkout");
    fs::create_dir(&source).unwrap();
    register_source(&paths, "vendor/camera", &source).unwrap();
    assert_eq!(sources(&paths).unwrap().sources["vendor/camera"], source);
    fs::remove_dir(&source).unwrap();
    let empty = json!({"cores":{"isos":{"layers":{}}}});
    assert!(
      graph_packages(&paths, &empty, |_, _| panic!("no packages selected"))
        .unwrap()
        .is_empty()
    );
  }

  fn source_fixture(root: &Path) -> PathBuf {
    let source = root.join("source");
    fs::create_dir(&source).unwrap();
    let script = r#"#!/usr/bin/env python3
import argparse, hashlib, json, pathlib, subprocess, tarfile
p=argparse.ArgumentParser()
p.add_argument('--output',required=True)
p.add_argument('--version',default='0.2.8')
a=p.parse_args()
root=pathlib.Path.cwd()
count=root.parent/'build-count'
count.write_text(str(int(count.read_text())+1) if count.exists() else '1')
out=pathlib.Path(a.output)
payload=out/'payload.txt'
payload.write_text('verified fixture')
archive=out/'payload.tar.gz'
with tarfile.open(archive,'w:gz') as tar: tar.add(payload,arcname='payload.txt')
release={'contract':'isos.package@v1','schema_version':'0.2.2','id':'vendor/camera',
'kind':'component','version':a.version,'source_commit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),
'node_contributions':{},'assets':[{'os':'linux','arch':__import__('platform').machine(),
'url':f'https://github.com/vendor/camera/releases/download/v{a.version}/payload.tar.gz',
'size_bytes':archive.stat().st_size,'sha256':hashlib.sha256(archive.read_bytes()).hexdigest()}]}
(out/'release.json').write_text(json.dumps(release))
"#;
    fs::write(source.join("build.sh"), script).unwrap();
    fs::set_permissions(source.join("build.sh"), fs::Permissions::from_mode(0o700)).unwrap();
    for args in [
      vec!["init", "-q"],
      vec!["add", "build.sh"],
      vec![
        "-c",
        "user.name=Fixture",
        "-c",
        "user.email=test@example.invalid",
        "commit",
        "-qm",
        "fixture",
      ],
    ] {
      assert!(
        Command::new("git")
          .args(args)
          .current_dir(&source)
          .status()
          .unwrap()
          .success()
      );
    }
    source
  }

  #[test]
  fn registered_source_reuses_installed_bytes_even_when_checkout_cannot_build() {
    let home = tempfile::tempdir().unwrap();
    let paths = paths(home.path());
    let source = source_fixture(home.path());
    install_source(&paths, &source, Some("vendor/camera"), Some("0.2.7"), None).unwrap();
    let graph = graph();
    let original = graph.clone();
    graph_packages(&paths, &graph, |_, _| {
      panic!("registered source must be used")
    })
    .unwrap();
    assert_eq!(
      fs::read_to_string(home.path().join("build-count")).unwrap(),
      "2"
    );
    verify(&paths, "vendor/camera", "0.2.8").unwrap();
    graph_packages(&paths, &graph, |_, _| {
      panic!("registered source must be used")
    })
    .unwrap();
    assert_eq!(
      fs::read_to_string(home.path().join("build-count")).unwrap(),
      "2"
    );
    fs::write(source.join("dirty"), "untracked").unwrap();
    graph_packages(&paths, &graph, |_, _| {
      panic!("local source cannot fall back")
    })
    .unwrap();
    assert_eq!(
      fs::read_to_string(home.path().join("build-count")).unwrap(),
      "2"
    );
    fs::remove_file(source.join("dirty")).unwrap();
    fs::write(source.join("build.sh"), "#!/bin/sh\nexit 7\n").unwrap();
    assert!(
      Command::new("git")
        .args([
          "-c",
          "user.name=Fixture",
          "-c",
          "user.email=test@example.invalid",
          "commit",
          "-qam",
          "broken build"
        ])
        .current_dir(&source)
        .status()
        .unwrap()
        .success()
    );
    graph_packages(&paths, &graph, |_, _| {
      panic!("installed source must be reused")
    })
    .unwrap();
    assert_eq!(
      fs::read_to_string(home.path().join("build-count")).unwrap(),
      "2"
    );
    verify(&paths, "vendor/camera", "0.2.8").unwrap();
    verify(&paths, "vendor/camera", "0.2.7").unwrap();
    assert_eq!(graph, original);
  }

  #[test]
  fn catalog_sync_installs_missing_exact_pin_then_reuses_verified_bytes() {
    let home = tempfile::tempdir().unwrap();
    let paths = paths(home.path());
    let source = source_fixture(home.path());
    let staging = tempfile::tempdir().unwrap();
    assert!(
      Command::new(source.join("build.sh"))
        .arg("--output")
        .arg(staging.path())
        .current_dir(&source)
        .status()
        .unwrap()
        .success()
    );
    let release = read_manifest(&staging.path().join("release.json")).unwrap();
    graph_packages(&paths, &graph(), |id, version| {
      assert_eq!((id, version), ("vendor/camera", "0.2.8"));
      install_local(&paths, &release, &staging.path().join("payload.tar.gz"))?;
      Ok(())
    })
    .unwrap();
    graph_packages(&paths, &graph(), |_, _| {
      panic!("installed pin must not download again")
    })
    .unwrap();
    assert!(!source_file(&paths).exists());
  }
}
