use std::{fs, path::Path};
use serde_json::json;
use crate::{Owner, Registry, Result, SdkError};

/// Create a fresh, reviewable SDK inventory. Existing destinations are refused;
/// package publication remains the IsOS verified-package workflow.
pub fn export(registry: &Registry, destination: &Path) -> Result<()> {
  export_for(registry, destination, Owner::Eos)
}

/// Export an inventory for the selected owner; publication remains owner-managed.
pub fn export_for(registry: &Registry, destination: &Path, owner: Owner) -> Result<()> {
  let parent = destination
    .parent()
    .filter(|path| !path.as_os_str().is_empty())
    .unwrap_or_else(|| Path::new("."));
  let parent = parent
    .canonicalize()
    .map_err(|e| SdkError(format!("export parent: {e}")))?;
  if parent.components().any(|p| p.as_os_str() == "contract")
    || destination
      .file_name()
      .is_none_or(|name| name == "contract")
  {
    return Err(SdkError(
      "SDK export refuses canonical contract paths".into(),
    ));
  }
  let name = destination
    .file_name()
    .ok_or_else(|| SdkError("export requires directory name".into()))?;
  let target = parent.join(name);
  fs::create_dir(&target)
    .map_err(|e| SdkError(format!("export requires a fresh directory: {e}")))?;
  let bytes = serde_json::to_vec_pretty(
    &json!({"format":owner.inventory_format(),"nodes":registry.inventory()}),
  )?;
  if let Err(error) = fs::write(target.join("inventory.json"), bytes) {
    let _ = fs::remove_dir(&target);
    return Err(SdkError(format!("export write: {error}")));
  }
  Ok(())
}
