use crate::{app::config, domain::version};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::json;
use std::{fs, os::unix::net::UnixStream, path::Path, process::Command};

#[derive(Default, Deserialize)]
#[serde(default)]
struct InstallSettings {
  install: InstallSection,
}

#[derive(Deserialize)]
#[serde(default)]
struct InstallSection {
  release_repository: String,
  channel: String,
}

impl Default for InstallSection {
  fn default() -> Self {
    Self {
      release_repository: "Island-Team/isos-aether".into(),
      channel: "stable".into(),
    }
  }
}

#[derive(Deserialize)]
struct Release {
  tag_name: String,
  prerelease: bool,
  draft: bool,
  assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
  name: String,
  browser_download_url: String,
}

fn settings() -> Result<InstallSettings> {
  let executable = std::env::current_exe()?.canonicalize()?;
  let explicit = std::env::var_os("ISOS_INSTALL_CONFIG")
    .or_else(|| std::env::var_os("ISOS_CONFIG"))
    .map(std::path::PathBuf::from);
  let selected = if explicit.is_none()
    && let Some(path) = config::Paths::discover()
      .ok()
      .map(|paths| paths.config.join("isos.toml"))
    && path.is_file()
  {
    Some((path, false))
  } else {
    install_config_path(
      explicit,
      &executable,
      &Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
    )?
  };
  let source = match selected {
    Some((path, required)) => config::merged_owned_toml_source(&path, required, &["install"])?,
    None => String::new(),
  };
  settings_from_source(&source, |name| std::env::var(name).ok())
}

fn install_config_path(
  explicit: Option<std::path::PathBuf>,
  executable: &Path,
  source_root: &Path,
) -> Result<Option<(std::path::PathBuf, bool)>> {
  if let Some(path) = explicit {
    ensure!(path.is_absolute(), "ISOS_INSTALL_CONFIG must be absolute");
    return Ok(Some((path, true)));
  }
  if let Some(prefix) = executable.parent().and_then(Path::parent) {
    let directory = prefix.join("share/isos/config");
    if directory.is_dir() {
      return Ok(Some((directory.join("isos.toml"), false)));
    }
  }
  if source_root.join("Cargo.toml").is_file() && source_root.join("install.sh").is_file() {
    return Ok(Some((source_root.join("config/isos.toml"), false)));
  }
  Ok(None)
}

fn settings_from_source(
  source: &str,
  get: impl Fn(&str) -> Option<String>,
) -> Result<InstallSettings> {
  let mut settings: InstallSettings = toml::from_str(source)?;
  if let Some(value) = get("ISOS_RELEASE_REPOSITORY") {
    settings.install.release_repository = value;
  }
  if let Some(value) = get("ISOS_RELEASE_CHANNEL") {
    settings.install.channel = value;
  }
  ensure!(
    settings.install.release_repository.split('/').count() == 2
      && settings
        .install
        .release_repository
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '/')),
    "invalid release repository"
  );
  ensure!(
    matches!(settings.install.channel.as_str(), "stable" | "prerelease"),
    "invalid release channel"
  );
  Ok(settings)
}

fn releases() -> Result<Vec<Release>> {
  let settings = settings()?;
  let url = format!(
    "https://api.github.com/repos/{}/releases?per_page=20",
    settings.install.release_repository
  );
  let client = reqwest::blocking::Client::builder()
    .user_agent("isos-updater")
    .build()?;
  let entries: Vec<Release> = client.get(url).send()?.error_for_status()?.json()?;
  Ok(
    entries
      .into_iter()
      .filter(|entry| {
        !entry.draft && (settings.install.channel == "prerelease" || !entry.prerelease)
      })
      .collect(),
  )
}

pub(crate) fn install(source: &Path) -> Result<()> {
  let source = source
    .canonicalize()
    .with_context(|| format!("source path {}", source.display()))?;
  let installer = source.join("install.sh");
  ensure!(
    installer.is_file(),
    "{} does not contain root install.sh",
    source.display()
  );
  let status = Command::new("bash")
    .arg(installer)
    .current_dir(&source)
    .status()?;
  ensure!(status.success(), "source installation failed: {status}");
  Ok(())
}

pub(crate) fn update() -> Result<()> {
  let entries = releases()?;
  println!("Installed IsOS {}", env!("CARGO_PKG_VERSION"));
  for entry in entries.iter().take(10) {
    println!(
      "{}{}",
      entry.tag_name,
      if entry.prerelease {
        " (prerelease)"
      } else {
        ""
      }
    );
  }
  if entries.is_empty() {
    println!("No releases available");
  }
  Ok(())
}

