use std::path::Path;
use serde_json::json;
use crate::{export, Registry, Result, SdkError};

/// Stage an EOS-compatible node-types sidecar and its pinned native library.
/// The result still needs a qualified IsOS package release and installation.
pub fn export_native(
  definition: &crate::CompiledNode,
  package: &serde_json::Value,
  library: &Path,
  destination: &Path,
) -> Result<()> {
  use sha2::{Digest, Sha256};
  use std::path::Component;
  let metadata = definition.metadata();
  let implementation = &metadata["implementation"];
  if !definition.executable()
    || implementation["kind"] != "native_plugin"
    || implementation["abi"] != "isos_node_v1"
    || metadata["kind"] != "software"
    || definition.requires_pools()
  {
    return Err(SdkError(
      "native export requires a software v1 declaration without owner pool dependencies".into(),
    ));
  }
  let relative = implementation["library"]
    .as_str()
    .ok_or_else(|| SdkError("missing library declaration".into()))?;
  if relative
    .bytes()
    .next()
    .is_none_or(|first| !(first.is_ascii_alphanumeric() || first == b'_'))
    || !relative
      .bytes()
      .all(|byte| byte.is_ascii_alphanumeric() || b"_./-".contains(&byte))
  {
    return Err(SdkError("invalid native library path".into()));
  }
  let relative = Path::new(relative);
  if relative
    .extension()
    .is_none_or(|extension| extension != "so")
    || relative
      .components()
      .any(|component| !matches!(component, Component::Normal(_)))
  {
    return Err(SdkError(
      "library must be a safe package-relative .so path".into(),
    ));
  }
  let id = package["id"].as_str().unwrap_or("");
  let version = package["version"].as_str().unwrap_or("");
  if package.as_object().is_none_or(|fields| fields.len() != 2)
    || id.split('/').count() != 2
    || id.split('/').any(|part| {
      part.is_empty()
        || !part
          .bytes()
          .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
    })
    || version.split('.').count() != 3
    || version
      .split('.')
      .any(|part| part.is_empty() || !part.bytes().all(|c| c.is_ascii_digit()))
  {
    return Err(SdkError(
      "package requires exact id and numeric three-component version".into(),
    ));
  }
  let bytes = std::fs::read(library).map_err(|e| SdkError(format!("read native artifact: {e}")))?;
  if !bytes.starts_with(b"\x7fELF") {
    return Err(SdkError(
      "native artifact must be a Linux ELF library".into(),
    ));
  }
  let digest = format!("{:x}", Sha256::digest(&bytes));
  // Canonical descriptors are references and are omitted from contributed data.
  // This temporary inventory must not re-admit canonical data.
  let inventory = definition.inventory();
  let bridge_adapters = if metadata.get("bridge").is_some() {
    vec![json!({"core":"eos","adapter":"unix_socket","node_type":definition.id()})]
  } else {
    vec![]
  };
  let sidecar = json!({"package":package,"node_types":[metadata],"data_types":definition.local_datatypes(),"libraries":[{"path":relative,"sha256":digest}],"safety_adapters":[],"adapter_families":[],"bridge_adapters":bridge_adapters});
  if serde_json::to_vec(&sidecar)?.len() > 1024 * 1024 {
    return Err(SdkError("native sidecar exceeds 1 MiB".into()));
  }
  // Fresh-directory protection is shared with ordinary inspect/export output.
  export(&Registry::new(), destination)?;
  let result = (|| -> std::io::Result<()> {
    let target = destination.join(relative);
    if let Some(parent) = target.parent() {
      std::fs::create_dir_all(parent)?;
    }
    std::fs::write(target, &bytes)?;
    std::fs::write(
      destination.join("node-types.json"),
      serde_json::to_vec_pretty(&sidecar)?,
    )?;
    std::fs::write(
      destination.join("inventory.json"),
      serde_json::to_vec_pretty(&json!({"format":"eos.sdk.inventory.v1","nodes":[inventory]}))?,
    )?;
    Ok(())
  })();
  if let Err(error) = result {
    let _ = std::fs::remove_dir_all(destination);
    return Err(SdkError(format!("native export write: {error}")));
  }
  Ok(())
}
