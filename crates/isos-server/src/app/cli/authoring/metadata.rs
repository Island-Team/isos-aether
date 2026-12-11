//! Resolve author-provided metadata into the existing package release contract.
use super::{ARCHIVE, Package};
use crate::domain::{
  packages,
  registry::release::{
    Compatibility, EI_PYTHON_PACKAGE_PAYLOADS, EI_PYTHON_WORKER, OwnerCapability,
  },
};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{path::Path, process::Command};

pub(super) struct ReleaseMetadata {
  source_commit: String,
  repository: Option<String>,
  release_url: Option<String>,
  compatibility: Option<Compatibility>,
  pub(super) asset_url: String,
}

impl ReleaseMetadata {
  pub(super) fn resolve(
    source: &Path,
    package: &Package,
    version: &str,
    mut compatibility: Option<Compatibility>,
    python: bool,
    python_package_payloads: bool,
  ) -> Result<Self> {
    let repository = package
      .source_url
      .as_deref()
      .map(canonical_public_repository)
      .transpose()?;
    let public = repository.is_some();
    validate_text("description", package.description.as_deref(), 1000, public)?;
    validate_text("license", package.license.as_deref(), 128, public)?;
    let (source_commit, release_url, asset_url) = match &repository {
      Some(url) => {
        let tag = format!("v{version}");
        ensure!(
          tag.len() <= 100
            && tag
              .bytes()
              .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.')),
          "public package version cannot form a supported GitHub tag"
        );
        let (commit, _) = packages::git_identity(source)
          .context("public package source must be a Git checkout with a commit at HEAD")?;
        (
          commit,
          Some(format!("{url}/releases/tag/{tag}")),
          format!("{url}/releases/download/{tag}/{ARCHIVE}"),
        )
      }
      None => (
        local_source_commit(source),
        None,
        format!(
          "https://github.com/example/isos-local-package/releases/download/v{version}/{ARCHIVE}"
        ),
      ),
    };

    if (public || python) && compatibility.is_none() {
      let current = semver::Version::parse(env!("CARGO_PKG_VERSION"))?;
      compatibility = Some(Compatibility {
        isos_min_inclusive: current.to_string(),
        isos_max_exclusive: format!("{}.{}.0", current.major, current.minor + 1),
        required_owner_capabilities: Vec::new(),
      });
    }
    if let (true, Some(compatibility)) = (python, &mut compatibility) {
      let capabilities = &mut compatibility.required_owner_capabilities;
      for capability in [
        Some(EI_PYTHON_WORKER),
        python_package_payloads.then_some(EI_PYTHON_PACKAGE_PAYLOADS),
      ]
      .into_iter()
      .flatten()
      {
        if !capabilities
          .iter()
          .any(|entry| entry.owner == "ei" && entry.capability == capability)
        {
          capabilities.push(OwnerCapability {
            owner: "ei".into(),
            capability: capability.into(),
          });
        }
      }
    }

    Ok(Self {
      source_commit,
      repository,
      release_url,
      compatibility,
      asset_url,
    })
  }

  pub(super) fn apply(&self, manifest: &mut Value, package: &Package) -> Result<()> {
    manifest["source_commit"] = serde_json::json!(self.source_commit);
    for (key, value) in [
      ("description", package.description.as_deref()),
      ("license", package.license.as_deref()),
      ("source_url", self.repository.as_deref()),
      ("release_url", self.release_url.as_deref()),
    ] {
      if let Some(value) = value {
        manifest[key] = serde_json::json!(value);
      }
    }
    if let Some(compatibility) = &self.compatibility {
      manifest["compatibility"] = serde_json::to_value(compatibility)?;
    }
    Ok(())
  }
}

fn canonical_public_repository(input: &str) -> Result<String> {
  let repository = packages::github_release_repository(input)?;
  // The catalog accepts repository path segments of at most 100 bytes that
  // begin and end with an ASCII letter or digit.
  ensure!(
    repository.split('/').all(|segment| {
      segment.len() <= 100
        && segment
          .as_bytes()
          .first()
          .is_some_and(u8::is_ascii_alphanumeric)
        && segment
          .as_bytes()
          .last()
          .is_some_and(u8::is_ascii_alphanumeric)
    }),
    "package.source_url has a repository name unsupported by the Package Center"
  );
  Ok(format!("https://github.com/{repository}"))
}

fn validate_text(name: &str, text: Option<&str>, limit: usize, required: bool) -> Result<()> {
  if let Some(text) = text {
    ensure!(
      !text.trim().is_empty() && text.len() <= limit,
      "package.{name} must contain 1..{limit} UTF-8 bytes of text"
    );
  } else {
    ensure!(!required, "public package source requires package.{name}");
  }
  Ok(())
}

fn local_source_commit(source: &Path) -> String {
  Command::new("git")
    .args(["rev-parse", "HEAD"])
    .current_dir(source)
    .output()
    .ok()
    .filter(|output| output.status.success())
    .and_then(|output| String::from_utf8(output.stdout).ok())
    .map(|commit| commit.trim().to_owned())
    .unwrap_or_else(|| "0".repeat(40))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn repository_urls_use_the_checked_release_and_catalog_repository_shape() {
    let expected = "https://github.com/Island-Team/camera";
    assert_eq!(canonical_public_repository(expected).unwrap(), expected);
    assert_eq!(
      canonical_public_repository(&format!("{expected}.git")).unwrap(),
      expected
    );
    for invalid in [
      "http://github.com/Island-Team/camera",
      "https://github.com.example/Island-Team/camera",
      "https://github.com/Island-Team/camera/tree/main",
      "https://github.com/Island-Team/camera?token=value",
      "https://github.com/Island-Team/_camera",
    ] {
      assert!(canonical_public_repository(invalid).is_err(), "{invalid}");
    }
  }

  #[test]
  fn selecting_public_metadata_requires_catalog_fields_and_real_git_head() {
    let root = tempfile::tempdir().unwrap();
    let mut package = Package {
      id: "vendor/camera".into(),
      version: "0.2.0".into(),
      uuid: "16ecf74b-ff53-4eb3-a849-1f49b2ead970".into(),
      kind: "component".into(),
      description: None,
      license: None,
      source_url: Some("https://github.com/vendor/camera".into()),
    };
    let assert_rejected = |package: &Package, message: &str| {
      let error = ReleaseMetadata::resolve(root.path(), package, "0.2.0", None, false, false)
        .err()
        .unwrap();
      assert!(error.to_string().contains(message), "{error}");
    };
    assert_rejected(&package, "description");
    package.description = Some("Camera package".into());
    assert_rejected(&package, "license");
    package.license = Some("Apache-2.0".into());
    assert_rejected(&package, "Git checkout");
  }
}
