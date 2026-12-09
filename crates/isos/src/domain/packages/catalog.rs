//! Read-only access to the official package catalog.

use super::{CATALOG, validate_identity};
use crate::domain::registry::release::{Release, UUID_DEPENDENCY_SCHEMA};
use anyhow::{Context, Result, bail, ensure};
use reqwest::{StatusCode, Url, blocking::Client, redirect::Policy};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{io::Read, time::Duration};

const MAX_RESPONSE_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Deserialize, Serialize)]
pub struct SearchPage {
  pub items: Vec<Value>,
  pub next_offset: Option<u32>,
}

#[derive(Deserialize)]
struct Envelope<T> {
  success: bool,
  data: Option<T>,
}

#[derive(Debug)]
pub(crate) struct RetiredManifestSchema;

impl std::fmt::Display for RetiredManifestSchema {
  fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(
      formatter,
      "PACKAGE_SCHEMA_RETIRED: Rebuild and qualify the package using manifest schema {UUID_DEPENDENCY_SCHEMA}."
    )
  }
}

impl std::error::Error for RetiredManifestSchema {}

pub(super) fn require_current_schema(schema: &Value) -> Result<()> {
  if schema.as_str() == Some(UUID_DEPENDENCY_SCHEMA) {
    return Ok(());
  }
  if matches!(schema.as_u64(), Some(1 | 4))
    || schema
      .as_str()
      .and_then(|value| semver::Version::parse(value).ok())
      .is_some_and(|version| {
        version
          < semver::Version::parse(UUID_DEPENDENCY_SCHEMA).expect("valid current manifest schema")
      })
  {
    return Err(RetiredManifestSchema.into());
  }
  bail!("unsupported Package Center manifest schema; expected {UUID_DEPENDENCY_SCHEMA}")
}

pub fn validate_search(query: &str, offset: u32, limit: u32) -> Result<()> {
  ensure!(
    query.len() <= 100 && !query.chars().any(char::is_control),
    "search text must be at most 100 bytes without control characters"
  );
  ensure!(offset <= 100_000, "search offset must be at most 100000");
  ensure!(
    (1..=50).contains(&limit),
    "search limit must be between 1 and 50"
  );
  Ok(())
}

pub fn validate_release(id: &str, version: &str) -> Result<()> {
  validate_identity(id, if version == "latest" { "0" } else { version })?;
  ensure!(
    version != "source",
    "source packages have no catalog release"
  );
  Ok(())
}

struct Catalog {
  client: Client,
  base: Url,
}

impl Catalog {
  fn official() -> Result<Self> {
    Ok(Self {
      client: Client::builder()
        .https_only(true)
        .timeout(Duration::from_secs(10))
        .redirect(Policy::none())
        .build()?,
      base: Url::parse(CATALOG)?,
    })
  }

  fn get<T: DeserializeOwned>(&self, url: Url) -> Result<Option<T>> {
    let response = self
      .client
      .get(url)
      .send()
      .context("request package catalog")?;
    if response.status() == StatusCode::NOT_FOUND {
      return Ok(None);
    }
    let status = response.status();
    ensure!(
      status.is_success() || status == StatusCode::GONE,
      "catalog returned HTTP {status}"
    );
    let mut bytes = Vec::new();
    response
      .take(MAX_RESPONSE_BYTES + 1)
      .read_to_end(&mut bytes)?;
    ensure!(
      bytes.len() as u64 <= MAX_RESPONSE_BYTES,
      "catalog response too large"
    );
    if status == StatusCode::GONE {
      let body: Value =
        serde_json::from_slice(&bytes).context("invalid catalog retirement response")?;
      if body["error"]["code"] == "PACKAGE_SCHEMA_RETIRED" {
        return Err(RetiredManifestSchema.into());
      }
      bail!("catalog returned HTTP {status}");
    }
    let envelope: Envelope<T> =
      serde_json::from_slice(&bytes).context("invalid catalog response")?;
    ensure!(envelope.success, "catalog rejected the request");
    Ok(Some(
      envelope.data.context("catalog response is missing data")?,
    ))
  }

  fn search(&self, query: &str, offset: u32, limit: u32) -> Result<SearchPage> {
    validate_search(query, offset, limit)?;
    let mut url = self.base.join("/api/packages/v2/packages")?;
    url
      .query_pairs_mut()
      .append_pair("q", query)
      .append_pair("offset", &offset.to_string())
      .append_pair("limit", &limit.to_string());
    let page: SearchPage = self
      .get(url)?
      .context("catalog search endpoint unavailable")?;
    let count = page.items.len() as u32;
    ensure!(count <= limit, "catalog search returned too many packages");
    if let Some(next) = page.next_offset {
      ensure!(
        count > 0 && next == offset + count,
        "catalog search returned an invalid next offset"
      );
    }
    for item in &page.items {
      require_current_schema(&item["schema_version"])?;
    }
    Ok(page)
  }

  fn manifest(&self, id: &str, version: &str) -> Result<Option<(Release, Value)>> {
    validate_release(id, version)?;
    let url = self.base.join(&format!(
      "/api/packages/v2/packages/{id}/releases/{version}"
    ))?;
    let Some(record): Option<Value> = self.get(url)? else {
      return Ok(None);
    };
    require_current_schema(&record["schema_version"])?;
    let release: Release =
      serde_json::from_value(record.clone()).context("invalid catalog manifest")?;
    release.validate()?;
    ensure!(release.id == id, "catalog returned a different package ID");
    ensure!(
      version == "latest" || release.version == version,
      "catalog returned a different package version"
    );
    Ok(Some((release, record)))
  }
}

pub fn search(query: &str, offset: u32, limit: u32) -> Result<SearchPage> {
  Catalog::official()?.search(query, offset, limit)
}

