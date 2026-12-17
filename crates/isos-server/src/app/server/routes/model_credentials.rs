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
}

fn store(paths: &config::Paths, credential: &ModelCredential) -> Result<String> {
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
  let mut nonce = [0; 16];
  SystemRandom::new()
    .fill(&mut nonce)
    .map_err(|_| anyhow::anyhow!("model credential identifier unavailable"))?;
  let reference = hex::encode(nonce);
  let base = serde_json::to_string(credential.base_url.trim_end_matches('/'))?;
  let key = serde_json::to_string(&credential.api_key)?;
  config::atomic_write(
    &directory.join(format!(".env.{reference}")),
    format!("OPENAI_BASE_URL={base}\nOPENAI_API_KEY={key}\n").as_bytes(),
  )?;
  Ok(reference)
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
  if !valid_url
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
      "invalid API key or model base URL",
    ));
  }
  graph::graph_work(move || {
    let reference = store(&app.paths, &credential).map_err(|_| {
      err(
        StatusCode::SERVICE_UNAVAILABLE,
        "could not store model credential",
      )
    })?;
    ok(json!({"api_key_ref": reference}))
  })
  .await
}
