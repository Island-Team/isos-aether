//! Schema-backed strict owner metadata. Route authorization remains with the owning service.
use crate::contract::{
  CONTRACT_DIGEST, MEMORY, OWNER_PEER_SESSION_VERSION, PEER_SESSION_VERSION, SCHEMAS_JSON,
  SESSION_VERSION,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::LazyLock;
use std::io;

static SCHEMAS: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(SCHEMAS_JSON).unwrap());
static VALIDATORS: LazyLock<BTreeMap<String, jsonschema::Validator>> = LazyLock::new(|| {
  SCHEMAS
    .as_object()
    .unwrap()
    .iter()
    .map(|(name, schema)| {
      (
        name.clone(),
        jsonschema::validator_for(schema).expect("generated transport schema"),
      )
    })
    .collect()
});

/// Rejects schema mismatches, non-integer JSON encodings for integer fields, and digest mismatch.
pub fn validate(name: &str, value: &Value) -> io::Result<()> {
  let validator = VALIDATORS
    .get(name)
    .ok_or_else(|| invalid("unknown transport schema"))?;
  if !validator.is_valid(value) || !strict_integers(&SCHEMAS[name], value) {
    return Err(invalid("invalid transport message"));
  }
  if matches!(
    name,
    "hello"
      | "hello_ack"
      | "hello_session"
      | "hello_ack_session"
      | "owner_hello"
      | "owner_hello_ack"
  ) {
    if value["contract_digest"] != CONTRACT_DIGEST {
      return Err(invalid("transport contract digest mismatch"));
    }
    if matches!(name, "hello" | "hello_session" | "owner_hello")
      && value["core"] == value["receiver"]
    {
      return Err(invalid("transport peer identity mismatch"));
    }
  }
  Ok(())
}
fn strict_integers(schema: &Value, value: &Value) -> bool {
  if schema["type"] == "integer" && !(value.is_i64() || value.is_u64()) {
    return false;
  }
  if let (Some(properties), Some(object)) = (schema["properties"].as_object(), value.as_object()) {
    for (name, property) in properties {
      if let Some(value) = object.get(name) {
        if !strict_integers(property, value) {
          return false;
        }
      }
    }
  }
  true
}
pub fn hello(core: &str, receiver: &str, run_id: &str, revision: &str) -> Value {
  json!({"schema_version":SESSION_VERSION,"contract_digest":CONTRACT_DIGEST,"core":core,"receiver":receiver,"run_id":run_id,"revision":revision})
}
pub fn hello_ack(core: &str, run_id: &str, revision: &str) -> Value {
  json!({"schema_version":SESSION_VERSION,"contract_digest":CONTRACT_DIGEST,"core":core,"run_id":run_id,"revision":revision,"memory":MEMORY})
}
/// A generic, session-fenced owner event peer handshake. The receiver still
/// checks the configured role and exact source/target lifecycle identities.
pub fn owner_hello(
  core: &str,
  receiver: &str,
  run_id: &str,
  revision: &str,
  peer: &PeerPair,
) -> Value {
  peer.attach_owner(hello(core, receiver, run_id, revision))
}

pub fn owner_hello_ack(core: &str, run_id: &str, revision: &str, peer: &PeerPair) -> Value {
  peer.attach_owner(hello_ack(core, run_id, revision))
}

/// Validated generic owner connection metadata. A receiving owner compares
/// the declared peer and run to its manager-provisioned graph before sending
/// the acknowledgement. Route authorization remains with the receiver.
pub struct OwnerEventSession {
  source: String,
  receiver: String,
  run_id: String,
  revision: String,
  peer: PeerPair,
}

impl OwnerEventSession {
  pub fn from_hello(frame: &crate::bridge::Frame, receiver: &str) -> io::Result<Self> {
    use crate::bridge::Kind;
    let metadata: Value = serde_json::from_slice(&frame.metadata)?;
    validate("owner_hello", &metadata)?;
    if frame.kind != Kind::Hello
      || frame.sequence != 0
      || !frame.payload.as_bytes().is_empty()
      || metadata["receiver"] != receiver
    {
      return Err(invalid("owner event hello mismatch"));
    }
    let peer =
      PeerPair::read("hello", &metadata)?.ok_or_else(|| invalid("owner peer sessions required"))?;
    Ok(Self {
      source: metadata["core"].as_str().unwrap_or_default().into(),
      receiver: receiver.into(),
      run_id: metadata["run_id"].as_str().unwrap_or_default().into(),
      revision: metadata["revision"].as_str().unwrap_or_default().into(),
      peer,
    })
  }

  pub fn source(&self) -> &str {
    &self.source
  }
  pub fn run_id(&self) -> &str {
    &self.run_id
  }
  pub fn revision(&self) -> &str {
    &self.revision
  }
  pub fn peer(&self) -> &PeerPair {
    &self.peer
  }

