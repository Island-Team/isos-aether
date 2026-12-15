//! Bounded access to the EI-owned Mission history, including after Stop.
use crate::app::config::Paths;
use anyhow::{Result, ensure};
use serde_json::Value;
use std::{process::Command, time::Duration};

const REPLY_BYTES: usize = 16 * 1024 * 1024;
const READ_TIMEOUT: Duration = Duration::from_secs(5);

pub(crate) fn read(
  paths: &Paths,
  deployment: &str,
  filters: impl IntoIterator<Item = (&'static str, String)>,
) -> Result<Value> {
  crate::runtime::process::validate_deployment_name(deployment)?;
  let adapter = super::core_setup::adapter_path(paths, "ei")?.with_file_name("ei");
  let mut command = Command::new(adapter);
  command
    .arg("mission-monitor")
    .arg("--deployment")
    .arg(deployment)
    .arg("--config")
    .arg(paths.config.join("mission.md"))
    .arg("--data")
    .arg(paths.owner_data("ei").join("mission").join(deployment));
  for (name, value) in filters {
    command.arg(format!("{name}={value}"));
  }

  let (status, snapshot) =
    super::core_setup::read_adapter(command, Vec::new(), REPLY_BYTES, READ_TIMEOUT)?;
  ensure!(
    status.success()
      && snapshot["schema_version"] == "0.1.0"
      && snapshot["deployment"] == deployment,
    "invalid Mission monitor reply"
  );
  Ok(snapshot)
}
