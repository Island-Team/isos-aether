//! eos.dataset.export.manifest@v0.2 declaration.

/// Authoritative graph declaration consumed by the compiled registry.
pub fn declaration() -> serde_json::Value {
  serde_json::json!({
    "capabilities": [],
    "core": "eos",
    "description": "Writes a deterministic manifest from owner-authorized episode references",
    "group": "export",
    "id": "eos.dataset.export.manifest@v0.2",
    "implementation": {
      "kind": "built_in"
    },
    "inputs": [
      {
        "cardinality": "one",
        "data_class": "command",
        "data_type": "manifest_request@v0.2",
        "delivery_mode": "declaration",
        "description": "Isolated manifest_request@v0.2 value",
        "name": "request",
        "required": false,
        "transport": "none"
      }
    ],
    "kind": "software",
    "layer": "dataset",
    "lifecycle": "internal",
    "outputs": [
      {
        "cardinality": "one",
        "data_class": "state",
        "data_type": "dataset_manifest_reference@v0.2",
        "delivery_mode": "declaration",
        "description": "Isolated dataset_manifest_reference@v0.2 value",
        "name": "manifest",
        "required": false,
        "transport": "none"
      }
    ],
    "safety_adapter_type": null,
    "settings": []
  })
}

use crate::direct::{valid_identity, CanonicalPayloads, DirectError, IsolatedHealth, TypedOutput};
use std::{
  collections::BTreeSet,
  fs::{self, OpenOptions},
  io::Write,
  path::{Path, PathBuf},
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub struct DatasetManifest {
  root: PathBuf,
  run_id: String,
  authorized: BTreeSet<String>,
  latest: Option<TypedOutput>,
  stopped: bool,
}

impl DatasetManifest {
  pub fn start(
    root: &Path,
    run_id: &str,
    authorized: BTreeSet<String>,
  ) -> Result<Self, DirectError> {
    if !valid_identity(run_id, 128)
      || authorized.is_empty()
      || !authorized.iter().all(|id| valid_identity(id, 128))
    {
      return Err(DirectError("invalid manifest authorization".into()));
    }
    Ok(Self {
      root: root.into(),
      run_id: run_id.into(),
      authorized,
      latest: None,
      stopped: false,
    })
  }

  pub fn input(&mut self, port: &str, payload: &Value) -> Result<TypedOutput, DirectError> {
    if self.stopped || port != "request" {
      return Err(DirectError("manifest input closed or undeclared".into()));
    }
    CanonicalPayloads.validate_data_payload("manifest_request@v0.2", payload)?;
    if payload["run_id"] != self.run_id {
      return Err(DirectError("manifest run fence mismatch".into()));
    }
    if ["split_policy_id", "label_policy_id"].iter().any(|field| {
      payload[*field]
        .as_str()
        .is_none_or(|value| !valid_identity(value, 64))
    }) {
      return Err(DirectError("invalid manifest policy identity".into()));
    }
    let ids = payload["episodes"]
      .as_array()
      .ok_or_else(|| DirectError("episodes missing".into()))?;
    let mut sources = Vec::new();
    let mut selected = BTreeSet::new();
    for reference in ids {
      let id = reference["episode_id"]
        .as_str()
        .ok_or_else(|| DirectError("episode ID invalid".into()))?;
      if !selected.insert(id) {
        return Err(DirectError("duplicate episode ID".into()));
      }
      if !valid_identity(id, 128) || !self.authorized.contains(id) {
        return Err(DirectError("episode not authorized".into()));
      }
      let bytes = fs::read(self.root.join(format!("{id}.jsonl")))
        .map_err(|error| DirectError(format!("episode unavailable: {error}")))?;
      if bytes.len() > 16_777_216 {
        return Err(DirectError("episode exceeds export bound".into()));
      }
      let mut count = 0u64;
      for line in bytes
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
      {
        let record: Value = serde_json::from_slice(line)
          .map_err(|_| DirectError("episode has malformed record".into()))?;
        CanonicalPayloads.validate_data_payload("evidence_record@v0.2", &record)?;
        if record["run_id"] != self.run_id {
          return Err(DirectError("episode run fence mismatch".into()));
        }
        count += 1;
      }
      let digest = format!("{:x}", Sha256::digest(&bytes));
      if reference["sha256"] != digest || reference["record_count"].as_u64() != Some(count) {
        return Err(DirectError(
          "episode reference changed or incomplete".into(),
        ));
      }
      let split = if digest.as_bytes()[0] % 10 == 0 {
        "test"
      } else {
        "train"
      };
      sources.push(json!({"episode_id":id,"record_count":count,"sha256":digest,"split":split}));
    }
    sources.sort_by(|a, b| a["episode_id"].as_str().cmp(&b["episode_id"].as_str()));
    let manifest = json!({"run_id":self.run_id,"sources":sources,
      "split_policy_id":payload["split_policy_id"],"label_policy_id":payload["label_policy_id"]});
    let bytes = serde_json::to_vec(&manifest)
      .map_err(|error| DirectError(format!("manifest encoding failed: {error}")))?;
    let digest = format!("{:x}", Sha256::digest(&bytes));
    let id = format!("manifest_{}", &digest[..24]);
    let path = self.root.join(format!("{id}.json"));
    match OpenOptions::new().write(true).create_new(true).open(&path) {
      Ok(mut file) => file
        .write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(|error| DirectError(format!("manifest write uncertain: {error}")))?,
      Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
        if fs::read(&path).ok().as_deref() != Some(bytes.as_slice()) {
          return Err(DirectError(
            "manifest digest collision or changed bytes".into(),
          ));
        }
      }
      Err(error) => return Err(DirectError(format!("manifest store unavailable: {error}"))),
    }
    let output = TypedOutput {
      port: "manifest",
      data_type: "dataset_manifest_reference@v0.2",
      payload: json!({
      "run_id":self.run_id,"manifest_id":id,"episode_count":ids.len(),"sha256":digest}),
    };
    CanonicalPayloads.validate_data_payload(output.data_type, &output.payload)?;
    self.latest = Some(output.clone());
    Ok(output)
  }

  pub fn read(&self) -> Option<&TypedOutput> {
    self.latest.as_ref()
  }
  pub fn health(&self) -> IsolatedHealth {
    IsolatedHealth {
      state: if self.stopped { "unavailable" } else { "ready" },
      reason: self.stopped.then_some("stopped"),
      generation: 1,
      source_time_ns: None,
    }
  }
  pub fn stop(&mut self) -> bool {
    self.stopped = true;
    true
  }
}

pub const HOST: crate::runtime::Binding = crate::runtime::Binding {
  host: crate::runtime::Host::DirectOnly,
  mock_workspace: false,
  observation_output: None,
  command_output: None,
  dispatcher_part: false,
};