  pub fn hello_ack(&self) -> io::Result<crate::bridge::Frame> {
    use crate::bridge::{Frame, Kind, Payload};
    Ok(Frame {
      kind: Kind::Ack,
      sequence: 0,
      metadata: serde_json::to_vec(&owner_hello_ack(
        &self.receiver,
        &self.run_id,
        &self.revision,
        &self.peer.reverse(),
      ))?,
      payload: Payload::Inline(Vec::new()),
    })
  }

  pub fn validate_event(
    &self,
    frame: &crate::bridge::Frame,
    expected_sequence: u64,
  ) -> io::Result<Value> {
    let metadata: Value = serde_json::from_slice(&frame.metadata)?;
    validate("data", &metadata)?;
    if frame.kind != crate::bridge::Kind::Data
      || frame.sequence != expected_sequence
      || metadata["run_id"] != self.run_id
      || metadata["revision"] != self.revision
    {
      return Err(invalid("owner event frame mismatch"));
    }
    let event: Value = serde_json::from_slice(frame.payload.as_bytes())?;
    validate("owner_event", &event)?;
    if event["core"] != self.receiver
      || event["run_id"] != self.run_id
      || event["revision"] != self.revision
      || event["source_node"]
        .as_str()
        .and_then(|node| node.split('/').next())
        != Some(self.source.as_str())
      || event["node"]
        .as_str()
        .and_then(|node| node.split('/').next())
        != Some(self.receiver.as_str())
    {
      return Err(invalid("owner event peer identity mismatch"));
    }
    Ok(event)
  }

  pub fn reply(
    &self,
    sequence: u64,
    status: u16,
    response: &Value,
  ) -> io::Result<crate::bridge::Frame> {
    use crate::bridge::{Frame, Kind, Payload};
    let metadata = json!({"status":status});
    validate("reply", &metadata)?;
    Ok(Frame {
      kind: Kind::Ack,
      sequence,
      metadata: serde_json::to_vec(&metadata)?,
      payload: Payload::Inline(serde_json::to_vec(response)?),
    })
  }
}

/// A reusable client for generic owner events. The caller owns its graph
/// routes and publication sequence, and retains the same event on a retry.
pub struct OwnerEventClient {
  channel: crate::bridge::Channel,
  source: String,
  receiver: String,
  run_id: String,
  revision: String,
}

impl OwnerEventClient {
  pub fn connect(
    path: &std::path::Path,
    source: &str,
    receiver: &str,
    run_id: &str,
    revision: &str,
    pair: &PeerPair,
  ) -> io::Result<Self> {
    let hello = owner_hello(source, receiver, run_id, revision, pair);
    validate("owner_hello", &hello)?;
    let channel = crate::bridge::Channel::connect(
      path,
      &serde_json::to_vec(&hello)?,
      crate::contract::EOS_REPLY_LIMIT.max(crate::contract::EI_REPLY_LIMIT),
      std::time::Duration::from_secs(crate::contract::FRAME_TIMEOUT_SECONDS),
    )?;
    let ack: Value = serde_json::from_slice(channel.hello_metadata())?;
    validate("owner_hello_ack", &ack)?;
    if ack != owner_hello_ack(receiver, run_id, revision, &pair.reverse()) {
      return Err(invalid("owner peer acknowledgement mismatch"));
    }
    Ok(Self {
      channel,
      source: source.into(),
      receiver: receiver.into(),
      run_id: run_id.into(),
      revision: revision.into(),
    })
  }

  pub fn control(&self) -> io::Result<std::os::unix::net::UnixStream> {
    self.channel.control()
  }

  pub fn send(&mut self, event: &Value) -> io::Result<Value> {
    validate("owner_event", event)
      .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    if event["core"] != self.receiver
      || event["run_id"] != self.run_id
      || event["revision"] != self.revision
      || event["source_node"]
        .as_str()
        .and_then(|node| node.split('/').next())
        != Some(self.source.as_str())
      || event["node"]
        .as_str()
        .and_then(|node| node.split('/').next())
        != Some(self.receiver.as_str())
    {
      return Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        "owner event peer identity mismatch",
      ));
    }
    let bytes = serde_json::to_vec(event)?;
    if bytes.len() > crate::contract::INPUT_LIMIT {
      return Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        "owner event exceeds input contract",
      ));
    }
    let metadata = serde_json::to_vec(&json!({"run_id":self.run_id,"revision":self.revision}))?;
    let reply = self
      .channel
      .request(&metadata, &bytes, Some(crate::contract::SHM_THRESHOLD))?;
    let metadata: Value = serde_json::from_slice(&reply.metadata)?;
    validate("reply", &metadata)?;
    let response: Value = serde_json::from_slice(reply.payload.as_bytes())?;
    if metadata != json!({"status":200}) {
      if let Some(error) = response["error"].as_str() {
        return Err(io::Error::new(
          io::ErrorKind::PermissionDenied,
          error.to_owned(),
        ));
      }
      return Err(invalid("malformed owner event rejection"));
    }
    if response["ok"] != true
      || response
        .get("run_id")
        .is_some_and(|run| run != &self.run_id)
      || response
        .get("revision")
        .is_some_and(|revision| revision != &self.revision)
    {
      return Err(invalid("owner event was not accepted"));
    }
    Ok(response)
  }
}

