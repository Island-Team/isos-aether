//! Compatibility facade for node-owned direct-call implementations.
use std::{
  collections::{BTreeMap, BTreeSet},
  path::Path,
};
use serde_json::Value;
use crate::ProfileError;
use eos_builtin_nodes::direct::{self, DirectError};
pub use direct::{IsolatedHealth, TypedOutput};

fn profile(error: DirectError) -> ProfileError {
  ProfileError(error.0)
}

/// The caller supplies a trusted run identity and current time.
pub struct IsolatedNode(direct::IsolatedNode);
impl IsolatedNode {
  pub fn start(
    type_id: &str,
    run_id: &str,
    settings: &BTreeMap<String, toml::Value>,
  ) -> Result<Self, ProfileError> {
    direct::IsolatedNode::start(type_id, run_id, settings)
      .map(Self)
      .map_err(profile)
  }
  pub fn input(
    &mut self,
    port: &str,
    payload: &Value,
    now_ns: u64,
  ) -> Result<Vec<TypedOutput>, ProfileError> {
    self.0.input(port, payload, now_ns).map_err(profile)
  }
  pub fn read(&self) -> Option<&TypedOutput> {
    self.0.read()
  }
  pub fn health(&self) -> IsolatedHealth {
    self.0.health()
  }
  pub fn health_at(&self, now_ns: u64) -> IsolatedHealth {
    self.0.health_at(now_ns)
  }
  pub fn stop(&mut self) -> bool {
    self.0.stop()
  }
}

/// EOS owner service adapter; a proof reference comes from the real Stop boundary.
pub trait EmergencyStopService {
  fn request_stop(&mut self, run_id: &str, reason: &str) -> Result<String, ProfileError>;
}
struct StopAdapter<S>(S);
impl<S: EmergencyStopService> eos_builtin_nodes::safety::device::estop::EmergencyStopService
  for StopAdapter<S>
{
  fn request_stop(&mut self, run_id: &str, reason: &str) -> Result<String, DirectError> {
    self
      .0
      .request_stop(run_id, reason)
      .map_err(|error| DirectError(error.0))
  }
}
pub struct IsolatedEstop<S: EmergencyStopService>(
  eos_builtin_nodes::safety::device::estop::IsolatedEstop<StopAdapter<S>>,
);
impl<S: EmergencyStopService> IsolatedEstop<S> {
  pub fn start(run_id: &str, service: S) -> Result<Self, ProfileError> {
    eos_builtin_nodes::safety::device::estop::IsolatedEstop::start(run_id, StopAdapter(service))
      .map(Self)
      .map_err(profile)
  }
  pub fn input(
    &mut self,
    port: &str,
    payload: &Value,
    now_ns: u64,
  ) -> Result<TypedOutput, ProfileError> {
    self.0.input(port, payload, now_ns).map_err(profile)
  }
  pub fn read(&self) -> Option<&TypedOutput> {
    self.0.read()
  }
  pub fn health(&self) -> IsolatedHealth {
    self.0.health()
  }
  pub fn stop(&mut self) -> bool {
    self.0.stop()
  }
}

/// Owner supplies the storage root; graph settings cannot choose paths.
pub struct EpisodeRecorder(eos_builtin_nodes::evidence::episode::recorder::EpisodeRecorder);
impl EpisodeRecorder {
  pub fn start(
    root: &Path,
    run_id: &str,
    episode_id: &str,
    max_bytes: u64,
  ) -> Result<Self, ProfileError> {
    eos_builtin_nodes::evidence::episode::recorder::EpisodeRecorder::start(
      root, run_id, episode_id, max_bytes,
    )
    .map(Self)
    .map_err(profile)
  }
  pub fn input(&mut self, port: &str, payload: &Value) -> Result<Vec<TypedOutput>, ProfileError> {
    self.0.input(port, payload).map_err(profile)
  }
  pub fn health(&self) -> IsolatedHealth {
    self.0.health()
  }
  pub fn stop(&mut self) -> Result<TypedOutput, ProfileError> {
    self.0.stop().map_err(profile)
  }
}

pub struct DatasetManifest(eos_builtin_nodes::dataset::export::manifest::DatasetManifest);
impl DatasetManifest {
  pub fn start(
    root: &Path,
    run_id: &str,
    authorized: BTreeSet<String>,
  ) -> Result<Self, ProfileError> {
    eos_builtin_nodes::dataset::export::manifest::DatasetManifest::start(root, run_id, authorized)
      .map(Self)
      .map_err(profile)
  }
  pub fn input(&mut self, port: &str, payload: &Value) -> Result<TypedOutput, ProfileError> {
    self.0.input(port, payload).map_err(profile)
  }
  pub fn read(&self) -> Option<&TypedOutput> {
    self.0.read()
  }
  pub fn health(&self) -> IsolatedHealth {
    self.0.health()
  }
  pub fn stop(&mut self) -> bool {
    self.0.stop()
  }
}
