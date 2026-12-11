#![cfg(target_os = "linux")]

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
  fs,
  net::TcpListener,
  path::{Path, PathBuf},
  process::{Child, Command, Output, Stdio},
  thread,
  time::{Duration, Instant},
};

#[path = "support/python_checker.rs"]
mod python_checker;
#[path = "support/check_execution_failures.rs"]
mod check_execution_failures;
#[path = "support/check_reuse.rs"]
mod check_reuse;

const PIN: &str = "test/reference@1.0.0";
const CONFIG_TEMPLATE: &str = "[package]\nid = 'test/reference'\n";
const APPROVED: &[u8] = b"approved fixture\n";
const MODIFIED: &[u8] = b"modified fixture\n";
const CHECKER_SOURCE: &str = r#"
#include <unistd.h>

#include <fstream>
#include <stdexcept>
#include <string>

#include "isos_package_check.hpp"

int main() {
  using namespace isos::package_check;
  return serve_stdio([](const Request& request) {
    if (request.protocol != "isos.package-check@v2" || !request.inputs ||
        !request.at("/host/reference") || access("/etc/passwd", F_OK) == 0 ||
        access(HOST_REFERENCE, F_OK) == 0) {
      throw std::runtime_error("unexpected request or sandbox");
    }
    const auto& input = request.inputs->at("sample");
    if (input.path != "/inputs/sample" || std::ofstream(input.path, std::ios::app)) {
      throw std::runtime_error("unexpected or writable input mount");
    }
    std::ifstream sample(input.path);
    std::string content;
    if (!std::getline(sample, content)) throw std::runtime_error("missing fixture input");
    if (content == "approved fixture" && input.sha256 == APPROVED_DIGEST) {
      return Reply{Status::Ok, "Reference file accepted"};
    }
    if (content != "modified fixture" || input.sha256 != MODIFIED_DIGEST) {
      throw std::runtime_error("incorrect input snapshot");
    }
    return Reply{Status::Error, std::string("Reference file rejected ") + HOST_REFERENCE +
        " token=fixture-credential", "/host/reference"};
  });
}
"#;

fn digest(bytes: impl AsRef<[u8]>) -> String {
  hex::encode(Sha256::digest(bytes))
}

fn manager(home: &Path) -> Command {
  let mut command = Command::new(env!("CARGO_BIN_EXE_isos"));
  command
    .env("HOME", home)
    .env("ISOS_HOME", home)
    .env_remove("ISOS_CONFIG")
    .env_remove("ISOS_DEPLOYMENT")
    .env_remove("ISOS_MODE")
    .env_remove("ISOS_PROFILE");
  command
}

fn success(output: Output) -> Vec<u8> {
  assert!(
    output.status.success(),
    "stdout={} stderr={}",
    String::from_utf8_lossy(&output.stdout),
    String::from_utf8_lossy(&output.stderr),
  );
  output.stdout
}

fn fixture_package(root: &Path, reference: &Path) -> PathBuf {
  let bundle = root.join("fixture-package");
  fs::create_dir(&bundle).unwrap();
  let source = root.join("checker.cpp");
  fs::write(&source, CHECKER_SOURCE).unwrap();
  let executable = bundle.join("check");
  success(
    Command::new(std::env::var_os("CXX").unwrap_or_else(|| "c++".into()))
      .args(["-std=c++17", "-static", "-Wall", "-Wextra", "-Werror", "-I"])
      .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/eos-node-interface/include"))
      .arg(format!(
        "-DHOST_REFERENCE={}",
        json!(reference.to_str().unwrap())
      ))
      .arg(format!("-DAPPROVED_DIGEST={}", json!(digest(APPROVED))))
      .arg(format!("-DMODIFIED_DIGEST={}", json!(digest(MODIFIED))))
      .arg(&source)
      .arg("-o")
      .arg(&executable)
      .output()
      .unwrap(),
  );

  write_descriptor(
    &bundle,
    "0.3.0",
    json!({
      "entrypoint":"check", "sha256":digest(fs::read(&executable).unwrap()),
      "inputs":[{"id":"sample", "section":"host", "field":"reference"}]
    }),
  );
  bundle
}