pub(crate) fn upgrade(version: Option<&str>) -> Result<()> {
  let entries = releases()?;
  let installed = semver::Version::parse(env!("CARGO_PKG_VERSION"))?;
  let chosen = match version {
    Some(version) => entries
      .iter()
      .find(|entry| entry.tag_name == version || entry.tag_name == format!("v{version}")),
    None => entries
      .iter()
      .filter_map(|entry| {
        semver::Version::parse(entry.tag_name.trim_start_matches('v'))
          .ok()
          .filter(|candidate| candidate > &installed)
          .map(|candidate| (candidate, entry))
      })
      .max_by(|left, right| left.0.cmp(&right.0))
      .map(|(_, entry)| entry),
  }
  .context("requested release is unavailable")?;
  let target = semver::Version::parse(chosen.tag_name.trim_start_matches('v'))
    .context("release tag is not a semantic version")?;
  ensure!(
    target > installed,
    "release {target} is not newer than installed {installed}"
  );
  let arch = match std::env::consts::ARCH {
    "x86_64" => "x86_64",
    "aarch64" => "aarch64",
    other => bail!("unsupported architecture: {other}"),
  };
  let bundle_name = format!(
    "isos-{}-linux-{arch}.tar.gz",
    chosen.tag_name.trim_start_matches('v')
  );
  let checksum_name = format!("{bundle_name}.sha256");
  let bundle = chosen
    .assets
    .iter()
    .find(|asset| asset.name == bundle_name)
    .context("release bundle missing")?;
  let checksum = chosen
    .assets
    .iter()
    .find(|asset| asset.name == checksum_name)
    .context("release checksum missing")?;
  let client = reqwest::blocking::Client::builder()
    .user_agent("isos-updater")
    .build()?;
  let bundle_bytes = client
    .get(&bundle.browser_download_url)
    .send()?
    .error_for_status()?
    .bytes()?;
  let checksum_text = client
    .get(&checksum.browser_download_url)
    .send()?
    .error_for_status()?
    .text()?;
  use sha2::Digest;
  let actual = hex::encode(sha2::Sha256::digest(&bundle_bytes));
  let expected = checksum_text
    .split_whitespace()
    .next()
    .context("empty release checksum")?;
  ensure!(actual == expected, "release checksum mismatch");
  let temporary_root = config::Paths::discover()?.data.join("tmp");
  fs::create_dir_all(&temporary_root)?;
  let download = tempfile::tempdir_in(&temporary_root)?;
  let archive = download.path().join(&bundle_name);
  fs::write(&archive, bundle_bytes)?;
  let executable = std::env::current_exe()?.canonicalize()?;
  let installed = executable
    .parent()
    .and_then(|path| path.parent())
    .map(|path| path.join("share/isos/install.sh"));
  let source = installed
    .filter(|path| path.is_file())
    .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../install.sh"));
  ensure!(
    source.is_file(),
    "root installer unavailable; use source install"
  );
  let status = Command::new("bash")
    .arg(source)
    .arg("--bundle")
    .arg(&archive)
    .args(
      executable
        .ancestors()
        .nth(4)
        .filter(|prefix| prefix.join("releases").is_dir())
        .map(|prefix| vec!["--prefix".into(), prefix.as_os_str().to_os_string()])
        .unwrap_or_default(),
    )
    .status()?;
  ensure!(status.success(), "release upgrade failed: {status}");
  Ok(())
}

