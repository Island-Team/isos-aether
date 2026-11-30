//! Explicit graph-driven package acquisition. Graph pins never grant source-build authority.

use super::*;

const MAX_SOURCES: usize = 256;
const MAX_SOURCE_BYTES: u64 = 1_048_576;

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Sources {
  sources: BTreeMap<String, PathBuf>,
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
  Ok(sources)
}

/// Remember package-level build authority only after an explicitly approved source install.
/// The file is deployment-local configuration, never a graph or publisher-controlled input.
pub(super) fn register_source(paths: &Paths, id: &str, source: &Path) -> Result<()> {
  validate_identity(id, "0.2.0")?;
  let source = checked_root(source)?;
  let _lock = Lock::take(paths)?;
  let mut values = sources(paths)?;
  values.sources.insert(id.to_owned(), source);
  ensure!(
    values.sources.len() <= MAX_SOURCES,
    "too many package sources"
  );
  let bytes = serde_json::to_vec_pretty(&values)?;
  ensure!(
    bytes.len() as u64 <= MAX_SOURCE_BYTES,
    "package source configuration is too large"
  );
  config::atomic_write(&source_file(paths), &bytes)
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
      install_source_with_cancel(paths, source, Some(&pin.id), Some(&pin.version), None)?;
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
    install_source(&paths, &source, Some("vendor/camera"), Some("0.2.7")).unwrap();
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
