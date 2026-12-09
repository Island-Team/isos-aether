//! Private EOS owner and Dispatcher worker message types.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExternalOutcome {
  Completed,
  Rejected,
  Unknown,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExternalResult {
  pub command_id: String,
  pub outcome: ExternalOutcome,
  pub reason: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ExternalBinding {
  pub node: String,
  pub port: String,
}
