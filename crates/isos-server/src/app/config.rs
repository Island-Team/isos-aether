use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
  collections::BTreeMap,
  fs,
  io::{Read, Write},
  os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
  path::{Path, PathBuf},
};

#[derive(Debug, Clone)]
pub struct Paths {
  pub config: PathBuf,
  pub data: PathBuf,
  pub runtime: PathBuf,
  pub(crate) qualification_projection:
    Option<std::sync::Arc<crate::domain::packages::qualification::Projection>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RuntimeConfig {
  #[serde(default)]
  server: ServerConfig,
  #[serde(default)]
  paths: RuntimePaths,
  #[serde(default)]
  deployment: DeploymentConfig,
  #[serde(default)]
  logging: LoggingConfig,
  #[serde(default)]
  package_host_inputs: BTreeMap<String, PathBuf>,
  contracts: ContractsConfig,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ContractsConfig {
  root: Option<PathBuf>,
}

pub(crate) fn contract_pool_root() -> Result<PathBuf> {
  let override_path = std::env::var_os("ISOS_CONFIG");
  let path = runtime_config_path(override_path.as_deref())?;
  let source = merged_config_source(&path, override_path.is_some())?;
  let config: RuntimeConfig =
    toml::from_str(&source).with_context(|| format!("parse {}", path.display()))?;
  match config.contracts.root {
    Some(root) => {
      ensure!(
        root.is_absolute(),
        "contracts.root must be an absolute path"
      );
      Ok(root)
    }
    None => Ok(Paths::discover()?.data.join("cache/contracts")),
  }
}

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ServerConfig {
  http_port: Option<u16>,
  ui_port: Option<u16>,
}

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RuntimePaths {
  ui_repo: Option<PathBuf>,
  ui_dist: Option<PathBuf>,
  aether_bin_dir: Option<PathBuf>,
  ei_bin_dir: Option<PathBuf>,
  ei_defaults_dir: Option<PathBuf>,
  ei_factory_defaults_dir: Option<PathBuf>,
}

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct DeploymentConfig {
  name: Option<String>,
  stop_timeout_ms: Option<u64>,
  eos_stop_grace_ms: Option<u64>,
}

const DEFAULT_STOP_TIMEOUT_MS: u64 = 30_000;
const DEFAULT_EOS_STOP_GRACE_MS: u64 = 20_000;

impl Default for ServerConfig {
  fn default() -> Self {
    Self {
      http_port: Some(crate::app::server::DEFAULT_HTTP_PORT),
      ui_port: None,
    }
  }
}

impl Default for RuntimePaths {
  fn default() -> Self {
    Self {
      ui_repo: None,
      ui_dist: Some("../../ui/dist/local".into()),
      aether_bin_dir: None,
      ei_bin_dir: Some("../../ei/bin".into()),
      ei_defaults_dir: Some("../../config".into()),
      ei_factory_defaults_dir: Some("../../config".into()),
    }
  }
}

impl Default for DeploymentConfig {
  fn default() -> Self {
    Self {
      name: Some("default".into()),
      stop_timeout_ms: Some(DEFAULT_STOP_TIMEOUT_MS),
      eos_stop_grace_ms: Some(DEFAULT_EOS_STOP_GRACE_MS),
    }
  }
}

#[cfg(test)]
#[derive(Debug, Clone, Copy)]
pub struct StopBudget {
  pub timeout_ms: u64,
  pub eos_grace_ms: u64,
}

#[derive(Debug, serde::Serialize)]
pub struct StopBudgetDiagnostic {
  pub code: &'static str,
  pub stage: &'static str,
  pub path: &'static str,
}

impl std::fmt::Display for StopBudgetDiagnostic {
  fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(formatter, "{}: {}", self.code, self.path)
  }
}

impl std::error::Error for StopBudgetDiagnostic {}

fn validate_stop_budget(config: &DeploymentConfig) -> Result<(u64, u64)> {
  let timeout_ms = config.stop_timeout_ms.unwrap_or(DEFAULT_STOP_TIMEOUT_MS);
  ensure!(
    (5_000..=120_000).contains(&timeout_ms),
    StopBudgetDiagnostic {
      code: "stop_budget_invalid",
      stage: "config",
      path: "/deployment/stop_timeout_ms"
    }
  );
  let eos_grace_ms = config
    .eos_stop_grace_ms
    .unwrap_or(DEFAULT_EOS_STOP_GRACE_MS);
  ensure!(
    (1_000..=timeout_ms - 3_000).contains(&eos_grace_ms),
    StopBudgetDiagnostic {
      code: "stop_budget_invalid",
      stage: "config",
      path: "/deployment/eos_stop_grace_ms"
    }
  );
  Ok((timeout_ms, eos_grace_ms))
}

#[cfg(test)]
impl StopBudget {
  fn from_deployment(config: &DeploymentConfig) -> Result<Self> {
    let (timeout_ms, eos_grace_ms) = validate_stop_budget(config)?;
    Ok(Self {
      timeout_ms,
      eos_grace_ms,
    })
  }
}

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct LoggingConfig {
  default_source: Option<String>,
  max_bytes: Option<u64>,
  backups: Option<u8>,
  level: Option<String>,
  detail: Option<String>,
  flow_interval_ms: Option<u64>,
  port_rate_initial_seconds: Option<u64>,
  port_rate_max_seconds: Option<u64>,
  port_rate_half_life_seconds: Option<u64>,
  replace: Option<bool>,
  keep_launches: Option<u16>,
  max_total_bytes: Option<u64>,
}

impl Default for LoggingConfig {
  fn default() -> Self {
    Self {
      default_source: Some("all".into()),
      max_bytes: Some(8_388_608),
      backups: Some(5),
      level: Some("info".into()),
      detail: Some("standard".into()),
      flow_interval_ms: Some(1000),
      port_rate_initial_seconds: Some(1),
      port_rate_max_seconds: Some(30),
      port_rate_half_life_seconds: Some(15),
      replace: Some(true),
      keep_launches: Some(20),
      max_total_bytes: Some(1_073_741_824),
    }
  }
}

#[cfg(test)]
fn config_values(source: &str, repo_root: &Path) -> Result<BTreeMap<String, String>> {
  let config: RuntimeConfig = toml::from_str(source)?;
  config_values_from(config, repo_root)
}

fn config_values_from(config: RuntimeConfig, repo_root: &Path) -> Result<BTreeMap<String, String>> {
  validate_stop_budget(&config.deployment)?;
  if let Some(root) = &config.contracts.root {
    ensure!(
      root.is_absolute(),
      "contracts.root must be an absolute path"
    );
  }
  let mut values = BTreeMap::new();
  if let Some(timeout) = config.deployment.stop_timeout_ms {
    values.insert("ISOS_STOP_TIMEOUT_MS".into(), timeout.to_string());
  }
  if let Some(grace) = config.deployment.eos_stop_grace_ms {
    values.insert("ISOS_EOS_STOP_GRACE_MS".into(), grace.to_string());
  }
  for (port, key) in [
    (config.server.http_port, "ISOS_HTTP_PORT"),
    (config.server.ui_port, "ISOSUI_PORT"),
  ] {
    if let Some(port) = port {
      ensure!(port >= 1024, "{key} must be 1024..65535");
      values.insert(key.into(), port.to_string());
    }
  }
  for (path, key) in [
    (config.paths.ui_repo, "ISOSUI_REPO_PATH"),
    (config.paths.ui_dist, "ISOSUI_DIST_DIR"),
    (
      Some(
        config
          .paths
          .aether_bin_dir
          .unwrap_or_else(|| "../../target/debug".into()),
      ),
      "ISOS_AETHER_BIN_DIR",
    ),
    (config.paths.ei_bin_dir, "ISOS_EI_BIN_DIR"),
    (config.paths.ei_defaults_dir, "ISOS_EI_DEFAULTS_DIR"),
    (
      config.paths.ei_factory_defaults_dir,
      "ISOS_EI_FACTORY_DEFAULTS_DIR",
    ),
  ] {
    if let Some(path) = path {
      let path = if path.is_absolute() {
        path
      } else {
        repo_root.join(path)
      };
      values.insert(key.into(), path.to_string_lossy().into_owned());
    }
  }
  if let Some(name) = config.deployment.name {
    crate::runtime::process::validate_deployment_name(&name)?;
    values.insert("ISOS_DEPLOYMENT".into(), name);
  }
  if let Some(source) = config.logging.default_source {
    ensure!(
      source == "all" || crate::runtime::logs::valid_source(&source),
      "logging.default_source must be all or a valid log source"
    );
    values.insert("ISOS_LOG_DEFAULT_SOURCE".into(), source);
  }
  if let Some(max_bytes) = config.logging.max_bytes {
    ensure!(
      (65_536..=100_000_000).contains(&max_bytes),
      "logging.max_bytes must be 65536..100000000"
    );
    values.insert("ISOS_LOG_MAX_BYTES".into(), max_bytes.to_string());
  }
  if let Some(backups) = config.logging.backups {
    ensure!((1..=10).contains(&backups), "logging.backups must be 1..10");
    values.insert("ISOS_LOG_BACKUPS".into(), backups.to_string());
  }
  if let Some(level) = config.logging.level {
    ensure!(
      crate::runtime::logs::level_rank(&level).is_some(),
      "logging.level must be trace, debug, info, warn, or error"
    );
    values.insert("ISOS_LOG_LEVEL".into(), level);
  }
  if let Some(detail) = config.logging.detail {
    ensure!(
      matches!(detail.as_str(), "minimal" | "standard" | "verbose"),
      "logging.detail must be minimal, standard, or verbose"
    );
    values.insert("ISOS_LOG_DETAIL".into(), detail);
  }
  if let Some(replace) = config.logging.replace {
    values.insert("ISOS_LOG_REPLACE".into(), replace.to_string());
  }
  for (key, value, minimum, maximum) in [
    (
      "ISOS_PORT_RATE_HALF_LIFE_SECONDS",
      config.logging.port_rate_half_life_seconds,
      1,
      3600,
    ),
    (
      "ISOS_PORT_RATE_MAX_SECONDS",
      config.logging.port_rate_max_seconds,
      1,
      3600,
    ),
    (
      "ISOS_PORT_RATE_INITIAL_SECONDS",
      config.logging.port_rate_initial_seconds,
      1,
      3600,
    ),
    (
      "ISOS_LOG_FLOW_INTERVAL_MS",
      config.logging.flow_interval_ms,
      100,
      60_000,
    ),
    (
      "ISOS_LOG_KEEP_LAUNCHES",
      config.logging.keep_launches.map(u64::from),
      1,
      1000,
    ),
    (
      "ISOS_LOG_MAX_TOTAL_BYTES",
      config.logging.max_total_bytes,
      65_536,
      1_099_511_627_776,
    ),
  ] {
    if let Some(value) = value {
      ensure!(
        (minimum..=maximum).contains(&value),
        "{key} is out of range"
      );
      values.insert(key.into(), value.to_string());
    }
  }
  for (key, path) in config.package_host_inputs {
    ensure!(
      key.len() <= 64
        && key
          .bytes()
          .next()
          .is_some_and(|byte| byte.is_ascii_uppercase())
        && key
          .bytes()
          .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
        && !key.starts_with("ISOS_")
        && !key.starts_with("ISLAND_")
        && !key.starts_with("EI_"),
      "invalid package_host_inputs key {key}"
    );
    ensure!(
      path.is_absolute(),
      "package_host_inputs.{key} must be an absolute path"
    );
    ensure!(
      values
        .insert(key.clone(), path.to_string_lossy().into_owned())
        .is_none(),
      "package_host_inputs.{key} conflicts with a built-in setting"
    );
  }
  Ok(values)
}

fn config_without_env_overrides(
  values: BTreeMap<String, String>,
  has_env: impl Fn(&str) -> bool,
) -> BTreeMap<String, String> {
  values
    .into_iter()
    .filter(|(key, _)| !has_env(key))
    .collect()
}

fn runtime_config_path(override_path: Option<&std::ffi::OsStr>) -> Result<PathBuf> {
  if let Some(path) = override_path {
    let path = PathBuf::from(path);
    ensure!(path.is_absolute(), "ISOS_CONFIG must be an absolute path");
    Ok(path)
  } else {
    config_file(
      &Paths::discover()?.config,
      &std::env::current_exe()?,
      "isos.toml",
    )
  }
}

pub(crate) fn config_file(config_root: &Path, executable: &Path, name: &str) -> Result<PathBuf> {
  let active = config_root.join(name);
  match active.symlink_metadata() {
    Ok(_) => return Ok(active),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
    Err(error) => return Err(error).with_context(|| format!("inspect {}", active.display())),
  }
  let bundled = executable
    .parent()
    .and_then(Path::parent)
    .map(|prefix| prefix.join("share/isos/config").join(name));
  Ok(bundled.filter(|file| file.is_file()).unwrap_or(active))
}

fn fill_missing_toml(selected: &mut toml::Value, defaults: toml::Value) {
  if let (toml::Value::Table(base), toml::Value::Table(fallbacks)) = (selected, defaults) {
    for (key, value) in fallbacks {
      if let Some(existing) = base.get_mut(&key) {
        fill_missing_toml(existing, value);
      } else {
        base.insert(key, value);
      }
    }
  }
}

/// Read a selected local file and fill missing fields from explicit shipped TOML.
/// TOML comments never become configuration values; no environment is modified.
pub(crate) fn merged_toml_source(
  path: &Path,
  required: bool,
  default_source: &str,
) -> Result<String> {
  let selected = match fs::read_to_string(path) {
    Ok(source) => source,
    Err(error) if error.kind() == std::io::ErrorKind::NotFound && !required => String::new(),
    Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
  };
  let mut merged: toml::Value = if selected.trim().is_empty() {
    toml::Value::Table(toml::map::Map::new())
  } else {
    toml::from_str(&selected).with_context(|| format!("parse {}", path.display()))?
  };
  let defaults: toml::Value =
    toml::from_str(default_source).context("parse shipped configuration defaults")?;
  fill_missing_toml(&mut merged, defaults);
  Ok(toml::to_string(&merged)?)
}

const RUNTIME_CONFIG_SECTIONS: &[&str] = &[
  "server",
  "paths",
  "deployment",
  "logging",
  "package_host_inputs",
  "contracts",
];

const SHARED_CONFIG_SECTIONS: &[&str] = &[
  "server",
  "paths",
  "deployment",
  "logging",
  "package_host_inputs",
  "contracts",
  "install",
  "ui",
  "connection",
  "launch",
];

fn owned_toml_source(source: &str, sections: &[&str]) -> Result<String> {
  let document: toml::Table = toml::from_str(source).context("parse shared IsOS configuration")?;
  for key in document.keys() {
    ensure!(
      SHARED_CONFIG_SECTIONS.contains(&key.as_str()),
      "unknown IsOS configuration section {key}"
    );
  }
  let selected: toml::Table = document
    .into_iter()
    .filter(|(key, _)| sections.contains(&key.as_str()))
    .collect();
  Ok(toml::to_string(&selected)?)
}

/// Read one shared configuration and validate known sections before projecting
/// those owned by this consumer. Its strict schema validates nested fields.
pub(crate) fn merged_owned_toml_source(
  path: &Path,
  required: bool,
  sections: &[&str],
) -> Result<String> {
  let merged = merged_toml_source(path, required, "")?;
  owned_toml_source(&merged, sections)
}

fn merged_config_source(path: &Path, required: bool) -> Result<String> {
  merged_owned_toml_source(path, required, RUNTIME_CONFIG_SECTIONS)
}

fn config_guide() -> &'static str {
  "https://github.com/Island-Team/isos-aether/blob/master/config/isos.toml"
}

