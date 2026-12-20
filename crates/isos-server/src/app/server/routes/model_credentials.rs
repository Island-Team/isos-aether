use super::*;
use crate::app::config;
use ring::rand::{SecureRandom, SystemRandom};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ModelCredential {
  base_url: String,
  #[serde(default)]
  api_key: String,
  #[serde(default)]
  connection_profile: Option<String>,
  #[serde(default)]
  model: Option<String>,
}

fn valid_profile(name: &str) -> bool {
  !name.is_empty()
    && name.len() <= 48
    && name.as_bytes()[0].is_ascii_lowercase()
    && name
      .bytes()
      .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-'))
}

fn store(paths: &config::Paths, credential: &ModelCredential) -> Result<Value> {
  let directory = paths.data.join("model-credentials");
  match std::fs::DirBuilder::new().mode(0o700).create(&directory) {
    Ok(()) => (),
    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => (),
    Err(error) => return Err(error.into()),
  }
  let metadata = std::fs::symlink_metadata(&directory)?;
  anyhow::ensure!(
    metadata.is_dir()
      && metadata.permissions().mode() & 0o777 == 0o700
      && metadata.uid() == unsafe { libc::geteuid() },
    "model credential directory is unsafe"
  );
  let base = serde_json::to_string(credential.base_url.trim_end_matches('/'))?;
  let key = serde_json::to_string(&credential.api_key)?;
  let mut contents = format!("OPENAI_BASE_URL={base}\nOPENAI_API_KEY={key}\n");
  if let (Some(profile), Some(model)) = (&credential.connection_profile, &credential.model) {
    anyhow::ensure!(valid_profile(profile), "invalid model connection profile");
    let model = serde_json::to_string(model)?;
    contents.push_str(&format!("OPENAI_MODEL={model}\n"));
    config::atomic_write(
      &directory.join(format!(".env.profile.{profile}")),
      contents.as_bytes(),
    )?;
    return Ok(json!({"connection_profile": profile}));
  }
  let mut nonce = [0; 16];
  SystemRandom::new()
    .fill(&mut nonce)
    .map_err(|_| anyhow::anyhow!("model credential identifier unavailable"))?;
  let reference = hex::encode(nonce);
  config::atomic_write(
    &directory.join(format!(".env.{reference}")),
    contents.as_bytes(),
  )?;
  Ok(json!({"api_key_ref": reference}))
}

pub(crate) async fn save(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Json(credential): Json<ModelCredential>,
) -> ApiResult {
  authorized(&app, &headers)?;
  let valid_url = reqwest::Url::parse(&credential.base_url).is_ok_and(|url| {
    let trusted_transport = url.scheme() == "https"
      || (url.scheme() == "http"
        && (credential.api_key.is_empty()
          || url.host_str().is_some_and(|host| {
            host == "localhost"
              || host
                .trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .is_ok_and(|address| address.is_loopback())
          })));
    trusted_transport
      && url.port() != Some(0)
      && url.username().is_empty()
      && url.password().is_none()
      && url.query().is_none()
      && url.fragment().is_none()
  });
  let valid_profile_and_model = match (&credential.connection_profile, &credential.model) {
    (None, None) => true,
    (Some(profile), Some(model)) => {
      valid_profile(profile)
        && !model.trim().is_empty()
        && model.len() <= 1024
        && !model.chars().any(char::is_control)
    }
    _ => false,
  };
  if !valid_profile_and_model
    || !valid_url
    || credential.base_url.len() > 4096
    || credential
      .base_url
      .chars()
      .any(|ch| ch.is_whitespace() || ch.is_control())
    || credential.api_key.len() > 8192
    || !credential
      .api_key
      .bytes()
      .all(|byte| (33..=126).contains(&byte))
  {
    return Err(err(
      StatusCode::BAD_REQUEST,
      "invalid API key, model base URL or connection profile",
    ));
  }
  graph::graph_work(move || {
    let reference = store(&app.paths, &credential).map_err(|_| {
      err(
        StatusCode::SERVICE_UNAVAILABLE,
        "could not store model credential",
      )
    })?;
    ok(reference)
  })
  .await
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn named_connection_is_stable_and_the_private_file_is_replaced() {
    let home = tempfile::tempdir().unwrap();
    let paths = config::Paths::from_home(home.path()).unwrap();
    paths.prepare().unwrap();
    let mut credential = ModelCredential {
      base_url: "https://provider.example/v1/".into(),
      api_key: "fixture-key".into(),
      connection_profile: Some("demo".into()),
      model: Some("first-model".into()),
    };
    let result = store(&paths, &credential).unwrap();
    assert_eq!(result, json!({"connection_profile":"demo"}));
    let path = paths.data.join("model-credentials/.env.profile.demo");
    assert_eq!(
      std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
      0o600
    );
    assert_eq!(
      std::fs::read_to_string(&path).unwrap(),
      "OPENAI_BASE_URL=\"https://provider.example/v1\"\nOPENAI_API_KEY=\"fixture-key\"\nOPENAI_MODEL=\"first-model\"\n"
    );
    credential.model = Some("second-model".into());
    assert_eq!(store(&paths, &credential).unwrap(), result);
    assert!(
      std::fs::read_to_string(&path)
        .unwrap()
        .contains("OPENAI_MODEL=\"second-model\"")
    );
    credential.connection_profile = Some("../escape".into());
    assert!(store(&paths, &credential).is_err());
  }
}
