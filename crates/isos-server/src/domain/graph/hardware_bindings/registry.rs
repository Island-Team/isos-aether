//! Saved hardware registry and adapter selector representations.

use super::super::{
  graph_contract::{Diagnostic, pointer_segment},
  multi_eos::segment,
};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Registry<'a> = BTreeMap<(&'a str, &'a str), Locator<'a>>;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(super) struct Locator<'a> {
  pub(super) eos_instance: &'a str,
  pub(super) package_id: &'a str,
  pub(super) package_version: &'a str,
  pub(super) service_instance: &'a str,
  pub(super) device_selector: &'a str,
}

impl Locator<'_> {
  pub(super) fn entry(&self) -> Value {
    serde_json::json!({
      "eos_instance": self.eos_instance,
      "package": {"id": self.package_id, "version": self.package_version},
      "service_instance": self.service_instance,
      "device_id": self.device_selector
    })
  }
}

pub(super) fn legacy_locator<'a>(eos_instance: &'a str, node: &'a Value) -> Option<Locator<'a>> {
  let get = |path: &str| {
    node
      .pointer(path)
      .and_then(Value::as_str)
      .filter(|text| !text.is_empty())
  };
  Some(Locator {
    eos_instance,
    package_id: get("/adapter/package/id")?,
    package_version: get("/adapter/package/version")?,
    service_instance: get("/adapter/settings/service_instance")?,
    device_selector: get("/adapter/settings/device_id")?,
  })
}

fn canonical_locator(entry: &Value) -> Option<Locator<'_>> {
  let fields = entry.as_object()?;
  if fields.len() != 4 || entry["package"].as_object()?.len() != 2 {
    return None;
  }
  Some(Locator {
    eos_instance: entry["eos_instance"].as_str().filter(|id| segment(id))?,
    package_id: entry["package"]["id"]
      .as_str()
      .filter(|id| !id.is_empty())?,
    package_version: entry["package"]["version"]
      .as_str()
      .filter(|id| !id.is_empty())?,
    service_instance: entry["service_instance"]
      .as_str()
      .filter(|id| !id.is_empty())?,
    device_selector: entry["device_id"]
      .as_str()
      .filter(|id| !id.is_empty() && id.len() <= 128)?,
  })
}

pub(super) fn parse(graph: &Value) -> Result<Registry<'_>, Diagnostic> {
  let mut resolved = BTreeMap::new();
  let mut devices = BTreeSet::new();
  for (robot_id, robot) in graph["robots"].as_object().into_iter().flatten() {
    let Some(registry) = robot.get("hardware") else {
      continue;
    };
    let invalid = |id: &str, message: &str| Diagnostic {
      path: format!(
        "/robots/{}/hardware/{}",
        pointer_segment(robot_id),
        pointer_segment(id)
      ),
      code: "invalid_hardware_registry",
      message: message.to_owned(),
      context: Default::default(),
    };
    for (id, entry) in registry
      .as_object()
      .ok_or_else(|| invalid("", "hardware must be a map"))?
    {
      let locator = canonical_locator(entry)
        .filter(|_| segment(id))
        .ok_or_else(|| invalid(id, "invalid hardware reference or package service selector"))?;
      if graph["eos_instances"][locator.eos_instance]["robot_id"] != *robot_id
        || !devices.insert(locator.clone())
      {
        return Err(invalid(
          id,
          "hardware requires a unique selector in this robot's EOS instance",
        ));
      }
      resolved.insert((robot_id.as_str(), id.as_str()), locator);
    }
  }
  Ok(resolved)
}