fn apply_process_overrides(config: &mut RuntimeConfig) -> Result<()> {
  macro_rules! number {
    ($field:expr, $key:literal) => {
      if let Some(value) = std::env::var_os($key) {
        $field = Some(
          value
            .to_string_lossy()
            .parse()
            .with_context(|| format!("{} must be an integer", $key))?,
        );
      }
    };
  }
  macro_rules! string {
    ($field:expr, $key:literal) => {
      if let Some(value) = std::env::var_os($key) {
        $field = Some(
          value
            .into_string()
            .map_err(|_| anyhow::anyhow!("{} must be UTF-8", $key))?,
        );
      }
    };
  }
  macro_rules! path {
    ($field:expr, $key:literal) => {
      if let Some(value) = std::env::var_os($key) {
        let selected = PathBuf::from(value);
        ensure!(selected.is_absolute(), "{} must be an absolute path", $key);
        $field = Some(selected);
      }
    };
  }
  number!(config.server.http_port, "ISOS_HTTP_PORT");
  number!(config.server.ui_port, "ISOSUI_PORT");
  path!(config.paths.ui_repo, "ISOSUI_REPO_PATH");
  path!(config.paths.ui_dist, "ISOSUI_DIST_DIR");
  path!(config.paths.aether_bin_dir, "ISOS_AETHER_BIN_DIR");
  path!(config.paths.ei_bin_dir, "ISOS_EI_BIN_DIR");
  path!(config.paths.ei_defaults_dir, "ISOS_EI_DEFAULTS_DIR");
  path!(
    config.paths.ei_factory_defaults_dir,
    "ISOS_EI_FACTORY_DEFAULTS_DIR"
  );
  string!(config.deployment.name, "ISOS_DEPLOYMENT");
  number!(config.deployment.stop_timeout_ms, "ISOS_STOP_TIMEOUT_MS");
  number!(
    config.deployment.eos_stop_grace_ms,
    "ISOS_EOS_STOP_GRACE_MS"
  );
  string!(config.logging.default_source, "ISOS_LOG_DEFAULT_SOURCE");
  string!(config.logging.level, "ISOS_LOG_LEVEL");
  string!(config.logging.detail, "ISOS_LOG_DETAIL");
  if let Ok(value) = std::env::var("ISOS_LOG_REPLACE") {
    config.logging.replace = Some(
      value
        .parse()
        .context("ISOS_LOG_REPLACE must be true or false")?,
    );
  }
  number!(config.logging.flow_interval_ms, "ISOS_LOG_FLOW_INTERVAL_MS");
  number!(
    config.logging.port_rate_half_life_seconds,
    "ISOS_PORT_RATE_HALF_LIFE_SECONDS"
  );
  number!(
    config.logging.port_rate_max_seconds,
    "ISOS_PORT_RATE_MAX_SECONDS"
  );
  number!(
    config.logging.port_rate_initial_seconds,
    "ISOS_PORT_RATE_INITIAL_SECONDS"
  );
  number!(config.logging.keep_launches, "ISOS_LOG_KEEP_LAUNCHES");
  number!(config.logging.max_total_bytes, "ISOS_LOG_MAX_TOTAL_BYTES");
  number!(config.logging.max_bytes, "ISOS_LOG_MAX_BYTES");
  number!(config.logging.backups, "ISOS_LOG_BACKUPS");
  for (key, selected) in &mut config.package_host_inputs {
    if let Some(value) = std::env::var_os(key) {
      let path = PathBuf::from(value);
      ensure!(path.is_absolute(), "{key} must be an absolute path");
      *selected = path;
    }
  }
  Ok(())
}

