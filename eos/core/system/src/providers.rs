//! Owner-private, bounded JSON transport. Capability payloads belong to nodes.
use std::{
  collections::BTreeMap,
  io::Read,
  os::unix::fs::OpenOptionsExt,
  time::{Duration, Instant},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const MAX_BYTES: usize = 1024 * 1024;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Provider {
  pub transport: String,
  pub endpoint: String,
  pub capabilities: Vec<String>,
  #[serde(default)]
  pub bearer_token_env: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Configuration {
  providers: BTreeMap<String, Provider>,
}

impl Provider {
  pub fn validate(&self, capability: &str) -> Result<(), String> {
    if self.transport != "http" {
      return Err("provider_transport_unsupported".into());
    }
    let url = reqwest::Url::parse(&self.endpoint).map_err(|_| "provider_endpoint_invalid")?;
    if !matches!(url.scheme(), "http" | "https")
      || url.host_str().is_none()
      || !url.username().is_empty()
      || url.password().is_some()
      || url.fragment().is_some()
      || self.endpoint.len() > 4096
    {
      return Err("provider_endpoint_invalid".into());
    }
    if !self.capabilities.iter().any(|value| value == capability) {
      return Err("provider_capability_mismatch".into());
    }
    if let Some(name) = &self.bearer_token_env {
      if name.is_empty()
        || name.len() > 128
        || !name
          .bytes()
          .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        || std::env::var(name).map_or(true, |value| value.is_empty())
      {
        return Err("provider_credentials_unavailable".into());
      }
    }
    Ok(())
  }
}

/// Read only the owner-configured path; a graph cannot supply transport authority.
pub fn configured(id: &str, capability: &str) -> Result<Provider, String> {
  let path = std::path::PathBuf::from(
    std::env::var_os("EOS_PROVIDERS_CONFIG").ok_or("provider_configuration_missing")?,
  );
  let config = read_configuration(&path)?;
  let provider = config
    .providers
    .get(id)
    .ok_or("provider_not_configured")?
    .clone();
  provider.validate(capability)?;
  Ok(provider)
}

fn read_configuration(path: &std::path::Path) -> Result<Configuration, String> {
  if !path.is_absolute() {
    return Err("provider_configuration_path_invalid".into());
  }
  let file = std::fs::OpenOptions::new()
    .read(true)
    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
    .open(path)
    .map_err(|_| "provider_configuration_unavailable")?;
  let metadata = file
    .metadata()
    .map_err(|_| "provider_configuration_unavailable")?;
  if !metadata.is_file() || metadata.len() > MAX_BYTES as u64 {
    return Err("provider_configuration_invalid_file".into());
  }
  let mut bytes = Vec::new();
  file
    .take(MAX_BYTES as u64 + 1)
    .read_to_end(&mut bytes)
    .map_err(|_| "provider_configuration_unavailable")?;
  if bytes.len() > MAX_BYTES {
    return Err("provider_configuration_too_large".into());
  }
  serde_json::from_slice(&bytes).map_err(|_| "provider_configuration_invalid".into())
}

pub struct Client {
  config: Provider,
  client: reqwest::blocking::Client,
  deadline: Option<Instant>,
  timeout: Duration,
}
impl Client {
  pub fn new(config: Provider, capability: &str, timeout_ms: u64) -> Result<Self, String> {
    config.validate(capability)?;
    if !(1..=1000).contains(&timeout_ms) {
      return Err("provider_deadline_invalid".into());
    }
    let client = reqwest::blocking::Client::builder()
      .timeout(Duration::from_millis(timeout_ms))
      .connect_timeout(Duration::from_millis(timeout_ms))
      .redirect(reqwest::redirect::Policy::none())
      .no_proxy()
      .build()
      .map_err(|_| "provider_client_failed")?;
    Ok(Self {
      config,
      client,
      deadline: None,
      timeout: Duration::from_millis(timeout_ms),
    })
  }
  pub fn set_deadline(&mut self, deadline: Instant) {
    self.deadline = Some(deadline);
  }
  pub fn call(&mut self, capability: &str, request: &Value) -> Result<Value, String> {
    if !self
      .config
      .capabilities
      .iter()
      .any(|value| value == capability)
    {
      return Err("provider_capability_mismatch".into());
    }
    let body = serde_json::to_vec(request).map_err(|_| "provider_request_invalid")?;
    if body.len() > MAX_BYTES {
      return Err("provider_request_too_large".into());
    }
    let mut call = self.client.post(&self.config.endpoint);
    if let Some(deadline) = self.deadline {
      let remaining = deadline
        .checked_duration_since(Instant::now())
        .ok_or("provider_deadline_expired")?;
      call = call.timeout(remaining.min(self.timeout));
    }
    let mut call = call
      .header(reqwest::header::CONTENT_TYPE, "application/json")
      .body(body);
    if let Some(name) = &self.config.bearer_token_env {
      let token = std::env::var(name).map_err(|_| "provider_credentials_unavailable")?;
      call = call.bearer_auth(token);
    }
    let response = call.send().map_err(|_| "provider_call_failed")?;
    if !response.status().is_success() {
      return Err("provider_status_failed".into());
    }
    if response
      .content_length()
      .is_some_and(|length| length > MAX_BYTES as u64)
    {
      return Err("provider_response_too_large".into());
    }
    let mut bytes = Vec::new();
    response
      .take(MAX_BYTES as u64 + 1)
      .read_to_end(&mut bytes)
      .map_err(|_| "provider_response_failed")?;
    if bytes.len() > MAX_BYTES {
      return Err("provider_response_too_large".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "provider_response_invalid".into())
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::{io::Write, net::TcpListener, thread};

  fn server(status: &str, body: &str, delay: u64) -> (Provider, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}/call", listener.local_addr().unwrap());
    let response = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{body}", body.len());
    let handle = thread::spawn(move || {
      let (mut stream, _) = listener.accept().unwrap();
      stream
        .set_read_timeout(Some(Duration::from_secs(1)))
        .unwrap();
      let mut buffer = [0; 4096];
      let _ = stream.read(&mut buffer);
      thread::sleep(Duration::from_millis(delay));
      let _ = stream.write_all(response.as_bytes());
    });
    (
      Provider {
        transport: "http".into(),
        endpoint,
        capabilities: vec!["audio.asr".into()],
        bearer_token_env: None,
      },
      handle,
    )
  }
  #[test]
  fn bounded_transport_handles_success_failure_and_timeout() {
    let (provider, server) = server("200 OK", r#"{"text":"hello"}"#, 0);
    let mut client = Client::new(provider, "audio.asr", 1000).unwrap();
    assert_eq!(
      client
        .call("audio.asr", &serde_json::json!({"audio":"sample"}))
        .unwrap()["text"],
      "hello"
    );
    server.join().unwrap();
    let (provider, server) = self::server("500 Error", "private endpoint failure", 0);
    let mut client = Client::new(provider, "audio.asr", 1000).unwrap();
    assert_eq!(
      client.call("audio.asr", &Value::Null).unwrap_err(),
      "provider_status_failed"
    );
    server.join().unwrap();
    let (provider, server) = self::server("200 OK", "{}", 150);
    let mut client = Client::new(provider, "audio.asr", 30).unwrap();
    let start = Instant::now();
    assert!(client.call("audio.asr", &Value::Null).is_err());
    assert!(start.elapsed() < Duration::from_millis(140));
    server.join().unwrap();
  }
  #[test]
  fn transport_rejects_redirects_oversize_and_invalid_json() {
    for (status, body, expected) in [
      ("302 Found", "{}", "provider_status_failed"),
      ("200 OK", "invalid", "provider_response_invalid"),
    ] {
      let (provider, server) = server(status, body, 0);
      let mut client = Client::new(provider, "audio.asr", 1000).unwrap();
      assert_eq!(
        client.call("audio.asr", &Value::Null).unwrap_err(),
        expected
      );
      server.join().unwrap();
    }
    let (provider, server) = server("200 OK", &"x".repeat(MAX_BYTES + 1), 0);
    let mut client = Client::new(provider, "audio.asr", 1000).unwrap();
    assert_eq!(
      client.call("audio.asr", &Value::Null).unwrap_err(),
      "provider_response_too_large"
    );
    server.join().unwrap();
  }
  #[test]
  fn transport_rejects_unsupported_authority_and_capability() {
    let mut provider = Provider {
      transport: "grpc".into(),
      endpoint: "unix:/tmp/provider".into(),
      capabilities: vec!["audio.asr".into()],
      bearer_token_env: None,
    };
    assert_eq!(
      provider.validate("audio.asr").unwrap_err(),
      "provider_transport_unsupported"
    );
    provider.transport = "http".into();
    provider.endpoint = "http://user:secret@localhost/call".into();
    assert_eq!(
      provider.validate("audio.asr").unwrap_err(),
      "provider_endpoint_invalid"
    );
    provider.endpoint = "https://localhost/call".into();
    assert_eq!(
      provider.validate("vision.objects").unwrap_err(),
      "provider_capability_mismatch"
    );
  }
  #[test]
  fn configuration_rejects_symlinks_directories_and_fifos_without_blocking() {
    let directory = tempfile::tempdir().unwrap();
    let regular = directory.path().join("providers.json");
    std::fs::write(&regular, br#"{"providers":{}}"#).unwrap();
    assert!(read_configuration(&regular).is_ok());
    assert!(read_configuration(directory.path()).is_err());
    let link = directory.path().join("link");
    std::os::unix::fs::symlink(&regular, &link).unwrap();
    assert!(read_configuration(&link).is_err());
    let fifo = directory.path().join("fifo");
    let name = std::ffi::CString::new(fifo.as_os_str().as_encoded_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
    let start = Instant::now();
    assert!(read_configuration(&fifo).is_err());
    assert!(start.elapsed() < Duration::from_millis(100));
  }
}
