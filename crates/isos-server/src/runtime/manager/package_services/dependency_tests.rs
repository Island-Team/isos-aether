//! Loopback fixtures at the verified package service supervisor boundary.

use super::*;

const DEPLOYMENT: &str = "service-order";
const RUN_ID: &str = "service-order-run";
const REVISION: &str = "127e9bf159558cbb9847c289a1d13375052b74b9cc7dc4fc4fdf7c8953ef232a";
const PACKAGE: &str = "test/service-order";
const VERSION: &str = "0.2.1";
const PROVIDER: &str = "z-provider";
const DEPENDENT: &str = "a-dependent";
const NODE_TYPE: &str = "eos.hardware.service_order.fixture@v0.2";

const SERVICE: &str = r#"#!/usr/bin/python3
import json
import os
import signal
import socket
import struct
import sys

name, address, events, mode = sys.argv[1:]
generation = os.environ['ISOS_PACKAGE_GENERATION']

def record(event):
    with open(events, 'a', encoding='utf-8') as stream:
        stream.write(f'{name}:{event}\n')

def stop(_signum, _frame):
    record('stop')
    raise SystemExit(0)

signal.signal(signal.SIGTERM, stop)
record('start')
attempts = 0
rejected = False
with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as listener:
    listener.bind(address)
    listener.listen()
    while True:
        client, _ = listener.accept()
        with client, client.makefile('rb') as request:
            size, payload_size = struct.unpack('<II', request.read(8))
            assert payload_size == 0
            value = json.loads(request.read(size))
            assert value['op'] == 'health'
            assert value['node'] == name
            assert value['generation_id'] == generation
            attempts += 1
            accepted = mode == 'healthy' or (mode.isdecimal() and attempts <= int(mode))
            if accepted and attempts == 1:
                record('health')
            elif not accepted and not rejected:
                record('rejected')
                rejected = True
            reply = json.dumps({
                'version': '2.0.0', 'id': value['id'], 'ok': accepted,
                'accepted': accepted, 'generation_id': generation,
                'features': ['strict-socket-v1'],
            }).encode()
            client.sendall(struct.pack('<II', len(reply), 0) + reply)
"#;

struct Fixture {
  _temp: tempfile::TempDir,
  paths: config::Paths,
  package: VerifiedPackage,
  events: PathBuf,
}

impl Fixture {
  fn new(dependent_mode: &str) -> Self {
    Self::with_provider("healthy", dependent_mode)
  }

  fn with_provider(provider_mode: &str, dependent_mode: &str) -> Self {
    let temp = tempfile::tempdir().unwrap();
    let paths = config::Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let bundle = temp.path().join("bundle");
    fs::create_dir(&bundle).unwrap();
    let script = bundle.join("service.py");
    fs::write(&script, SERVICE).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let events = temp.path().join("service-events");
    let label = json!({"en":"Fixture","cn":"测试"});
    let descriptor = serde_json::to_vec(&json!({
      "contract":"isos.package-config@v1","schema_version":"0.1.0",
      "sections":[
        {"id":"package","label":label,"description":label,"fields":[
          {"name":"id","type":"string","required":true,"label":label,"description":label}
        ]},
        {"id":"host","label":label,"description":label,"fields":[]},
        {"id":format!("services.{DEPENDENT}"),"label":label,"description":label,"fields":[]},
        {"id":format!("services.{PROVIDER}"),"label":label,"description":label,"fields":[]}
      ]
    }))
    .unwrap();
    let template = format!(
      "[package]\nid = {PACKAGE:?}\n[host]\n[services.{DEPENDENT}]\n[services.{PROVIDER}]\n"
    );
    let digest = |bytes: &[u8]| hex::encode(Sha256::digest(bytes));
    fs::write(bundle.join("descriptor.json"), &descriptor).unwrap();
    fs::write(bundle.join("package.toml"), &template).unwrap();
    let platform = crate::domain::registry::release::Platform::current();
    let service = |id: &str, mode: &str, dependencies: &[&str]| {
      json!({"id":format!("{id}-service"),"entrypoint":"service.py",
        "args":[id,"${socket}",events,mode],"config_service_type":id,
        "node_types":[NODE_TYPE],"depends_on":dependencies})
    };
    let manifest = json!({
      "contract":"isos.package@v1","schema_version":"0.2.1","id":PACKAGE,
      "kind":"component","version":VERSION,"source_commit":"a".repeat(40),
      "assets":[{"os":platform.os,"arch":platform.arch,
        "url":"https://github.com/test/service-order/releases/download/v0.2.1/fixture.tar.gz",
        "size_bytes":1,"sha256":"b".repeat(64)}],
      "package_config":{"descriptor":"descriptor.json","descriptor_sha256":digest(&descriptor),
        "template":"package.toml","template_sha256":digest(template.as_bytes())},
      "node_contributions":{"runtime_services":[
        service(DEPENDENT, dependent_mode, &["z-provider-service"]),
        service(PROVIDER, provider_mode, &[]),
      ]}
    });
    fs::write(bundle.join("release.json"), manifest.to_string()).unwrap();
    packages::link_with_manifest(&paths, PACKAGE, VERSION, &bundle, None).unwrap();
    let package = packages::verify(&paths, PACKAGE, VERSION).unwrap();
    Self {
      _temp: temp,
      paths,
      package,
      events,
    }
  }

