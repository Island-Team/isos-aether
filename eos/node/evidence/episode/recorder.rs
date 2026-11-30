//! eos.evidence.episode.recorder@v0.2 declaration.

/// Authoritative graph declaration consumed by the compiled registry.
pub fn declaration() -> serde_json::Value {
  serde_json::json!({
    "capabilities": [],
    "core": "eos",
    "description": "Writes bounded run-fenced physical metadata to an owner-supplied append-only store",
    "group": "episode",
    "id": "eos.evidence.episode.recorder@v0.2",
    "implementation": {
      "kind": "built_in"
    },
    "inputs": [
      {
        "cardinality": "one",
        "data_class": "event",
        "data_type": "evidence_record@v0.2",
        "delivery_mode": "declaration",
        "description": "Isolated evidence_record@v0.2 value",
        "name": "record",
        "required": false,
        "transport": "none"
      }
    ],
    "kind": "software",
    "layer": "evidence",
    "lifecycle": "internal",
    "outputs": [
      {
        "cardinality": "one",
        "data_class": "event",
        "data_type": "gap_record@v0.2",
        "delivery_mode": "declaration",
        "description": "Isolated gap_record@v0.2 value",
        "name": "gap",
        "required": false,
        "transport": "none"
      },
      {
        "cardinality": "one",
        "data_class": "state",
        "data_type": "episode_reference@v0.2",
        "delivery_mode": "declaration",
        "description": "Isolated episode_reference@v0.2 value",
        "name": "episode",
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
  fs::{self, File, OpenOptions},
  io::Write,
  path::{Path, PathBuf},
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// Owner supplies the storage root; graph settings cannot choose filesystem paths.
pub struct EpisodeRecorder {
  run_id: String,
  episode_id: String,
  path: PathBuf,
  file: File,
  max_bytes: u64,
  bytes: u64,
  record_count: u64,
  lost_count: u64,
  seen: BTreeSet<String>,
  stopped: bool,
}

impl EpisodeRecorder {
  pub fn start(
    root: &Path,
    run_id: &str,
    episode_id: &str,
    max_bytes: u64,
  ) -> Result<Self, DirectError> {
    if !valid_identity(run_id, 128)
      || !valid_identity(episode_id, 128)
      || !(128..=16_777_216).contains(&max_bytes)
    {
      return Err(DirectError(
        "invalid episode identity or byte budget".into(),
      ));
    }
    fs::create_dir_all(root)
      .map_err(|error| DirectError(format!("evidence store unavailable: {error}")))?;
    let path = root.join(format!("{episode_id}.jsonl"));
    let file = OpenOptions::new()
      .write(true)
      .create_new(true)
      .open(&path)
      .map_err(|error| DirectError(format!("episode unavailable: {error}")))?;
    Ok(Self {
      run_id: run_id.into(),
      episode_id: episode_id.into(),
      path,
      file,
      max_bytes,
      bytes: 0,
      record_count: 0,
      lost_count: 0,
      seen: BTreeSet::new(),
      stopped: false,
    })
  }

  pub fn input(&mut self, port: &str, payload: &Value) -> Result<Vec<TypedOutput>, DirectError> {
    if self.stopped || port != "record" {
      return Err(DirectError("record input closed or undeclared".into()));
    }
    CanonicalPayloads.validate_data_payload("evidence_record@v0.2", payload)?;
    if payload["run_id"] != self.run_id {
      return Err(DirectError("record run fence mismatch".into()));
    }
    let id = payload["record_id"]
      .as_str()
      .ok_or_else(|| DirectError("record ID missing".into()))?;
    if !valid_identity(id, 128) || self.seen.contains(id) {
      return Err(DirectError("invalid or duplicate record ID".into()));
    }
    if payload["source_ref"]
      .as_str()
      .is_none_or(|value| !valid_identity(value, 128))
    {
      return Err(DirectError("invalid evidence source reference".into()));
    }
    let mut line = serde_json::to_vec(payload)
      .map_err(|error| DirectError(format!("record encoding failed: {error}")))?;
    line.push(b'\n');
    if self.bytes.saturating_add(line.len() as u64) > self.max_bytes {
      self.lost_count += 1;
      return Ok(vec![self.gap("byte_budget")]);
    }
    if let Err(error) = self
      .file
      .write_all(&line)
      .and_then(|_| self.file.sync_data())
    {
      self.lost_count += 1;
      return Err(DirectError(format!(
        "evidence write failed; gap count {}: {error}",
        self.lost_count
      )));
    }
    self.bytes += line.len() as u64;
    self.record_count += 1;
    self.seen.insert(id.into());
    Ok(Vec::new())
  }

  fn gap(&self, reason: &'static str) -> TypedOutput {
    TypedOutput {
      port: "gap",
      data_type: "gap_record@v0.2",
      payload: json!({
      "run_id":self.run_id,"episode_id":self.episode_id,"lost_count":self.lost_count,"reason":reason}),
    }
  }

  pub fn health(&self) -> IsolatedHealth {
    IsolatedHealth {
      state: if self.stopped {
        "unavailable"
      } else if self.lost_count > 0 {
        "degraded"
      } else {
        "ready"
      },
      reason: if self.stopped {
        Some("stopped")
      } else if self.lost_count > 0 {
        Some("evidence_gap")
      } else {
        None
      },
      generation: 1,
      source_time_ns: None,
    }
  }

  pub fn stop(&mut self) -> Result<TypedOutput, DirectError> {
    if self.stopped {
      return Err(DirectError("episode already stopped".into()));
    }
    self
      .file
      .sync_all()
      .map_err(|error| DirectError(format!("episode flush uncertain: {error}")))?;
    self.stopped = true;
    let bytes = fs::read(&self.path)
      .map_err(|error| DirectError(format!("episode digest unavailable: {error}")))?;
    let digest = format!("{:x}", Sha256::digest(&bytes));
    let output = TypedOutput {
      port: "episode",
      data_type: "episode_reference@v0.2",
      payload: json!({
      "run_id":self.run_id,"episode_id":self.episode_id,"record_count":self.record_count,"sha256":digest}),
    };
    CanonicalPayloads.validate_data_payload(output.data_type, &output.payload)?;
    Ok(output)
  }
}

pub const HOST: crate::runtime::Binding = crate::runtime::Binding {
  host: crate::runtime::Host::DirectOnly,
  mock_workspace: false,
  observation_output: None,
  command_output: None,
  dispatcher_part: false,
};
