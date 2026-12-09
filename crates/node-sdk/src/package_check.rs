//! The one-shot package configuration checker wire protocol and author helper.

use crate::{Result, SdkError};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{Read, Write};

pub const PROTOCOL: &str = "isos.package-check@v1";
pub const PROTOCOL_WITH_INPUTS: &str = "isos.package-check@v2";
pub const MAX_REQUEST: usize = 1_048_576;
pub const MAX_REPLY: usize = 8192;
pub const MAX_INPUTS: usize = 16;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
  pub id: String,
  pub version: String,
  #[serde(
    default,
    deserialize_with = "present",
    skip_serializing_if = "Option::is_none"
  )]
  pub uuid: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
  Draft,
  Selection,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
  pub protocol: String,
  pub package: Pin,
  pub scope: Scope,
  pub services: Vec<String>,
  pub config: Value,
  #[serde(
    default,
    deserialize_with = "present",
    skip_serializing_if = "Option::is_none"
  )]
  pub inputs: Option<BTreeMap<String, InputFile>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InputFile {
  pub path: String,
  pub sha256: String,
}

// A protocol field may be absent but cannot explicitly contain null.
fn present<'de, D, T>(deserializer: D) -> std::result::Result<Option<T>, D::Error>
where
  D: Deserializer<'de>,
  T: Deserialize<'de>,
{
  T::deserialize(deserializer).map(Some)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
  Ok,
  Error,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Reply {
  pub status: Status,
  pub message: String,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub path: Option<String>,
}

pub fn encode_request(
  id: &str,
  version: &str,
  selected: Option<&[String]>,
  config: &Value,
) -> Result<Vec<u8>> {
  encode(&request_value(PROTOCOL, id, version, selected, config))
}

/// Encode a version 2 check, including an empty input map when no files apply.
pub fn encode_request_with_inputs(
  id: &str,
  version: &str,
  uuid: Option<&str>,
  selected: Option<&[String]>,
  config: &Value,
  inputs: &BTreeMap<String, InputFile>,
) -> Result<Vec<u8>> {
  validate_input_metadata(uuid, inputs)?;
  let mut request = request_value(PROTOCOL_WITH_INPUTS, id, version, selected, config);
  if let Some(uuid) = uuid {
    request["package"]["uuid"] = Value::String(uuid.into());
  }
  request["inputs"] = serde_json::to_value(inputs)?;
  encode(&request)
}

fn request_value(
  protocol: &str,
  id: &str,
  version: &str,
  selected: Option<&[String]>,
  config: &Value,
) -> Value {
  serde_json::json!({
    "protocol": protocol,
    "package": {"id": id, "version": version},
    "scope": if selected.is_some() { Scope::Selection } else { Scope::Draft },
    "services": selected.unwrap_or_default(),
    "config": config,
  })
}

fn encode(request: &Value) -> Result<Vec<u8>> {
  let bytes = serde_json::to_vec(request)?;
  bounded(&bytes, MAX_REQUEST, "request")?;
  Ok(bytes)
}

pub fn valid_input_id(id: &str) -> bool {
  !id.is_empty()
    && id.len() <= 64
    && id
      .bytes()
      .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_'))
}

fn lowercase_hex(byte: u8) -> bool {
  byte.is_ascii_digit() || matches!(byte, b'a'..=b'f')
}

fn valid_uuid(uuid: &str) -> bool {
  let bytes = uuid.as_bytes();
  bytes.len() == 36
    && bytes[14] == b'4'
    && matches!(bytes[19], b'8' | b'9' | b'a' | b'b')
    && bytes.iter().copied().enumerate().all(|(index, byte)| {
      if matches!(index, 8 | 13 | 18 | 23) {
        byte == b'-'
      } else {
        lowercase_hex(byte)
      }
    })
}

fn validate_input_metadata(uuid: Option<&str>, inputs: &BTreeMap<String, InputFile>) -> Result<()> {
  if uuid.is_some_and(|uuid| !valid_uuid(uuid))
    || inputs.len() > MAX_INPUTS
    || inputs.iter().any(|(id, file)| {
      !valid_input_id(id)
        || file.path.strip_prefix("/inputs/") != Some(id.as_str())
        || file.sha256.len() != 64
        || !file.sha256.bytes().all(lowercase_hex)
    })
  {
    return Err(SdkError("invalid package checker input metadata".into()));
  }
  Ok(())
}

fn bounded(bytes: &[u8], limit: usize, kind: &str) -> Result<()> {
  if bytes.len() > limit {
    return Err(SdkError(format!("package checker {kind} is too large")));
  }
  Ok(())
}

fn validate_reply(reply: &Reply, config: &Value) -> Result<()> {
  if reply.message.trim().is_empty()
    || reply.message.len() > 2048
    || reply.message.chars().any(char::is_control)
  {
    return Err(SdkError("invalid package checker message".into()));
  }
  if reply.path.as_ref().is_some_and(|path| {
    !path.starts_with('/') || path.len() > 1024 || config.pointer(path).is_none()
  }) {
    return Err(SdkError(
      "package checker result points outside the submitted configuration".into(),
    ));
  }
  Ok(())
}

pub fn decode_reply(bytes: &[u8], config: &Value) -> Result<Reply> {
  bounded(bytes, MAX_REPLY, "result")?;
  let reply = serde_json::from_slice(bytes)?;
  validate_reply(&reply, config)?;
  Ok(reply)
}

/// Read one request and write one result. An application rejection is a
/// successful exchange whose reply status is `Error`.
pub fn serve(
  input: impl Read,
  mut output: impl Write,
  check: impl FnOnce(&Request) -> Result<Reply>,
) -> Result<()> {
  let mut bytes = Vec::new();
  input
    .take((MAX_REQUEST + 1) as u64)
    .read_to_end(&mut bytes)?;
  bounded(&bytes, MAX_REQUEST, "request")?;
  let request: Request = serde_json::from_slice(&bytes)?;
  if !request.config.is_object() || (request.scope == Scope::Draft && !request.services.is_empty())
  {
    return Err(SdkError("invalid package checker request".into()));
  }
  match (request.protocol.as_str(), &request.inputs) {
    (PROTOCOL, None) if request.package.uuid.is_none() => (),
    (PROTOCOL_WITH_INPUTS, Some(inputs)) => {
      validate_input_metadata(request.package.uuid.as_deref(), inputs)?;
    }
    _ => {
      return Err(SdkError(
        "invalid package checker request protocol fields".into(),
      ));
    }
  }
  let reply = check(&request)?;
  validate_reply(&reply, &request.config)?;
  let result = serde_json::to_vec(&reply)?;
  bounded(&result, MAX_REPLY, "result")?;
  output.write_all(&result)?;
  output.flush()?;
  Ok(())
}

/// Run a single check on the process's standard input and output.
pub fn serve_stdio(check: impl FnOnce(&Request) -> Result<Reply>) -> Result<()> {
  serve(std::io::stdin().lock(), std::io::stdout().lock(), check)
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  #[test]
  fn author_helper_and_manager_exchange_one_versioned_result() {
    let config = json!({"width":1000});
    let request =
      encode_request("vendor/camera", "1.2.3", Some(&["camera".into()]), &config).unwrap();
    let mut response = Vec::new();
    serve(request.as_slice(), &mut response, |request| {
      assert_eq!(request.scope, Scope::Selection);
      assert_eq!(request.services, ["camera"]);
      assert_eq!(request.package.id, "vendor/camera");
      assert!(request.package.uuid.is_none());
      assert_eq!(request.config["width"], 1000);
      assert!(request.inputs.is_none());
      Ok(Reply {
        status: Status::Error,
        message: "Unsupported width".into(),
        path: Some("/width".into()),
      })
    })
    .unwrap();
    assert_eq!(
      decode_reply(&response, &config).unwrap().status,
      Status::Error
    );
    assert!(decode_reply(&response, &json!({})).is_err());
  }

  #[test]
  fn input_protocol_delivers_file_descriptors_and_accepts_no_active_inputs() {
    let config = json!({"width":1280});
    let uuid = "737f2205-e5d0-4273-a818-69a30a7d5613";
    let inputs = BTreeMap::from([(
      "camera_profile".into(),
      InputFile {
        path: "/inputs/camera_profile".into(),
        sha256: "23".repeat(32),
      },
    )]);
    for (uuid, inputs) in [(Some(uuid), inputs), (None, BTreeMap::new())] {
      let request =
        encode_request_with_inputs("vendor/camera", "1.2.3", uuid, None, &config, &inputs).unwrap();
      let mut response = Vec::new();
      serve(request.as_slice(), &mut response, |request| {
        assert_eq!(request.protocol, PROTOCOL_WITH_INPUTS);
        assert_eq!(request.scope, Scope::Draft);
        assert_eq!(request.package.uuid.as_deref(), uuid);
        assert_eq!(request.inputs.as_ref(), Some(&inputs));
        Ok(Reply {
          status: Status::Ok,
          message: "Camera profile accepted".into(),
          path: None,
        })
      })
      .unwrap();
      assert_eq!(decode_reply(&response, &config).unwrap().status, Status::Ok);
    }
  }

  #[test]
  fn input_protocol_rejects_mixed_versions_and_malformed_input_metadata() {
    let mut bad_v1_requests = Vec::new();
    let v1 = request_value(PROTOCOL, "vendor/camera", "1.2.3", None, &json!({}));
    for inputs in [json!(null), json!({})] {
      let mut request = v1.clone();
      request["inputs"] = inputs;
      bad_v1_requests.push(request);
    }
    for uuid in [json!(null), json!("737f2205-e5d0-4273-a818-69a30a7d5613")] {
      let mut request = v1.clone();
      request["package"]["uuid"] = uuid;
      bad_v1_requests.push(request);
    }
    let v2 = request_value(
      PROTOCOL_WITH_INPUTS,
      "vendor/camera",
      "1.2.3",
      None,
      &json!({}),
    );
    let mut bad_requests = bad_v1_requests;
    bad_requests.push(v2.clone());
    for inputs in [
      json!(null),
      json!({"config":{"path":"/etc/passwd","sha256":"00".repeat(32)}}),
      json!({"../config":{"path":"/inputs/../config","sha256":"00".repeat(32)}}),
      json!({"config":{"path":"/inputs/config","sha256":"AA".repeat(32)}}),
      json!({"config":{"path":"/inputs/config","sha256":"ABC"}}),
    ] {
      let mut request = v2.clone();
      request["inputs"] = inputs;
      bad_requests.push(request);
    }
    for request in bad_requests {
      let encoded = serde_json::to_vec(&request).unwrap();
      assert!(
        serve(encoded.as_slice(), Vec::new(), |_| panic!(
          "invalid request reached checker"
        ))
        .is_err(),
        "accepted {request}"
      );
    }
    assert!(encode_request_with_inputs(
      "vendor/camera",
      "1.2.3",
      Some("invalid"),
      None,
      &json!({}),
      &BTreeMap::new()
    )
    .is_err());
    let excessive_inputs = (0..=MAX_INPUTS)
      .map(|index| {
        (
          index.to_string(),
          InputFile {
            path: format!("/inputs/{index}"),
            sha256: "00".repeat(32),
          },
        )
      })
      .collect();
    assert!(encode_request_with_inputs(
      "vendor/camera",
      "1.2.3",
      None,
      None,
      &json!({}),
      &excessive_inputs
    )
    .is_err());
  }

  #[test]
  fn helper_rejects_invalid_request_before_invoking_author_code() {
    let mut output = Vec::new();
    let request = vec![b' '; MAX_REQUEST + 1];
    assert!(serve(request.as_slice(), &mut output, |_| panic!(
      "invalid request reached checker"
    ))
    .is_err());
    assert!(output.is_empty());
  }
}