  fn graph(providers: &[&str]) -> Value {
    let nodes = providers
      .iter()
      .map(|instance| {
        (
          instance.to_string(),
          json!({"node_type":NODE_TYPE,"adapter":{
            "package":{"id":PACKAGE,"version":VERSION},
            "settings":{"service_instance":instance,"device_id":instance}
          }}),
        )
      })
      .collect::<serde_json::Map<String, Value>>();
    json!({"cores":{"eos":{"layers":{"hardware":{"groups":{"fixture":{"nodes":nodes}}}}}}})
  }

  fn start(&self, graph: &Value) -> Result<Value> {
    start_candidate_services(
      &self.paths,
      DEPLOYMENT,
      DEPLOYMENT,
      graph,
      RUN_ID,
      REVISION,
      std::slice::from_ref(&self.package),
    )
  }

  fn trace(&self) -> Vec<String> {
    fs::read_to_string(&self.events)
      .unwrap()
      .lines()
      .map(str::to_owned)
      .collect()
  }
}

impl Drop for Fixture {
  fn drop(&mut self) {
    let _ = stop_candidate_services(&self.paths, DEPLOYMENT, RUN_ID, REVISION);
  }
}

#[test]
fn service_dependencies_wait_for_provider_and_stop_in_reverse_order() {
  let fixture = Fixture::new("healthy");
  let mut graph = Fixture::graph(&[DEPENDENT, PROVIDER]);
  let nodes = graph
    .pointer_mut("/cores/eos/layers/hardware/groups/fixture/nodes")
    .unwrap();
  nodes["same-provider"] = nodes[PROVIDER].clone();
  let handoff = fixture.start(&graph).unwrap();
  let receipt = read(&fixture.paths, DEPLOYMENT).unwrap().unwrap();
  assert_eq!(
    receipt
      .children
      .iter()
      .map(|child| child.instance.as_str())
      .collect::<Vec<_>>(),
    [PROVIDER, DEPENDENT]
  );
  for child in &receipt.children {
    assert!(alive(child));
    let entry = &handoff[format!("eos/hardware/fixture/{}", child.instance)];
    assert_eq!(entry["package"]["id"], PACKAGE);
    assert_eq!(entry["service_generation"], child.generation);
  }
  assert_eq!(
    handoff["eos/hardware/fixture/same-provider"],
    handoff[format!("eos/hardware/fixture/{PROVIDER}")]
  );
  stop_candidate_services(&fixture.paths, DEPLOYMENT, RUN_ID, REVISION).unwrap();
  assert_eq!(
    fixture.trace(),
    [
      "z-provider:start",
      "z-provider:health",
      "a-dependent:start",
      "a-dependent:health",
      "a-dependent:stop",
      "z-provider:stop",
    ]
  );
  assert!(
    receipt
      .children
      .iter()
      .all(|child| !alive(child) && !child.socket.exists())
  );
  assert!(read(&fixture.paths, DEPLOYMENT).unwrap().is_none());
}

#[test]
fn missing_service_provider_is_rejected_before_spawning() {
  let fixture = Fixture::new("healthy");
  let error = fixture.start(&Fixture::graph(&[DEPENDENT])).unwrap_err();
  assert!(
    error.to_string().contains("z-provider-service"),
    "{error:#}"
  );
  assert!(!fixture.events.exists());
  assert!(!path(&fixture.paths, DEPLOYMENT).exists());
}