fn validate_effective_values(values: &BTreeMap<String, String>) -> Result<()> {
  let budget = DeploymentConfig {
    stop_timeout_ms: values
      .get("ISOS_STOP_TIMEOUT_MS")
      .map(|value| {
        value
          .parse()
          .context("ISOS_STOP_TIMEOUT_MS must be an integer")
      })
      .transpose()?,
    eos_stop_grace_ms: values
      .get("ISOS_EOS_STOP_GRACE_MS")
      .map(|value| {
        value
          .parse()
          .context("ISOS_EOS_STOP_GRACE_MS must be an integer")
      })
      .transpose()?,
    ..DeploymentConfig::default()
  };
  validate_stop_budget(&budget)?;
  for key in ["ISOS_HTTP_PORT", "ISOSUI_PORT"] {
    if let Some(value) = values.get(key) {
      let port: u16 = value
        .parse()
        .with_context(|| format!("{key} must be 1024..65535"))?;
      ensure!(port >= 1024, "{key} must be 1024..65535");
    }
  }
  if let (Some(api), Some(ui)) = (values.get("ISOS_HTTP_PORT"), values.get("ISOSUI_PORT")) {
    ensure!(api != ui, "API and UI ports must differ");
  }
  for key in [
    "ISOSUI_REPO_PATH",
    "ISOSUI_DIST_DIR",
    "ISOS_AETHER_BIN_DIR",
    "ISOS_EI_BIN_DIR",
    "ISOS_EI_DEFAULTS_DIR",
    "ISOS_EI_FACTORY_DEFAULTS_DIR",
  ] {
    if let Some(path) = values.get(key) {
      ensure!(
        Path::new(path).is_absolute(),
        "{key} must be an absolute path"
      );
    }
  }
  if let Some(name) = values.get("ISOS_DEPLOYMENT") {
    crate::runtime::process::validate_deployment_name(name)?;
  }
  if let Some(source) = values.get("ISOS_LOG_DEFAULT_SOURCE") {
    ensure!(
      source == "all" || crate::runtime::logs::valid_source(source),
      "ISOS_LOG_DEFAULT_SOURCE must be all or a valid log source"
    );
  }
  if let Some(level) = values.get("ISOS_LOG_LEVEL") {
    ensure!(
      crate::runtime::logs::level_rank(level).is_some(),
      "ISOS_LOG_LEVEL must be trace, debug, info, warn, or error"
    );
  }
  if let (Some(initial), Some(max)) = (
    values.get("ISOS_PORT_RATE_INITIAL_SECONDS"),
    values.get("ISOS_PORT_RATE_MAX_SECONDS"),
  ) {
    ensure!(
      initial.parse::<u64>()? <= max.parse::<u64>()?,
      "logging.port_rate_max_seconds must be at least port_rate_initial_seconds"
    );
  }
  for (key, range) in [
    ("ISOS_LOG_MAX_BYTES", 65_536..=100_000_000),
    ("ISOS_LOG_BACKUPS", 1..=10),
    ("ISOS_LOG_FLOW_INTERVAL_MS", 100..=60_000),
    ("ISOS_PORT_RATE_HALF_LIFE_SECONDS", 1..=3600),
    ("ISOS_PORT_RATE_MAX_SECONDS", 1..=3600),
    ("ISOS_PORT_RATE_INITIAL_SECONDS", 1..=3600),
    ("ISOS_LOG_KEEP_LAUNCHES", 1..=1000),
    ("ISOS_LOG_MAX_TOTAL_BYTES", 65_536..=1_099_511_627_776),
  ] {
    if let Some(value) = values.get(key) {
      let number: u64 = value
        .parse()
        .with_context(|| format!("{key} must be a number"))?;
      ensure!(range.contains(&number), "{key} is out of range");
    }
  }
  if let Some(detail) = values.get("ISOS_LOG_DETAIL") {
    ensure!(
      matches!(detail.as_str(), "minimal" | "standard" | "verbose"),
      "invalid ISOS_LOG_DETAIL"
    );
  }
  if let Some(replace) = values.get("ISOS_LOG_REPLACE") {
    ensure!(
      matches!(replace.as_str(), "true" | "false"),
      "ISOS_LOG_REPLACE must be true or false"
    );
  }
  if let Some(directory) = std::env::var_os("ISOS_LOG_DIR") {
    ensure!(
      Path::new(&directory).is_absolute(),
      "ISOS_LOG_DIR must be absolute"
    );
  }
  if let Some(gate) = std::env::var_os("ISOS_VISION_GATE_PATH") {
    let gate = gate
      .to_str()
      .ok_or_else(|| anyhow::anyhow!("ISOS_VISION_GATE_PATH must be UTF-8"))?;
    ensure!(
      gate.is_empty()
        || (gate.split('/').count() == 4
          && (gate.starts_with("eos/interface/gate/")
            || gate.starts_with("isos/eos_interface/gate/"))
          && gate.split('/').all(|part| !part.is_empty()
            && part.len() <= 48
            && part
              .bytes()
              .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'))),
      "ISOS_VISION_GATE_PATH must name a canonical EOS gate"
    );
  }
  Ok(())
}

pub fn load_runtime_config() -> Result<()> {
  load_runtime_config_inner()
    .with_context(|| format!("Edit IsOS configuration: {}", config_guide()))
}

fn load_runtime_config_inner() -> Result<()> {
  let dev_launcher = std::env::var_os("ISOS_CLI_LAUNCHER")
    .filter(|_| std::env::var("ISOS_MODE").as_deref() == Ok("dev"));
  let source_crate = dev_launcher
    .as_deref()
    .map(Path::new)
    .filter(|path| path.is_absolute())
    .and_then(Path::parent)
    .map(|root| root.join("crates/isos-server"));
  let crate_root = source_crate
    .as_deref()
    .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")));
  let override_path = std::env::var_os("ISOS_CONFIG");
  let path = runtime_config_path(override_path.as_deref())?;
  let source = merged_config_source(&path, override_path.is_some())?;
  let mut config: RuntimeConfig =
    toml::from_str(&source).with_context(|| format!("parse {}", path.display()))?;
  // The checkout launcher can select a custom Cargo target. Keep the EOS
  // default beside its manager binary and let explicit TOML and env paths win.
  if config.paths.aether_bin_dir.is_none() && dev_launcher.is_some() {
    config.paths.aether_bin_dir = std::env::current_exe()?.parent().map(Path::to_path_buf);
  }
  apply_process_overrides(&mut config)?;
  let values = config_values_from(config, crate_root)
    .with_context(|| format!("validate {}", path.display()))?;
  validate_effective_values(&values)?;
  for (key, value) in config_without_env_overrides(values, |key| std::env::var_os(key).is_some()) {
    // This runs once before CLI parsing, threads, or child processes exist.
    unsafe {
      std::env::set_var(key, value);
    }
  }
  Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LaunchLocation {
  mode: Option<toml::Spanned<String>>,
}

#[derive(Deserialize)]
struct ModeLocation {
  launch: Option<LaunchLocation>,
}

fn source_with_mode(source: &str, mode: &str) -> Result<String> {
  ensure!(
    matches!(mode, "dev" | "product"),
    "IsOS mode must be dev or product"
  );
  let located: ModeLocation = toml::from_str(source).context("parse IsOS launch selection")?;
  let mut result = source.to_owned();
  if let Some(launch) = located.launch {
    if let Some(value) = launch.mode {
      result.replace_range(value.span(), &format!("\"{mode}\""));
      return Ok(result);
    }
    let mut offset = 0;
    for line in source.split_inclusive('\n') {
      let header = line.split('#').next().unwrap_or("").trim();
      offset += line.len();
      if header.starts_with('[')
        && header.ends_with(']')
        && header[1..header.len() - 1].trim().trim_matches(['\'', '"']) == "launch"
      {
        let separator = if line.ends_with('\n') { "" } else { "\n" };
        result.insert_str(offset, &format!("{separator}mode = \"{mode}\"\n"));
        return Ok(result);
      }
    }
    anyhow::bail!("cannot locate the existing [launch] table; set its mode explicitly");
  }
  if !result.is_empty() && !result.ends_with('\n') {
    result.push('\n');
  }
  result.push_str(&format!("[launch]\nmode = \"{mode}\"\n"));
  Ok(result)
}

fn config_directory_exists(path: &Path) -> Result<bool> {
  match fs::symlink_metadata(path) {
    Ok(metadata) => {
      ensure!(
        metadata.is_dir(),
        "configuration root must be a directory: {}",
        path.display()
      );
      Ok(true)
    }
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
    Err(error) => Err(error).with_context(|| format!("inspect {}", path.display())),
  }
}

impl Paths {
  pub(crate) fn from_home(base: &Path) -> Result<Self> {
    ensure!(base.is_absolute(), "ISOS_HOME must be an absolute path");
    Ok(Self {
      config: base.join("config"),
      data: base.join("data/isos"),
      runtime: base.join("data/isos/run"),
      qualification_projection: None,
    })
  }

  fn system() -> Self {
    Self {
      config: PathBuf::from("/etc/island/isos"),
      data: PathBuf::from("/var/lib/island/isos"),
      runtime: PathBuf::from("/run/island/isos"),
      qualification_projection: None,
    }
  }

  pub fn mode(&self) -> Result<&'static str> {
    let selected = if let Ok(mode) = std::env::var("ISOS_MODE") {
      Some(mode)
    } else {
      let path = self.config.join("isos.toml");
      if path.exists() {
        let source = fs::read_to_string(&path)?;
        let config: ModeLocation = toml::from_str(&source)?;
        config
          .launch
          .and_then(|launch| launch.mode)
          .map(toml::Spanned::into_inner)
      } else {
        None
      }
    };
    match selected.as_deref().unwrap_or("product") {
      "dev" => Ok("dev"),
      "product" => Ok("product"),
      _ => anyhow::bail!("IsOS mode must be dev or product"),
    }
  }

  pub fn set_mode(&self, mode: &str) -> Result<()> {
    ensure!(
      matches!(mode, "dev" | "product"),
      "IsOS mode must be dev or product"
    );
    let path = self.config.join("isos.toml");
    let source = match fs::read_to_string(&path) {
      Ok(source) => source,
      Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
      Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
    };
    let updated = source_with_mode(&source, mode)?;
    atomic_write(&path, updated.as_bytes())
  }

  pub fn discover() -> Result<Self> {
    if let Some(home) = crate::domain::profiles::selected_home()? {
      return Self::from_home(&home);
    }
    if let Ok(base) = std::env::var("ISOS_HOME") {
      return Self::from_home(Path::new(&base));
    }
    if std::env::var("ISLAND_MODE").as_deref() == Ok("system") {
      return Ok(Self::system());
    }
    let paths = if let Some(root) = Self::workspace_root() {
      let mut paths = Self::from_home(&root)?;
      paths.config = paths.data.join("config");
      paths
    } else {
      Self::installed_user()?
    };
    config_directory_exists(&paths.config)?;
    Ok(paths)
  }

  fn workspace_root() -> Option<PathBuf> {
    let workspace = std::env::var_os("ISOS_SOURCE_ROOT").map(PathBuf::from);
    let compiled_root = Path::new(env!("CARGO_MANIFEST_DIR"))
      .parent()
      .and_then(Path::parent);
    workspace.or_else(|| {
      compiled_root
        .filter(|root| {
          std::env::current_exe().is_ok_and(|path| path.starts_with(root.join("target")))
        })
        .map(Path::to_path_buf)
    })
  }

  pub(crate) fn installed_default() -> Result<Self> {
    let paths = Self::installed_user()?;
    config_directory_exists(&paths.config)?;
    Ok(paths)
  }

  fn installed_user() -> Result<Self> {
    let home = std::env::var_os("HOME")
      .map(PathBuf::from)
      .ok_or_else(|| anyhow::anyhow!("HOME is required"))?;
    let data = std::env::var_os("XDG_DATA_HOME")
      .map(PathBuf::from)
      .unwrap_or_else(|| home.join(".local/share"))
      .join("island/isos");
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
      .map(PathBuf::from)
      .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() })))
      .join("isos");
    Ok(Self {
      config: data.join("config"),
      data,
      runtime,
      qualification_projection: None,
    })
  }

  /// Shared diagnostic root; durable owner state stays under each owner.
  pub fn log_base(&self) -> PathBuf {
    if self.data.file_name().is_some_and(|name| name == "isos") {
      self.data.parent().unwrap().join("log")
    } else {
      self.data.join("log")
    }
  }

  pub fn log_state(&self, deployment: &str) -> PathBuf {
    self.data.join("state/logging").join(deployment)
  }

  pub fn node_graph_path(&self, name: &str) -> PathBuf {
    self.bound_graph_file(name).1
  }

  pub(crate) fn bound_graph_file(&self, deployment: &str) -> (String, PathBuf) {
    let pool_name = self.bound_graph_name(deployment);
    let mut path = self.graph_pool_path(&pool_name);
    if fs::symlink_metadata(&path)
      .is_ok_and(|metadata| !metadata.file_type().is_file() || metadata.nlink() != 1)
    {
      path = self.graph_pool_dir().join(".unsafe-graph.nodes.json");
    }
    (pool_name, path)
  }
  pub fn graph_pool_dir(&self) -> PathBuf {
    if self.data.file_name().is_some_and(|name| name == "isos") {
      self.data.parent().unwrap().join("graph-pool")
    } else {
      self.data.join("graph-pool")
    }
  }

  pub fn graph_pool_path(&self, name: &str) -> PathBuf {
    self.graph_pool_dir().join(format!("{name}.nodes.json"))
  }
  pub fn graph_binding_path(&self, name: &str) -> PathBuf {
    self
      .config
      .join("deployments")
      .join(format!("{name}.graph.json"))
  }
  pub(crate) fn default_graph_name(&self) -> &'static str {
    "demo"
  }
  pub fn bound_graph_name(&self, name: &str) -> String {
    let binding = self.graph_binding_path(name);
    match fs::symlink_metadata(&binding) {
      Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
        return self.default_graph_name().to_owned();
      }
      Ok(metadata) if metadata.file_type().is_file() && metadata.nlink() == 1 => {}
      _ => return "__invalid_binding__".to_owned(),
    }
    fs::read(binding)
      .ok()
      .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
      .and_then(|value| value["pool_name"].as_str().map(str::to_owned))
      .filter(|value| valid_graph_name(value))
      .unwrap_or_else(|| "__invalid_binding__".to_owned())
  }
  pub fn bind_graph(&self, deployment: &str, pool_name: &str) -> Result<()> {
    ensure!(valid_graph_name(pool_name), "invalid graph pool name");
    self.preflight_graph_binding(deployment)?;
    let mut binding = serde_json::json!({"pool_name":pool_name});
    if let Some(revision) = self.pool_revision(pool_name) {
      binding["revision"] = serde_json::json!(revision);
    }
    atomic_write(
      &self.graph_binding_path(deployment),
      &serde_json::to_vec(&binding)?,
    )
  }
  pub fn preflight_graph_binding(&self, deployment: &str) -> Result<()> {
    ensure!(valid_graph_name(deployment), "invalid deployment name");
    let directory = self.config.join("deployments");
    match fs::symlink_metadata(&directory) {
      Ok(metadata) => ensure!(
        metadata.file_type().is_dir(),
        "unsafe graph binding directory"
      ),
      Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
        fs::create_dir(&directory)?;
      }
      Err(error) => return Err(error.into()),
    }
    match fs::symlink_metadata(self.graph_binding_path(deployment)) {
      Ok(metadata) => ensure!(
        metadata.file_type().is_file() && metadata.nlink() == 1,
        "unsafe graph binding"
      ),
      Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
      Err(error) => return Err(error.into()),
    }
    Ok(())
  }
  pub fn generated(&self, name: &str) -> PathBuf {
    self.data.join("state/generated").join(name)
  }
  pub fn owner_data(&self, owner: &str) -> PathBuf {
    self.data.parent().unwrap_or(&self.data).join(owner)
  }
  pub fn owner_runtime(&self, owner: &str) -> PathBuf {
    if self.runtime.ends_with("island/isos") {
      return self.runtime.parent().unwrap_or(&self.runtime).join(owner);
    }
    self.owner_data(owner).join("run")
  }
  #[cfg(test)]
  pub fn prepare_owner_runtime(&self, owner: &str) -> Result<()> {
    let directory = self.owner_runtime(owner);
    fs::create_dir_all(&directory).with_context(|| format!("create {}", directory.display()))?;
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))?;
    Ok(())
  }
  pub fn socket(&self) -> PathBuf {
    self.runtime.join("manager.sock")
  }

  pub(crate) fn prepare_legacy_graph_pool(&self) -> Result<()> {
    let legacy = self.config.join("graph-pool");
    if legacy != self.graph_pool_dir() && optional_metadata(&legacy)?.is_some() {
      self.prepare()?;
    }
    Ok(())
  }

  pub fn prepare(&self) -> Result<()> {
    if let Some(parent) = self.data.parent() {
      fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
      fs::set_permissions(parent, fs::Permissions::from_mode(0o700))?;
    }
    for dir in [&self.config, &self.data, &self.runtime] {
      fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
      fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    self.migrate_graph_pool()?;
    self.recover_graph_bindings()?;
    Ok(())
  }

  fn migrate_graph_pool(&self) -> Result<()> {
    use std::os::fd::AsRawFd;
    let legacy = self.config.join("graph-pool");
    let destination = self.graph_pool_dir();
    if legacy == destination {
      return Ok(());
    }
    if legacy_pool_files(&legacy)?.is_empty() {
      match fs::remove_dir(&legacy) {
        Ok(()) => fs::File::open(&self.config)?.sync_all()?,
        Err(error)
          if matches!(
            error.kind(),
            std::io::ErrorKind::DirectoryNotEmpty | std::io::ErrorKind::NotFound
          ) => {}
        Err(error) => return Err(error.into()),
      }
      return Ok(());
    }

    // Serialize with manager graph writers before inspecting the migration plan.
    let lock = fs::OpenOptions::new()
      .create(true)
      .read(true)
      .write(true)
      .truncate(false)
      .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
      .mode(0o600)
      .open(self.runtime.join("manager.lock"))?;
    ensure!(
      lock.metadata()?.is_file() && lock.metadata()?.nlink() == 1,
      "unsafe graph pool migration lock"
    );
    ensure!(
      unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0,
      "graph pool migration lock unavailable; retry when manager graph operations are idle"
    );
    let files = legacy_pool_files(&legacy)?;
    if files.is_empty() {
      return Ok(());
    }
    if let Some(metadata) = optional_metadata(&destination)? {
      ensure!(
        metadata.file_type().is_dir(),
        "unsafe graph pool destination directory"
      );
    }
    for filename in &files {
      let source = legacy.join(filename);
      let target = destination.join(filename);
      migration_file(&source)?;
      if optional_metadata(&target)?.is_some() {
        ensure!(
          same_pool_file(&source, &target)?,
          "graph pool migration conflict: {}",
          filename.to_string_lossy()
        );
      }
    }

    match fs::DirBuilder::new().mode(0o700).create(&destination) {
      Ok(()) => {}
      Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
        ensure!(
          fs::symlink_metadata(&destination)?.file_type().is_dir(),
          "unsafe graph pool destination directory"
        );
      }
      Err(error) => return Err(error.into()),
    }
    for filename in &files {
      let source = legacy.join(filename);
      let target = destination.join(filename);
      if optional_metadata(&target)?.is_none() {
        let mut temporary = tempfile::NamedTempFile::new_in(&destination)?;
        std::io::copy(&mut migration_file(&source)?, temporary.as_file_mut())?;
        temporary.as_file().sync_all()?;
        if let Err(error) = temporary.persist_noclobber(&target)
          && error.error.kind() != std::io::ErrorKind::AlreadyExists
        {
          return Err(error.error.into());
        }
      }
      ensure!(
        same_pool_file(&source, &target)?,
        "graph pool migration conflict: {}",
        filename.to_string_lossy()
      );
      migration_file(&target)?.sync_all()?;
    }
    fs::File::open(&destination)?.sync_all()?;
    fs::File::open(destination.parent().unwrap())?.sync_all()?;
    for filename in &files {
      let source = legacy.join(filename);
      let target = destination.join(filename);
      ensure!(
        same_pool_file(&source, &target)?,
        "graph pool migration conflict: {}",
        filename.to_string_lossy()
      );
      fs::remove_file(source)?;
    }
    fs::File::open(&legacy)?.sync_all()?;
    match fs::remove_dir(&legacy) {
      Ok(()) => fs::File::open(&self.config)?.sync_all()?,
      Err(error) if error.kind() == std::io::ErrorKind::DirectoryNotEmpty => {}
      Err(error) => return Err(error.into()),
    }
    Ok(())
  }

  fn recover_graph_bindings(&self) -> Result<()> {
    let directory = self.config.join("deployments");
    if !directory.exists() {
      return Ok(());
    }
    ensure!(
      fs::symlink_metadata(&directory)?.file_type().is_dir(),
      "unsafe deployment binding directory"
    );
    use std::os::fd::AsRawFd;
    let lock_path = self.config.join(".graph-binding-recovery.lock");
    let lock = fs::OpenOptions::new()
      .create(true)
      .read(true)
      .write(true)
      .truncate(false)
      .custom_flags(libc::O_NOFOLLOW)
      .mode(0o600)
      .open(&lock_path)?;
    ensure!(
      lock.metadata()?.is_file() && lock.metadata()?.nlink() == 1,
      "unsafe graph binding recovery lock"
    );
    ensure!(
      unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } == 0,
      "graph binding recovery lock unavailable"
    );
    let pool = self.graph_pool_dir();
    if !fs::symlink_metadata(&pool).is_ok_and(|metadata| metadata.file_type().is_dir()) {
      return Ok(());
    }
    let mut missing = Vec::new();
    for entry in fs::read_dir(directory)? {
      let filename = entry?.file_name();
      let Some(deployment) = filename
        .to_str()
        .and_then(|name| name.strip_suffix(".graph.json"))
      else {
        continue;
      };
      if !self.has_missing_graph_binding(deployment) {
        continue;
      }
      let binding = fs::read(self.graph_binding_path(deployment))?;
      let binding: serde_json::Value = serde_json::from_slice(&binding)?;
      if let Some(revision) = binding["revision"].as_str() {
        missing.push((deployment.to_owned(), revision.to_owned()));
      }
    }
    if missing.is_empty() {
      return Ok(());
    }

    let mut revisions = BTreeMap::new();
    for entry in fs::read_dir(&pool)? {
      let entry = entry?;
      let filename = entry.file_name();
      let Some(name) = filename
        .to_str()
        .and_then(|name| name.strip_suffix(".nodes.json"))
      else {
        continue;
      };
      if let Some(revision) = self.pool_revision(name) {
        revisions
          .entry(revision)
          .or_insert_with(Vec::new)
          .push(name.to_owned());
      }
    }
    for (deployment, revision) in missing {
      if let Some([name]) = revisions.get(&revision).map(Vec::as_slice) {
        self.bind_graph(&deployment, name)?;
      }
    }
    Ok(())
  }

  fn pool_revision(&self, name: &str) -> Option<String> {
    if !valid_graph_name(name) {
      return None;
    }
    let bytes = crate::domain::graph::graph_apply::read_pool(self, name).ok()?;
    crate::domain::graph::graph_contract::parse(&bytes)
      .ok()
      .map(|graph| graph.revision)
  }

  pub(crate) fn has_missing_graph_binding(&self, deployment: &str) -> bool {
    valid_graph_name(deployment)
      && fs::symlink_metadata(self.graph_binding_path(deployment))
        .is_ok_and(|metadata| metadata.file_type().is_file() && metadata.nlink() == 1)
      && {
        let bound = self.bound_graph_name(deployment);
        bound != "__invalid_binding__"
          && fs::symlink_metadata(self.graph_pool_path(&bound))
            .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
      }
  }
}