pub fn find_release(id: &str, version: &str) -> Result<Option<Release>> {
  Ok(
    Catalog::official()?
      .manifest(id, version)?
      .map(|(release, _)| release),
  )
}

pub(super) fn find_manifest(id: &str, version: &str) -> Result<Option<Value>> {
  Ok(
    Catalog::official()?
      .manifest(id, version)?
      .map(|(_, record)| record),
  )
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    thread,
  };

  fn fixture(status: &str, body: &str) -> (Catalog, thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let response = format!(
      "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
      body.len()
    );
    let received = thread::spawn(move || {
      let (mut stream, _) = listener.accept().unwrap();
      let mut request = BufReader::new(&mut stream);
      let mut first = String::new();
      request.read_line(&mut first).unwrap();
      loop {
        let mut header = String::new();
        request.read_line(&mut header).unwrap();
        if header.is_empty() || header == "\r\n" {
          break;
        }
      }
      stream.write_all(response.as_bytes()).unwrap();
      first
    });
    (
      Catalog {
        client: Client::new(),
        base,
      },
      received,
    )
  }

  #[test]
  fn search_encodes_query_and_follows_page_contract() {
    let (catalog, received) = fixture(
      "200 OK",
      r#"{"success":true,"data":{"items":[{"id":"vendor/camera","schema_version":"0.2.4"}],"next_offset":8}}"#,
    );
    let page = catalog.search("vendor/cam & sensor", 7, 1).unwrap();
    assert_eq!(page.next_offset, Some(8));
    assert_eq!(page.items[0]["id"], "vendor/camera");
    assert_eq!(
      received.join().unwrap(),
      "GET /api/packages/v2/packages?q=vendor%2Fcam+%26+sensor&offset=7&limit=1 HTTP/1.1\r\n"
    );
  }

  #[test]
  fn search_rejects_nonadvancing_page() {
    let (catalog, received) = fixture(
      "200 OK",
      r#"{"success":true,"data":{"items":[{"id":"vendor/camera","schema_version":"0.2.4"}],"next_offset":7}}"#,
    );
    assert!(catalog.search("camera", 7, 1).is_err());
    received.join().unwrap();
  }

  #[test]
  fn missing_release_is_distinct_from_a_catalog_failure() {
    let (catalog, received) = fixture("404 Not Found", "");
    assert!(
      catalog
        .manifest("vendor/camera", "1.0.0")
        .unwrap()
        .is_none()
    );
    assert_eq!(
      received.join().unwrap(),
      "GET /api/packages/v2/packages/vendor/camera/releases/1.0.0 HTTP/1.1\r\n"
    );

    let (catalog, received) = fixture("503 Service Unavailable", "");
    assert!(catalog.manifest("vendor/camera", "1.0.0").is_err());
    received.join().unwrap();
  }

  #[test]
  fn port_reads_only_the_current_manifest_schema() {
    let mut record = serde_json::json!({
      "contract": "isos.package@v1",
      "schema_version": UUID_DEPENDENCY_SCHEMA,
      "id": "vendor/camera",
      "kind": "component",
      "version": "1.0.0",
      "source_commit": "a".repeat(40),
      "contracts": ["isos.package-lineage.v1", "isos.package-uuid.18c78aec-ab04-4f05-a6b7-b5f193613f1a"],
      "node_contributions": {},
      "assets":[{"os":"linux","arch":"x86_64","url":"https://github.com/vendor/camera/releases/download/v1.0.0/asset.tar.gz","size_bytes":1,"sha256":"b".repeat(64)}]
    });
    let body = serde_json::json!({"success": true, "data": record});
    let (catalog, received) = fixture("200 OK", &body.to_string());
    let (release, raw) = catalog.manifest("vendor/camera", "1.0.0").unwrap().unwrap();
    assert_eq!(release.schema_version, UUID_DEPENDENCY_SCHEMA);
    assert_eq!(raw, record);
    received.join().unwrap();

    for retired in [serde_json::json!(4), serde_json::json!("0.2.3")] {
      record["schema_version"] = retired;
      let body = serde_json::json!({"success": true, "data": record});
      let (catalog, received) = fixture("200 OK", &body.to_string());
      assert!(
        catalog
          .manifest("vendor/camera", "1.0.0")
          .unwrap_err()
          .to_string()
          .contains("PACKAGE_SCHEMA_RETIRED")
      );
      received.join().unwrap();
    }

    let body =
      serde_json::json!({"success": true, "data": {"items": [record], "next_offset": null}});
    let (catalog, received) = fixture("200 OK", &body.to_string());
    assert!(
      catalog
        .search("camera", 0, 1)
        .unwrap_err()
        .to_string()
        .contains("PACKAGE_SCHEMA_RETIRED")
    );
    received.join().unwrap();

    let (catalog, received) = fixture(
      "410 Gone",
      r#"{"success":false,"error":{"code":"PACKAGE_SCHEMA_RETIRED","message":"old server message"}}"#,
    );
    let error = catalog
      .manifest("vendor/camera", "1.0.0")
      .unwrap_err()
      .to_string();
    assert!(error.contains(UUID_DEPENDENCY_SCHEMA));
    received.join().unwrap();
  }

  #[test]
  fn user_input_cannot_change_the_release_path_or_exceed_page_bounds() {
    assert!(validate_release("vendor/../camera", "1.0.0").is_err());
    assert!(validate_release("vendor/camera", "1.0.0?x=y").is_err());
    assert!(validate_release("vendor/camera", "source").is_err());
    assert!(validate_release("vendor/camera", "latest").is_ok());
    assert!(validate_search("camera", 0, 51).is_err());
    assert!(validate_search("camera", 100_001, 1).is_err());
  }
}
