//! Package configuration belongs to a deployment, while service children belong to an EOS owner.
use super::{config, package_services};
use crate::domain::{packages, registry::release::Platform};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, os::unix::fs::PermissionsExt};

#[test]
fn eos_service_namespaces_share_deployment_config_without_shadow_copies() {
  let temp = tempfile::tempdir().unwrap();
  let paths = config::Paths {
    config: temp.path().join("config"),
    data: temp.path().join("data"),
    runtime: temp.path().join("run"),
    qualification_projection: None,
  };
  paths.prepare().unwrap();
  let source = temp.path().join("bundle");
  fs::create_dir(&source).unwrap();
  let worker = source.join("worker");
  fs::write(
    &worker,
    r#"#!/usr/bin/env python3
import json, os, socket, struct, sys
server = socket.socket(socket.AF_UNIX)
server.bind(sys.argv[1])
server.listen()
print(os.environ['CONFIG_MARKER'], flush=True)
def read_exact(stream, size):
  data = b''
  while len(data) < size:
    chunk = stream.recv(size - len(data))
    if not chunk:
      raise EOFError()
    data += chunk
  return data
while True:
  stream, _ = server.accept()
  with stream:
    size, payload = struct.unpack('<II', read_exact(stream, 8))
    request = json.loads(read_exact(stream, size))
    assert payload == 0 and request['node'] == 'base-0'
    reply = json.dumps({'version': '2.0.0', 'id': request['id'], 'ok': True,
      'accepted': True, 'generation_id': os.environ['ISOS_PACKAGE_GENERATION'],
      'features': ['strict-socket-v1']}).encode()
    stream.sendall(struct.pack('<II', len(reply), 0) + reply)
"#,
  )
  .unwrap();
  fs::set_permissions(&worker, fs::Permissions::from_mode(0o755)).unwrap();
  let text = json!({"en":"Configuration", "cn":"配置"});
  let descriptor = serde_json::to_vec(&json!({
    "contract":"isos.package-config@v1", "schema_version":"0.1.0",
    "sections":[
      {"id":"package", "label":text, "description":text, "fields":[
        {"name":"id", "type":"string", "required":true, "label":text, "description":text}]},
      {"id":"host", "label":text, "description":text, "fields":[]},
      {"id":"services.native", "label":text, "description":text, "fields":[
        {"name":"marker", "type":"string", "required":true, "label":text, "description":text}]}
    ]
  }))
  .unwrap();
  let template = "[package]\nid = 'test/service'\n[host]\n[services.native]\nmarker = 'template'\n";
  fs::write(source.join("descriptor.json"), &descriptor).unwrap();
  fs::write(source.join("package.toml"), template).unwrap();
  let platform = Platform::current();
  let release = json!({
    "contract":"isos.package@v1", "schema_version":"0.2.1", "id":"test/service",
    "kind":"component", "version":"0.2.1", "source_commit":"a".repeat(40),
    "assets":[{"os":platform.os, "arch":platform.arch,
      "url":"https://github.com/test/service/releases/download/v0.2.1/bundle.tar.gz",
      "size_bytes":1, "sha256":"b".repeat(64)}],
    "package_config":{"descriptor":"descriptor.json",
      "descriptor_sha256":hex::encode(Sha256::digest(&descriptor)), "template":"package.toml",
      "template_sha256":hex::encode(Sha256::digest(template.as_bytes()))},
    "node_contributions":{"runtime_services":[{
      "id":"native", "entrypoint":"worker", "args":["${socket}"],
      "config_service_type":"native", "node_types":["eos.hardware.base.device@v0.2"],
      "environment":[{"name":"CONFIG_MARKER", "value":"${config.service.marker}"}]
    }]}
  });
  fs::write(
    source.join("release.json"),
    serde_json::to_vec(&release).unwrap(),
  )
  .unwrap();
  packages::link_with_manifest(&paths, "test/service", "0.2.1", &source, None).unwrap();
  let initial = packages::package_config::show(&paths, "default", "test/service", "0.2.1").unwrap();
  let saved = packages::package_config::save(
    &paths,
    "default",
    "test/service",
    "0.2.1",
    &initial.revision,
    &template.replace("'template'", "'deployment-value'"),
  )
  .unwrap();
  let verified = vec![packages::verify(&paths, "test/service", "0.2.1").unwrap()];
  let graph = json!({"cores":{"eos":{"layers":{"hardware":{"groups":{"base":{"nodes":{
    "drive":{"node_type":"eos.hardware.base.device@v0.2", "adapter":{
      "package":{"id":"test/service", "version":"0.2.1"},
      "settings":{"service_instance":"native", "device_id":"base-0"}}}
  }}}}}}}});
  let revision = "c".repeat(64);
  let owners = ["default-eos-primary", "default-eos-secondary"];
  // Always stop real stub children, including when a later assertion fails.
  struct Cleanup<'a>(&'a config::Paths, &'a str, &'a str);
  impl Drop for Cleanup<'_> {
    fn drop(&mut self) {
      let _ = package_services::stop_candidate_services(self.0, self.1, "run-config", self.2);
    }
  }
  let mut guards = Vec::new();
  let mut sockets = Vec::new();
  for owner in owners {
    let handoff = package_services::start_candidate_services(
      &paths,
      owner,
      "default",
      &graph,
      "run-config",
      &revision,
      &verified,
    )
    .unwrap();
    guards.push(Cleanup(&paths, owner, &revision));
    let route = &handoff["eos/hardware/base/drive"];
    assert_eq!(route["config_digest"], saved.revision);
    sockets.push(route["socket_path"].clone());
    let receipt: Value = serde_json::from_slice(
      &fs::read(paths.runtime.join(format!("{owner}.package-services.json"))).unwrap(),
    )
    .unwrap();
    assert_eq!(receipt["children"][0]["config_digest"], saved.revision);
    let stdout = receipt["children"][0]["stdout"].as_str().unwrap();
    assert_eq!(
      fs::read_to_string(stdout).unwrap().trim(),
      "deployment-value"
    );
    assert!(!paths.data.join("state/package-config").join(owner).exists());
  }
  assert_ne!(sockets[0], sockets[1]);
  assert!(!paths.runtime.join("default.package-services.json").exists());
  drop(guards);
  for owner in owners {
    assert!(
      !paths
        .runtime
        .join(format!("{owner}.package-services.json"))
        .exists()
    );
  }
  for socket in sockets {
    assert!(!std::path::Path::new(socket.as_str().unwrap()).exists());
  }
}