/// The ordered source and target lifecycle identities of a bridge peer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeerPair {
  source: crate::identity::Id,
  target: crate::identity::Id,
}

impl PeerPair {
  pub fn new(source: &str, target: &str) -> io::Result<Self> {
    let parse =
      |s| crate::identity::Id::parse(s).map_err(|_| invalid("invalid bridge peer session"));
    if source == target {
      return Err(invalid("bridge peer sessions must be distinct"));
    }
    Ok(Self {
      source: parse(source)?,
      target: parse(target)?,
    })
  }

  pub fn read(name: &str, metadata: &Value) -> io::Result<Option<Self>> {
    let schema = match (name, metadata["schema_version"].as_u64()) {
      ("hello", Some(version)) if version == OWNER_PEER_SESSION_VERSION as u64 => "owner_hello",
      ("hello_ack", Some(version)) if version == OWNER_PEER_SESSION_VERSION as u64 => {
        "owner_hello_ack"
      }
      ("hello", Some(version)) if version == PEER_SESSION_VERSION as u64 => "hello_session",
      ("hello_ack", Some(version)) if version == PEER_SESSION_VERSION as u64 => "hello_ack_session",
      (name, _) => name,
    };
    validate(schema, metadata)?;
    match (
      metadata.get("source_session_id"),
      metadata.get("target_session_id"),
    ) {
      (None, None) => Ok(None),
      (Some(Value::String(source)), Some(Value::String(target))) => {
        Self::new(source, target).map(Some)
      }
      _ => Err(invalid("incomplete bridge peer sessions")),
    }
  }

  pub fn reverse(&self) -> Self {
    Self {
      source: self.target.clone(),
      target: self.source.clone(),
    }
  }

  /// Use the generic owner role schema instead of the legacy EI/EOS schema.
  pub fn attach_owner(&self, metadata: Value) -> Value {
    let mut metadata = self.attach(metadata);
    metadata["schema_version"] = json!(OWNER_PEER_SESSION_VERSION);
    metadata
  }

  pub fn attach(&self, mut metadata: Value) -> Value {
    metadata["schema_version"] = json!(PEER_SESSION_VERSION);
    metadata["source_session_id"] = json!(self.source.as_str());
    metadata["target_session_id"] = json!(self.target.as_str());
    metadata
  }
}

fn invalid(message: &str) -> io::Error {
  io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn peer_pair_reverses_for_ack_and_preserves_legacy_handshake() {
    let run = "bridge-test";
    let revision = "a".repeat(64);
    let pair = PeerPair::new(
      "id1_11111111111111111111111111111111",
      "id1_22222222222222222222222222222222",
    )
    .unwrap();
    let legacy = hello("ei", "eos", run, &revision);
    assert_eq!(PeerPair::read("hello", &legacy).unwrap(), None);
    let mut current = pair.attach(legacy);
    assert_eq!(
      PeerPair::read("hello", &current).unwrap(),
      Some(pair.clone())
    );
    current.as_object_mut().unwrap().remove("target_session_id");
    assert!(PeerPair::read("hello", &current).is_err());
    let reversed = pair.reverse();
    assert_eq!(
      PeerPair::read(
        "hello_ack",
        &reversed.attach(hello_ack("eos", run, &revision))
      )
      .unwrap(),
      Some(reversed)
    );
  }

  #[test]
  fn shared_golden_messages() {
    for (source, expected) in [
      (
        include_str!("../../../contract/foundation/transport/fixtures/valid.json"),
        true,
      ),
      (
        include_str!("../../../contract/foundation/transport/fixtures/invalid.json"),
        false,
      ),
    ] {
      let source = source.replace("$CONTRACT_DIGEST", CONTRACT_DIGEST);
      let cases: Value = serde_json::from_str(&source).unwrap();
      for case in cases.as_array().unwrap() {
        assert_eq!(
          validate(case["schema"].as_str().unwrap(), &case["message"]).is_ok(),
          expected,
          "{}",
          case["id"]
        );
      }
    }
  }
}