fn optional_metadata(path: &Path) -> Result<Option<fs::Metadata>> {
  match fs::symlink_metadata(path) {
    Ok(metadata) => Ok(Some(metadata)),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
    Err(error) => Err(error.into()),
  }
}

fn legacy_pool_files(directory: &Path) -> Result<Vec<std::ffi::OsString>> {
  let Some(metadata) = optional_metadata(directory)? else {
    return Ok(Vec::new());
  };
  ensure!(
    metadata.file_type().is_dir(),
    "unsafe legacy graph pool directory"
  );
  let mut files = Vec::new();
  for entry in fs::read_dir(directory)? {
    let filename = entry?.file_name();
    let supported = filename.to_str().is_some_and(|name| {
      name
        .strip_suffix(".nodes.json")
        .is_some_and(valid_graph_name)
        || name
          .strip_prefix("web-ui-")
          .and_then(|name| name.strip_suffix(".json"))
          .is_some_and(valid_graph_name)
    });
    if supported {
      files.push(filename);
    }
  }
  files.sort();
  Ok(files)
}

fn migration_file(path: &Path) -> Result<fs::File> {
  let file = fs::OpenOptions::new()
    .read(true)
    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
    .open(path)
    .with_context(|| format!("open graph pool migration file {}", path.display()))?;
  let metadata = file.metadata()?;
  ensure!(
    metadata.is_file() && metadata.nlink() == 1,
    "unsafe graph pool migration file {}",
    path.display()
  );
  Ok(file)
}