#[test]
fn apply_checks_service_dependencies_within_each_eos_owner() {
  use crate::domain::graph::{
    graph_apply::{ApplyError, apply_new, check_service_dependencies},
    graph_contract::SAVED_VERSION,
    multi_eos::MULTI_VERSION,
    requirements,
  };

  let fixture = Fixture::new("healthy");
  let projection = Fixture::graph(&[DEPENDENT, PROVIDER]);
  let selection = &projection["cores"]["eos"]["layers"]["hardware"]["groups"]["fixture"]["nodes"];
  let mut graph = json!({
    "version":MULTI_VERSION,
    "robots":{"robot":{"name":"Fixture"}},
    "eos_instances":{"primary":{"robot_id":"robot"},"other":{"robot_id":"robot"}},
    "nodes":{
      "eos/primary/hardware/service_order/dependent":selection[DEPENDENT],
      "eos/other/hardware/service_order/provider":selection[PROVIDER]
    }
  });
  let packages = std::slice::from_ref(&fixture.package);
  let error = check_service_dependencies(&graph, packages).unwrap_err();
  assert_eq!(error.code, "package_service_dependency_invalid");
  assert_eq!(error.path, "/eos_instances/primary");
  assert!(error.message.contains("z-provider-service"));
  let mut saved = graph.clone();
  saved["version"] = json!(SAVED_VERSION);
  saved["eos_instances"]
    .as_object_mut()
    .unwrap()
    .remove("other");
  saved["nodes"]
    .as_object_mut()
    .unwrap()
    .remove("eos/other/hardware/service_order/provider");
  requirements::refresh(&mut saved).unwrap();
  let Err(ApplyError::Diagnostic(error)) = apply_new(&fixture.paths, DEPLOYMENT, saved, "") else {
    panic!("Apply must reject the missing package service provider at graph admission");
  };
  assert_eq!(error.code, "package_service_dependency_invalid");
  assert_eq!(error.path, "/eos_instances/primary");
  assert!(!fixture.paths.node_graph_path(DEPLOYMENT).exists());
  let nodes = graph["nodes"].as_object_mut().unwrap();
  let provider = nodes
    .remove("eos/other/hardware/service_order/provider")
    .unwrap();
  nodes.insert(
    "eos/primary/hardware/service_order/provider".into(),
    provider,
  );
  check_service_dependencies(&graph, packages).unwrap();
  assert!(!fixture.events.exists());
  assert!(!path(&fixture.paths, DEPLOYMENT).exists());
}

#[test]
fn lost_provider_health_blocks_spawn_or_owner_handoff() {
  for (provider_mode, expected) in [
    (
      "1",
      &[
        "z-provider:start",
        "z-provider:health",
        "z-provider:rejected",
        "z-provider:stop",
      ][..],
    ),
    (
      "2",
      &[
        "z-provider:start",
        "z-provider:health",
        "a-dependent:start",
        "a-dependent:health",
        "z-provider:rejected",
        "a-dependent:stop",
        "z-provider:stop",
      ][..],
    ),
  ] {
    let fixture = Fixture::with_provider(provider_mode, "healthy");
    let error = fixture
      .start(&Fixture::graph(&[DEPENDENT, PROVIDER]))
      .unwrap_err();
    assert!(error.to_string().contains("lost readiness"), "{error:#}");
    assert_eq!(fixture.trace(), expected);
    assert!(read(&fixture.paths, DEPLOYMENT).unwrap().is_none());
  }
}

#[test]
fn dependent_health_failure_rolls_back_both_services() {
  let fixture = Fixture::new("reject");
  let error = fixture
    .start(&Fixture::graph(&[DEPENDENT, PROVIDER]))
    .unwrap_err();
  assert!(error.to_string().contains("health timed out"), "{error:#}");
  assert_eq!(
    fixture.trace(),
    [
      "z-provider:start",
      "z-provider:health",
      "a-dependent:start",
      "a-dependent:rejected",
      "a-dependent:stop",
      "z-provider:stop",
    ]
  );
  assert!(
    !short_socket(
      &fixture.paths,
      DEPLOYMENT,
      RUN_ID,
      &format!("{PACKAGE}@{VERSION}/{PROVIDER}")
    )
    .unwrap()
    .exists()
  );
  assert!(
    !short_socket(
      &fixture.paths,
      DEPLOYMENT,
      RUN_ID,
      &format!("{PACKAGE}@{VERSION}/{DEPENDENT}")
    )
    .unwrap()
    .exists()
  );
  assert!(read(&fixture.paths, DEPLOYMENT).unwrap().is_none());
}