fn write_descriptor(bundle: &Path, schema: &str, check: Value) {
  let text = json!({"en":"Test configuration", "cn":"测试配置"});
  let descriptor = json!({
    "contract":"isos.package-config@v1", "schema_version":schema, "check":check,
    "sections":[
      {"id":"package", "label":text, "description":text, "fields":[
        {"name":"id", "type":"string", "required":true, "label":text, "description":text}
      ]},
      {"id":"host", "label":text, "description":text, "fields":[
        {"name":"reference", "type":"file", "required":true, "label":text, "description":text}
      ]}
    ]
  })
  .to_string();
  fs::write(bundle.join("descriptor.json"), &descriptor).unwrap();
  fs::write(bundle.join("package.toml"), CONFIG_TEMPLATE).unwrap();
  let release = json!({
    "contract":"isos.package@v1", "schema_version":"0.2.3", "id":"test/reference",
    "kind":"component", "version":"1.0.0", "source_commit":"a".repeat(40),
    "assets":[{"os":std::env::consts::OS, "arch":std::env::consts::ARCH,
      "url":"https://github.com/test/reference/releases/download/v1.0.0/asset.tgz",
      "size_bytes":1, "sha256":"b".repeat(64)}],
    "package_config":{"descriptor":"descriptor.json", "template":"package.toml",
      "descriptor_sha256":digest(descriptor), "template_sha256":digest(CONFIG_TEMPLATE)},
    "node_contributions":{}
  });
  fs::write(bundle.join("release.json"), release.to_string()).unwrap();
}

struct RunningManager(Child);

impl Drop for RunningManager {
  fn drop(&mut self) {
    let _ = self.0.kill();
    let _ = self.0.wait();
  }
}

fn start_manager(
  mut command: Command,
  timeout: Duration,
) -> (RunningManager, reqwest::blocking::Client, String) {
  let api_port = TcpListener::bind("127.0.0.1:0")
    .unwrap()
    .local_addr()
    .unwrap()
    .port();
  let mut server = RunningManager(
    command
      .args(["serve", "--no-ui"])
      .env("ISOS_HTTP_PORT", api_port.to_string())
      .stdout(Stdio::null())
      .spawn()
      .unwrap(),
  );
  let client = reqwest::blocking::Client::builder()
    .timeout(timeout)
    .no_proxy()
    .build()
    .unwrap();
  let api = format!("http://127.0.0.1:{api_port}/api/isos/v1");
  let deadline = Instant::now() + Duration::from_secs(10);
  while client.get(format!("{api}/system/version")).send().is_err() {
    assert!(Instant::now() < deadline, "manager did not become ready");
    assert!(server.0.try_wait().unwrap().is_none(), "manager exited");
    thread::sleep(Duration::from_millis(25));
  }
  (server, client, api)
}