fn same_pool_file(source: &Path, target: &Path) -> Result<bool> {
  let mut source = migration_file(source)?;
  let mut target = migration_file(target)?;
  let mut remaining = source.metadata()?.len();
  if target.metadata()?.len() != remaining {
    return Ok(false);
  }
  let mut left = [0; 8192];
  let mut right = [0; 8192];
  while remaining > 0 {
    let count = remaining.min(left.len() as u64) as usize;
    source.read_exact(&mut left[..count])?;
    target.read_exact(&mut right[..count])?;
    if left[..count] != right[..count] {
      return Ok(false);
    }
    remaining -= count as u64;
  }
  Ok(source.read(&mut left)? == 0 && target.read(&mut right)? == 0)
}

fn valid_graph_name(value: &str) -> bool {
  !value.is_empty()
    && value.len() <= 48
    && value
      .bytes()
      .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

pub fn deployment_name(cli: Option<String>) -> String {
  cli
    .or_else(|| std::env::var("ISOS_DEPLOYMENT").ok())
    .unwrap_or_else(|| "default".into())
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
  let parent = path
    .parent()
    .ok_or_else(|| anyhow::anyhow!("path has no parent"))?;
  fs::create_dir_all(parent)?;
  fs::set_permissions(parent, fs::Permissions::from_mode(0o700))?;
  let temporary = parent.join(format!(
    ".{}.{}.tmp",
    path.file_name().unwrap().to_string_lossy(),
    std::process::id()
  ));
  let mut file = fs::OpenOptions::new()
    .create_new(true)
    .write(true)
    .mode(0o600)
    .open(&temporary)
    .with_context(|| format!("create {}", temporary.display()))?;
  let result = (|| {
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&temporary, path)?;
    Ok::<_, anyhow::Error>(())
  })();
  if result.is_err() {
    let _ = fs::remove_file(&temporary);
  }
  result
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn logging_detail_and_launch_policy_are_resolved_and_validated_before_runtime() {
    let root = Path::new("/checkout");
    let defaults = config_values("", root).unwrap();
    assert_eq!(defaults["ISOS_LOG_LEVEL"], "info");
    assert_eq!(defaults["ISOS_LOG_DETAIL"], "standard");
    assert_eq!(defaults["ISOS_LOG_REPLACE"], "true");
    assert_eq!(defaults["ISOS_LOG_FLOW_INTERVAL_MS"], "1000");
    let archive=config_values("[logging]\nreplace=false\ndetail='verbose'\nflow_interval_ms=5000\nkeep_launches=2\nmax_total_bytes=65536\n",root).unwrap();
    assert_eq!(archive["ISOS_LOG_REPLACE"], "false");
    assert_eq!(archive["ISOS_LOG_DETAIL"], "verbose");
    for invalid in [
      "detail='unknown'",
      "flow_interval_ms=99",
      "flow_interval_ms=60001",
      "keep_launches=0",
      "max_total_bytes=1",
      "replace='false'",
    ] {
      assert!(
        config_values(&format!("[logging]\n{invalid}\n"), root).is_err(),
        "{invalid}"
      );
    }
  }

  #[test]
  fn unified_launch_selection_preserves_other_settings_and_comments() {
    let source = "# operator note\n[logging]\nlevel = 'info'\n";
    let changed = source_with_mode(source, "dev").unwrap();
    assert!(changed.starts_with(source));
    let product = source_with_mode(&changed, "product").unwrap();
    assert!(product.starts_with(source));
    assert_eq!(
      toml::from_str::<toml::Value>(&product).unwrap()["launch"]["mode"].as_str(),
      Some("product")
    );
    assert_eq!(product.matches("[launch]").count(), 1);
    let empty = source_with_mode(
      "# note\n[launch] # chosen later\n# keep this\n[logging]\nlevel='debug'\n",
      "dev",
    )
    .unwrap();
    assert!(empty.contains("# keep this"));
    assert!(empty.contains("[logging]\nlevel='debug'"));
    assert!(source_with_mode("[broken", "dev").is_err());
    assert!(source_with_mode("[launch]\nunknown=true\n", "dev").is_err());
    assert!(source_with_mode("[launch]\nmode=1\n", "dev").is_err());
    assert!(source_with_mode(source, "other").is_err());
  }

  #[test]
  fn owner_paths_are_separate_in_portable_and_system_modes() {
    let portable = Paths::from_home(Path::new("/opt/island")).unwrap();
    assert_eq!(portable.data, Path::new("/opt/island/data/isos"));
    assert_eq!(portable.runtime, Path::new("/opt/island/data/isos/run"));
    assert_eq!(portable.owner_data("ei"), Path::new("/opt/island/data/ei"));
    assert_eq!(
      portable.owner_runtime("eos"),
      Path::new("/opt/island/data/eos/run")
    );
    assert!(Paths::from_home(Path::new("relative")).is_err());

    let system = Paths::system();
    assert_eq!(system.data, Path::new("/var/lib/island/isos"));
    assert_eq!(system.runtime, Path::new("/run/island/isos"));
    assert_eq!(system.owner_data("ei"), Path::new("/var/lib/island/ei"));
    assert_eq!(system.owner_runtime("eos"), Path::new("/run/island/eos"));
    let xdg_runtime = Paths {
      runtime: PathBuf::from("/tmp/custom-session/island/isos"),
      ..portable
    };
    assert_eq!(
      xdg_runtime.owner_runtime("eos"),
      Path::new("/tmp/custom-session/island/eos")
    );
  }

  #[test]
  fn owner_runtime_is_created_only_when_selected() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(temp.path()).unwrap();
    paths.prepare().unwrap();
    let eos_runtime = paths.owner_runtime("eos");
    assert!(!eos_runtime.exists());
    paths.prepare_owner_runtime("eos").unwrap();
    assert_eq!(
      fs::symlink_metadata(eos_runtime)
        .unwrap()
        .permissions()
        .mode()
        & 0o777,
      0o700
    );
  }
  #[test]
  fn process_overrides_are_validated_after_toml_defaults() {
    let values = config_values(
      "[server]\nhttp_port=16000\nui_port=16001\n",
      Path::new("/tmp/isos-source"),
    )
    .unwrap();
    let mut effective = values.clone();
    effective.insert("ISOS_HTTP_PORT".into(), "37125".into());
    validate_effective_values(&effective).unwrap();
    effective.insert("ISOSUI_PORT".into(), "37125".into());
    assert!(validate_effective_values(&effective).is_err());
    effective.insert("ISOSUI_PORT".into(), "80".into());
    assert!(validate_effective_values(&effective).is_err());
    effective.insert("ISOSUI_PORT".into(), "37126".into());
    effective.insert("ISOS_LOG_LEVEL".into(), "verbose".into());
    assert!(validate_effective_values(&effective).is_err());
  }
  #[test]
  fn config_toml_maps_settings_and_rejects_invalid_values() {
    let root = Path::new("/tmp/isos-source");
    let values = config_values("[server]\nhttp_port=16000\n[paths]\nui_repo='../IsosUI'\n[logging]\ndefault_source='all'\nlevel='warn'\nmax_bytes=262144\nbackups=2\n", root).unwrap();
    assert_eq!(values["ISOS_HTTP_PORT"], "16000");
    assert_eq!(values["ISOSUI_REPO_PATH"], "/tmp/isos-source/../IsosUI");
    assert_eq!(values["ISOS_LOG_DEFAULT_SOURCE"], "all");
    assert_eq!(values["ISOS_LOG_BACKUPS"], "2");
    assert_eq!(values["ISOS_LOG_LEVEL"], "warn");
    let selected = config_without_env_overrides(values, |key| key == "ISOS_LOG_LEVEL");
    assert!(!selected.contains_key("ISOS_LOG_LEVEL"));
    assert_eq!(selected["ISOS_HTTP_PORT"], "16000");
    assert!(config_values("[server]\nhttp_port=80\n", root).is_err());
    assert!(config_values("[unknown]\nvalue=1\n", root).is_err());
    assert!(config_values("[logging]\nlevel='verbose'\n", root).is_err());
    assert!(config_values("[logging]\ndefault_source='../bad'\n", root).is_err());
    assert!(config_values("[logging]\nmax_sources=9\n", root).is_err());
    let defaults = StopBudget::from_deployment(&DeploymentConfig::default()).unwrap();
    assert_eq!(
      (defaults.timeout_ms, defaults.eos_grace_ms),
      (30_000, 20_000)
    );
    let error = config_values("[deployment]\nstop_timeout_ms=4999\n", root).unwrap_err();
    let diagnostic = error.downcast_ref::<StopBudgetDiagnostic>().unwrap();
    assert_eq!(diagnostic.path, "/deployment/stop_timeout_ms");
    let error = config_values(
      "[deployment]\nstop_timeout_ms=5000\neos_stop_grace_ms=3000\n",
      root,
    )
    .unwrap_err();
    let diagnostic = error.downcast_ref::<StopBudgetDiagnostic>().unwrap();
    assert_eq!(diagnostic.path, "/deployment/eos_stop_grace_ms");
    assert_eq!(
      runtime_config_path(Some(std::ffi::OsStr::new("/tmp/custom.toml"))).unwrap(),
      Path::new("/tmp/custom.toml")
    );
    assert!(runtime_config_path(Some(std::ffi::OsStr::new("custom.toml"))).is_err());
    for source in ["", "# Defaults are implemented by each owning consumer.\n"] {
      let parsed = config_values(source, root).unwrap();
      for key in ["ISOSUI_REPO_PATH", "ISOS_AETHER_BIN_DIR"] {
        if let Some(path) = parsed.get(key) {
          assert!(Path::new(path).is_absolute());
        }
      }
    }
  }

  #[test]
  fn commented_note_uses_typed_runtime_defaults() {
    let note = include_str!("../../../../config/isos.toml");
    assert!(toml::from_str::<toml::Table>(note).unwrap().is_empty());
    let root = Path::new("/tmp/isos-source");
    let from_note = config_values(note, root).unwrap();
    assert_eq!(from_note, config_values("", root).unwrap());
    assert_eq!(from_note["ISOS_HTTP_PORT"], "17000");
    assert!(!from_note.contains_key("ISOSUI_PORT"));
    assert_eq!(from_note["ISOS_LOG_LEVEL"], "info");
    assert_eq!(from_note["ISOS_LOG_MAX_BYTES"], "8388608");
    assert_eq!(from_note["ISOS_STOP_TIMEOUT_MS"], "30000");
  }

  #[test]
  fn selected_config_overrides_defaults_without_copying_comments() {
    let dir = tempfile::tempdir().unwrap();
    let selected = dir.path().join("selected.toml");
    fs::write(&selected, "# local note\n[server]\nhttp_port = 17123\n").unwrap();
    let merged = merged_config_source(&selected, true).unwrap();
    let values = config_values(&merged, dir.path()).unwrap();
    assert_eq!(values["ISOS_HTTP_PORT"], "17123");
    assert!(!values.contains_key("ISOSUI_PORT"));
    assert_eq!(values["ISOS_LOG_LEVEL"], "info");
    assert!(!merged.contains("local note"));
    fs::remove_file(&selected).unwrap();
    assert!(merged_config_source(&selected, true).is_err());
    assert!(merged_config_source(&selected, false).is_ok());
  }

  #[test]
  fn shared_toml_merge_uses_only_explicit_defaults_and_rejects_malformed_input() {
    let dir = tempfile::tempdir().unwrap();
    let local = dir.path().join("local.toml");
    let defaults = "[ui]\nlocale='en'\ninterface='web'\n";
    let absent = merged_toml_source(&local, false, defaults).unwrap();
    assert_eq!(
      toml::from_str::<toml::Value>(&absent).unwrap()["ui"]["locale"].as_str(),
      Some("en")
    );
    assert!(merged_toml_source(&local, true, defaults).is_err());
    fs::write(&local, "# local override\n[ui]\nlocale='cn'\n").unwrap();
    let selected = merged_toml_source(&local, true, defaults).unwrap();
    let parsed: toml::Value = toml::from_str(&selected).unwrap();
    assert_eq!(parsed["ui"]["locale"].as_str(), Some("cn"));
    assert_eq!(parsed["ui"]["interface"].as_str(), Some("web"));
    assert!(merged_toml_source(&local, true, "invalid = [").is_err());
    fs::write(&local, "invalid = [").unwrap();
    assert!(merged_toml_source(&local, false, defaults).is_err());
  }

  #[test]
  fn commented_config_uses_builtins_and_projects_uncommented_overrides() {
    let dir = tempfile::tempdir().unwrap();
    let selected = dir.path().join("isos.toml");
    fs::write(&selected, include_str!("../../../../config/isos.toml")).unwrap();
    let merged = merged_config_source(&selected, true).unwrap();
    let values = config_values(&merged, dir.path()).unwrap();
    assert_eq!(values["ISOS_HTTP_PORT"], "17000");
    assert!(!values.contains_key("ISOSUI_PORT"));
    assert!(!values.contains_key("RESOURCE_ROOT"));
    let parsed: toml::Table = toml::from_str(&merged).unwrap();
    assert!(!parsed.contains_key("ui"));
    assert!(!parsed.contains_key("install"));
    fs::write(
      &selected,
      "[server]\nhttp_port=17123\n[ui]\nlocale='cn'\n[install]\nchannel='prerelease'\n",
    )
    .unwrap();
    let merged = merged_config_source(&selected, true).unwrap();
    assert_eq!(
      config_values(&merged, dir.path()).unwrap()["ISOS_HTTP_PORT"],
      "17123"
    );
    fs::write(&selected, "[unknown]\nvalue=true\n").unwrap();
    assert!(merged_config_source(&selected, true).is_err());
    fs::write(&selected, "[server]\nunknown=true\n").unwrap();
    assert!(config_values(&merged_config_source(&selected, true).unwrap(), dir.path()).is_err());
  }

  #[test]
  fn package_host_inputs_are_generic_absolute_paths() {
    let root = Path::new("/tmp/isos-source");
    let values = config_values("[package_host_inputs]\nSIM_ROOT='/opt/simulator'\n", root).unwrap();
    assert_eq!(values["SIM_ROOT"], "/opt/simulator");
    for key in [
      "ISOS_HOME",
      "ISLAND_PREFIX",
      "EI_PYTHON",
      "lower",
      "BAD-DASH",
    ] {
      let source = format!("[package_host_inputs]\n{key}='/opt/simulator'\n");
      assert!(config_values(&source, root).is_err(), "accepted {key}");
    }
    assert!(config_values("[package_host_inputs]\nSIM_ROOT='relative'\n", root).is_err());
  }

  #[test]
  fn ei_paths_resolve_against_repository() {
    let root = Path::new("/tmp/isos-source");
    let values = config_values(
      "[paths]\nei_bin_dir='bin/ei'\nei_defaults_dir='etc/ei'\n",
      root,
    )
    .unwrap();
    assert_eq!(values["ISOS_EI_BIN_DIR"], "/tmp/isos-source/bin/ei");
    assert_eq!(values["ISOS_EI_DEFAULTS_DIR"], "/tmp/isos-source/etc/ei");
  }

  #[test]
  fn shipped_factory_defaults_resolve_to_checkout_directory() {
    let crate_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let values = config_values("", crate_root).unwrap();
    let selected = Path::new(&values["ISOS_EI_FACTORY_DEFAULTS_DIR"]);
    assert_eq!(
      selected.canonicalize().unwrap(),
      crate_root.join("../../config").canonicalize().unwrap()
    );
  }

  #[test]
  fn migrates_legacy_graph_layout_and_binding_exactly() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(temp.path()).unwrap();
    let legacy = paths.config.join("graph-pool");
    let graph = include_bytes!("../../../../data/graph-pool/demo.nodes.json");
    let layout = b"{\n  \"layout\": true\n}\n";
    assert_eq!(paths.graph_pool_dir(), temp.path().join("data/graph-pool"));
    paths.prepare().unwrap();
    atomic_write(&paths.graph_pool_path("demo"), graph).unwrap();
    paths.bind_graph("default", "demo").unwrap();
    let binding = fs::read(paths.graph_binding_path("default")).unwrap();
    fs::create_dir_all(&legacy).unwrap();
    fs::rename(
      paths.graph_pool_path("demo"),
      legacy.join("demo.nodes.json"),
    )
    .unwrap();
    atomic_write(&legacy.join("web-ui-demo.json"), layout).unwrap();
    paths.prepare().unwrap();
    assert_eq!(fs::read(paths.graph_pool_path("demo")).unwrap(), graph);
    assert_eq!(
      fs::read(paths.graph_pool_dir().join("web-ui-demo.json")).unwrap(),
      layout
    );
    assert_eq!(
      fs::read(paths.graph_binding_path("default")).unwrap(),
      binding
    );
    assert!(!legacy.exists());
    paths.prepare().unwrap();
  }

  #[test]
  fn preflights_all_legacy_graph_conflicts_before_copying() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(temp.path()).unwrap();
    let legacy = paths.config.join("graph-pool");
    atomic_write(&legacy.join("a.nodes.json"), b"first").unwrap();
    atomic_write(&legacy.join("z.nodes.json"), b"legacy").unwrap();
    atomic_write(&paths.graph_pool_path("z"), b"current").unwrap();
    assert!(
      paths
        .prepare()
        .unwrap_err()
        .to_string()
        .contains("migration conflict")
    );
    assert!(!paths.graph_pool_path("a").exists());
    assert_eq!(fs::read(legacy.join("a.nodes.json")).unwrap(), b"first");
    assert_eq!(fs::read(legacy.join("z.nodes.json")).unwrap(), b"legacy");
    assert_eq!(fs::read(paths.graph_pool_path("z")).unwrap(), b"current");
  }

  #[test]
  fn deduplicates_legacy_pool_files_and_leaves_unrelated_files() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(temp.path()).unwrap();
    let legacy = paths.config.join("graph-pool");
    atomic_write(&legacy.join("demo.nodes.json"), b"same").unwrap();
    atomic_write(&paths.graph_pool_path("demo"), b"same").unwrap();
    atomic_write(&legacy.join("README.md"), b"notes").unwrap();
    paths.prepare().unwrap();
    assert!(!legacy.join("demo.nodes.json").exists());
    assert_eq!(fs::read(legacy.join("README.md")).unwrap(), b"notes");
    assert_eq!(fs::read(paths.graph_pool_path("demo")).unwrap(), b"same");
    paths.prepare().unwrap();
  }

  #[test]
  fn rejects_unsafe_legacy_pool_files() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(temp.path()).unwrap();
    let legacy = paths.config.join("graph-pool");
    fs::create_dir_all(&legacy).unwrap();
    let outside = temp.path().join("outside.json");
    fs::write(&outside, b"private").unwrap();
    std::os::unix::fs::symlink(&outside, legacy.join("demo.nodes.json")).unwrap();
    assert!(paths.prepare().is_err());
    assert!(!paths.graph_pool_path("demo").exists());
    assert_eq!(fs::read(outside).unwrap(), b"private");
  }

  #[test]
  fn discovers_renamed_graph_by_exact_revision() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let graph = include_bytes!("../../../../data/graph-pool/demo.nodes.json");
    paths.prepare().unwrap();
    let original = paths.graph_pool_path("original");
    atomic_write(&original, graph).unwrap();
    paths.bind_graph("default", "original").unwrap();
    paths.bind_graph("other", "missing").unwrap();
    fs::rename(&original, paths.graph_pool_path("relocated")).unwrap();
    paths.prepare().unwrap();
    assert_eq!(paths.bound_graph_name("default"), "relocated");
    assert_eq!(fs::read(paths.node_graph_path("default")).unwrap(), graph);
    assert_eq!(paths.bound_graph_name("other"), "missing");
  }

  #[test]
  fn recovery_requires_the_revision_recorded_in_the_binding() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let graph = include_bytes!("../../../../data/graph-pool/demo.nodes.json");
    paths.prepare().unwrap();
    atomic_write(&paths.graph_pool_path("relocated"), graph).unwrap();
    paths.bind_graph("default", "missing").unwrap();
    let revision = paths.pool_revision("relocated").unwrap();
    atomic_write(
      &paths.generated("default").join("selection.json"),
      &serde_json::to_vec(&serde_json::json!({
        "entries": {revision: {"kind":"v2"}}
      }))
      .unwrap(),
    )
    .unwrap();
    paths.prepare().unwrap();
    assert_eq!(paths.bound_graph_name("default"), "missing");
  }

  #[test]
  fn ambiguous_discovery_leaves_binding_available_for_selection() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let graph = include_bytes!("../../../../data/graph-pool/demo.nodes.json");
    paths.prepare().unwrap();
    let original = paths.graph_pool_path("original");
    atomic_write(&original, graph).unwrap();
    paths.bind_graph("default", "original").unwrap();
    fs::remove_file(&original).unwrap();
    atomic_write(&paths.graph_pool_path("copy-a"), graph).unwrap();
    atomic_write(&paths.graph_pool_path("copy-b"), graph).unwrap();
    paths.prepare().unwrap();
    assert!(paths.has_missing_graph_binding("default"));
    assert_eq!(paths.bound_graph_name("default"), "original");
  }

  #[test]
  fn malformed_binding_does_not_select_demo() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    atomic_write(&paths.graph_binding_path("default"), b"not json").unwrap();
    assert_eq!(paths.bound_graph_name("default"), "__invalid_binding__");
    assert_ne!(
      paths.node_graph_path("default"),
      paths.graph_pool_path("demo")
    );
  }
}