pub(crate) fn doctor(paths: &config::Paths, _deployment: &str) -> Result<()> {
  let support = version::bundled()?;
  let manager = if UnixStream::connect(paths.socket()).is_ok() {
    "running"
  } else {
    "stopped"
  };
  let ui_settings = crate::app::isosui::ui_settings()?;
  let ui_ready = std::env::var_os("ISOSUI_DIST_DIR")
    .map(std::path::PathBuf::from)
    .is_some_and(|path| path.join("index.html").is_file());
  let eos_ready = std::env::var_os("ISOS_AETHER_BIN_DIR")
    .map(std::path::PathBuf::from)
    .is_some_and(|path| {
      path.join("aether-profile").is_file() && path.join("aether-runtime").is_file()
    });
  let ei_ready = std::env::var_os("ISOS_EI_BIN_DIR")
    .map(std::path::PathBuf::from)
    .is_some_and(|path| path.join("ei-config").is_file());
  println!(
    "{}",
    serde_json::to_string_pretty(&json!({
      "isos_version": env!("CARGO_PKG_VERSION"),
      "manager": manager,
      "mode": paths.mode()?,
      "interfaces": support,
      "ui_settings": {"default_interface": ui_settings.default_interface, "locale": ui_settings.locale},
      "assets": {"ui": ui_ready, "eos": eos_ready, "ei": ei_ready}
    }))?
  );
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn install_local_partial_values_layer_over_portable_defaults() {
    let temporary = tempfile::tempdir().unwrap();
    let local = temporary.path().join("install.toml");
    let defaults = "";
    let load = |required| -> Result<InstallSettings> {
      let source = config::merged_owned_toml_source(&local, required, &["install"])?;
      settings_from_source(&source, |_| None)
    };
    assert_eq!(load(false).unwrap().install.channel, "stable");
    assert!(load(true).is_err());
    fs::write(&local, "# local notes only\n").unwrap();
    assert_eq!(load(true).unwrap().install.channel, "stable");
    fs::write(&local, "[install]\nchannel='prerelease'\n").unwrap();
    let partial = load(true).unwrap();
    assert_eq!(partial.install.channel, "prerelease");
    let factory: InstallSettings = toml::from_str(defaults).unwrap();
    assert_eq!(
      factory.install.release_repository,
      "Island-Team/isos-aether"
    );
    assert_eq!(
      partial.install.release_repository,
      factory.install.release_repository
    );
    let source = config::merged_owned_toml_source(&local, true, &["install"]).unwrap();
    assert_eq!(
      settings_from_source(&source, |name| (name == "ISOS_RELEASE_CHANNEL")
        .then(|| "stable".to_owned()))
      .unwrap()
      .install
      .channel,
      "stable"
    );
    fs::write(&local, include_str!("../../../../../config/isos.toml")).unwrap();
    assert_eq!(load(true).unwrap().install.channel, "stable");
    fs::write(&local, "[unknown]\nvalue=true\n").unwrap();
    assert!(load(true).is_err());
    fs::write(&local, "[install]\nchannel='invalid'\n").unwrap();
    assert!(load(true).is_err());
    fs::write(&local, "[bad TOML").unwrap();
    assert!(load(true).is_err());
  }

  #[test]
  fn install_selection_is_explicit_then_installed_then_anchored_checkout() {
    let temporary = tempfile::tempdir().unwrap();
    let root = temporary.path();
    let source = root.join("checkout");
    let prefix = root.join("product");
    let executable = prefix.join("bin/isos");
    fs::create_dir_all(source.join("config/isos")).unwrap();
    fs::write(
      source.join("config/isos.toml"),
      "[install]\nchannel='prerelease'\n",
    )
    .unwrap();
    // A similarly named file alone does not make an unrelated tree a checkout.
    assert!(
      install_config_path(None, &executable, &source)
        .unwrap()
        .is_none()
    );
    fs::write(source.join("Cargo.toml"), "").unwrap();
    fs::write(source.join("install.sh"), "").unwrap();
    assert_eq!(
      install_config_path(None, &executable, &source).unwrap(),
      Some((source.join("config/isos.toml"), false))
    );
    let installed = prefix.join("share/isos/config");
    fs::create_dir_all(&installed).unwrap();
    assert_eq!(
      install_config_path(None, &executable, &source).unwrap(),
      Some((installed.join("isos.toml"), false))
    );
    let explicit = root.join("explicit.toml");
    assert_eq!(
      install_config_path(Some(explicit.clone()), &executable, &source).unwrap(),
      Some((explicit, true))
    );
    assert!(install_config_path(Some("relative.toml".into()), &executable, &source).is_err());
  }

  #[test]
  fn release_environment_overrides_toml_and_is_validated() {
    let source = "";
    let settings = settings_from_source(source, |name| {
      match name {
        "ISOS_RELEASE_REPOSITORY" => Some("Island-Team/test-releases"),
        "ISOS_RELEASE_CHANNEL" => Some("prerelease"),
        _ => None,
      }
      .map(str::to_owned)
    })
    .unwrap();
    assert_eq!(
      settings.install.release_repository,
      "Island-Team/test-releases"
    );
    assert_eq!(settings.install.channel, "prerelease");
    assert!(
      settings_from_source(source, |name| {
        (name == "ISOS_RELEASE_CHANNEL").then(|| "unknown".to_owned())
      })
      .is_err()
    );
  }
}