#[test]
#[ignore = "requires bubblewrap user namespaces and a static C++17 toolchain"]
fn package_check_files_cli_preserves_only_the_exact_selected_file_receipt() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  let manager = || {
    let mut command = manager(home);
    command
      .env_remove("ISOS_LOG_DIR")
      .env("ISOS_LOG_LEVEL", "info")
      .env("ISOS_LOG_DETAIL", "standard")
      .env("ISOS_LOG_REPLACE", "false");
    command
  };
  let reference = home.join("operator-reference.txt");
  fs::write(&reference, APPROVED).unwrap();
  let bundle = fixture_package(home, &reference);
  let link = || {
    manager()
      .args(["pkg", "link", "test/reference", "1.0.0"])
      .arg(&bundle)
      .output()
      .unwrap()
  };
  let draft_content = format!(
    "{CONFIG_TEMPLATE}[host]\nreference = {}\n",
    json!(reference.to_str().unwrap()),
  );
  let template = bundle.join("package.toml");
  let manifest = bundle.join("release.json");
  let valid_manifest = fs::read(&manifest).unwrap();
  let mut invalid_manifest: Value = serde_json::from_slice(&valid_manifest).unwrap();
  invalid_manifest["package_config"]["template_sha256"] = json!(digest(&draft_content));
  fs::write(&template, &draft_content).unwrap();
  fs::write(&manifest, invalid_manifest.to_string()).unwrap();
  assert!(!link().status.success());
  let installed = success(manager().args(["pkg", "list", "--json"]).output().unwrap());
  assert_eq!(
    serde_json::from_slice::<Value>(&installed).unwrap(),
    json!([])
  );
  fs::write(&template, CONFIG_TEMPLATE).unwrap();
  fs::write(&manifest, valid_manifest).unwrap();
  success(link());

  let draft = home.join("operator-draft.toml");
  fs::write(&draft, &draft_content).unwrap();
  let output = success(
    manager()
      .args(["pkg", "config", "check", PIN])
      .arg(&draft)
      .output()
      .unwrap(),
  );
  let result: Value = serde_json::from_slice(&output).unwrap();
  assert_eq!(result["package_check"]["state"], "passed");
  assert_eq!(
    result["package_check"]["message"],
    "Reference file accepted"
  );
  assert_eq!(fs::read(&reference).unwrap(), APPROVED);

  success(
    manager()
      .args(["pkg", "config", "import", PIN])
      .arg(&draft)
      .args(["--revision", &digest(CONFIG_TEMPLATE)])
      .output()
      .unwrap(),
  );
  let graph = json!({
    "version":"0.2.1", "robots":{"r":{"name":"Robot"}},
    "eos_instances":{"primary":{"robot_id":"r"}},
    "nodes":{"isos/process/service/reference":{
      "node_type":"isos.process.service.reference@v0.1",
      "package":{"id":"test/reference", "version":"1.0.0"}
    }},
    "requirements":{"isos_min_inclusive":"0.2.2", "isos_max_exclusive":"0.2.3",
      "packages":{"test/reference":"1.0.0"}}
  })
  .to_string();
  let graph_pool = home.join("config/graph-pool");
  fs::create_dir_all(&graph_pool).unwrap();
  fs::write(graph_pool.join("file-check.nodes.json"), &graph).unwrap();
  let graph_revision = digest(&graph);

  let (_server, client, api) = start_manager(manager(), Duration::from_secs(2));
  let status = || {
    let body: Value = client
      .get(format!("{api}/packages/config/check-status"))
      .query(&[
        ("id", "test/reference"),
        ("version", "1.0.0"),
        ("graph", "file-check"),
        ("graph_revision", &graph_revision),
      ])
      .send()
      .unwrap()
      .json()
      .unwrap();
    assert_eq!(body["ok"], true, "{body}");
    assert_eq!(body["data"]["config_revision"], digest(&draft_content));
    body["data"]["state"].as_str().unwrap().to_owned()
  };
  let check = || {
    manager()
      .args([
        "pkg",
        "config",
        "check",
        PIN,
        "--graph",
        "file-check",
        "--graph-revision",
        &graph_revision,
      ])
      .output()
      .unwrap()
  };
  assert_eq!(status(), "unchecked");
  let accepted: Value = serde_json::from_slice(&success(check())).unwrap();
  assert_eq!(accepted["package_check"]["state"], "passed");
  assert_eq!(status(), "checked");

  fs::write(&reference, MODIFIED).unwrap();
  assert_eq!(status(), "unchecked");
  let rejected = check();
  assert!(!rejected.status.success());
  let result: Value = serde_json::from_slice(&rejected.stdout).unwrap();
  assert_eq!(result["package_check"]["state"], "rejected");
  let sanitized_message = "Reference file rejected <redacted-path> token=<redacted>";
  assert_eq!(result["package_check"]["message"], sanitized_message);
  assert_eq!(result["diagnostics"][0]["message"], sanitized_message);
  assert_eq!(result["package_check"]["path"], "/host/reference");
  assert_eq!(status(), "unchecked");

  let http_result: Value = client
    .post(format!("{api}/packages/config/check"))
    .json(&json!({
      "schema_version":"0.1.0", "id":"test/reference", "version":"1.0.0",
      "toml":draft_content,
    }))
    .send()
    .unwrap()
    .error_for_status()
    .unwrap()
    .json()
    .unwrap();
  assert_eq!(http_result["data"], result);

  let history = |id: &str| {
    let result: Value = client
      .get(format!("{api}/packages/config/check-history"))
      .query(&[("id", id), ("version", "1.0.0")])
      .send()
      .unwrap()
      .error_for_status()
      .unwrap()
      .json()
      .unwrap();
    assert_eq!(result["ok"], true, "{result}");
    result["data"]["entries"].clone()
  };
  let http_entries = history("test/reference");
  let cli_history: Value = serde_json::from_slice(&success(
    manager()
      .args(["pkg", "config", "history", PIN])
      .output()
      .unwrap(),
  ))
  .unwrap();
  assert_eq!(cli_history["entries"], http_entries);
  let entries = http_entries.as_array().unwrap();
  assert_eq!(entries.len(), 4);
  let receipt = entries[0]["receipt_sha256"].as_str().unwrap();
  assert_eq!(receipt.len(), 64);
  for (entry, (scope, state, message)) in entries.iter().zip([
    ("draft", "rejected", sanitized_message),
    ("selection", "rejected", sanitized_message),
    ("selection", "passed", "Reference file accepted"),
    ("draft", "passed", "Reference file accepted"),
  ]) {
    assert_eq!(entry["scope"], scope);
    assert_eq!(entry["state"], state);
    assert_eq!(entry["message"], message);
    assert_eq!(entry["receipt_sha256"], receipt);
    assert!(entry["timestamp"].is_string());
  }
  assert_eq!(history("9fbf16f8-d28f-4d28-9b0a-bc3ba0d6cc36"), json!([]));
  for path in [
    "data/log/latest/isos.jsonl",
    "data/isos/state/logging/default/package_config_checked.jsonl",
  ] {
    let log_text = fs::read_to_string(home.join(path)).unwrap();
    assert!(log_text.contains(sanitized_message));
    assert!(!log_text.contains("fixture-credential"));
    assert!(!log_text.contains("operator-reference.txt"));
  }

  fs::write(&reference, APPROVED).unwrap();
  assert_eq!(status(), "checked");
}
