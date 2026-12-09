//! Isolated candidate replay through the selected owner boundary.

pub(super) mod composition;
mod ei_worker;
mod eos_pool_route;
mod eos_software;
mod isos_endpoints;
mod isos_ui;
mod software;
pub(super) use ei_worker::ei_evidence;
pub(super) use eos_software::eos_software_evidence;
pub(super) use isos_ui::isos_ui_evidence;

use super::{Release, digest, verify, verified_adapter_library};
use crate::{
  app::config::{self, Paths},
  domain::{
    graph::{single_core, graph_contract, multi_eos},
    launch,
  },
  runtime::process::core_bins,
};

pub(super) fn qualification_name(graph: &Value) -> Result<String> {
  let revision =
    graph_contract::revision(&serde_json::to_vec_pretty(&qualification_graph(graph)?)?);
  Ok(format!("pkg_{}", &revision[..12]))
}
/// Apply and run identity use canonical saved bytes, never the expanded reader view.
pub(super) fn qualification_graph(graph: &Value) -> Result<Value> {
  if graph.get("eos_instances").is_some()
    && matches!(graph["version"].as_str(), Some("0.3.1" | "0.2.1"))
  {
    Ok(graph_contract::to_flat(&graph_contract::to_internal(
      graph,
    )?)?)
  } else {
    Ok(graph.clone())
  }
}

fn service_owner(graph: &Value) -> Result<(String, Value)> {
  ensure!(
    graph.get("eos_instances").is_some()
      && matches!(graph["version"].as_str(), Some("0.3.1" | "0.2.1")),
    "service qualification requires a multi-EOS saved graph"
  );
  let saved = qualification_graph(graph)?;
  let instances = saved["eos_instances"]
    .as_object()
    .context("candidate has no EOS instances")?;
  ensure!(
    instances.len() == 1,
    "service qualification requires exactly one EOS instance per graph"
  );
  let id = instances
    .keys()
    .next()
    .context("candidate has no EOS instance")?;
  Ok((
    format!("eos-{id}"),
    multi_eos::eos_owner_projection(&graph_contract::to_internal(&saved)?, id)?,
  ))
}

use anyhow::{Context, Result, ensure};
use eos_pool_route::contract::SourceKind;
use serde_json::{Value, json};
use std::{
  cell::Cell,
  collections::{BTreeMap, BTreeSet},
  fs,
  io::{Read, Write},
  net::Shutdown,
  os::unix::net::UnixStream,
  path::{Path, PathBuf},
  process::{Child, Command, Stdio},
  thread,
  time::{Duration, Instant},
};

fn selected_hardware<'a>(eos: &'a Value, release: &Release) -> Result<Vec<(String, &'a Value)>> {
  let groups = eos
    .pointer("/cores/eos/layers/hardware/groups")
    .and_then(Value::as_object)
    .context("candidate graph has no EOS hardware")?;
  let mut hardware = Vec::new();
  for (group, entry) in groups {
    let Some(nodes) = entry["nodes"].as_object() else {
      continue;
    };
    for (id, node) in nodes {
      if node["adapter"]["package"]["id"] == release.id
        && node["adapter"]["package"]["version"] == release.version
      {
        hardware.push((format!("eos/hardware/{group}/{id}"), node));
      }
    }
  }
  Ok(hardware)
}

fn service_devices<'a>(
  hardware: &[(String, &'a Value)],
  release: &Release,
) -> Result<BTreeMap<&'a str, BTreeSet<&'a str>>> {
  let contributions = release
    .node_contributions
    .as_ref()
    .context("release has no node contributions")?;
  let mut devices = BTreeMap::<&str, BTreeSet<&str>>::new();
  for (_, node) in hardware {
    let instance = node
      .pointer("/adapter/settings/service_instance")
      .and_then(Value::as_str)
      .context("package hardware node lacks service_instance")?;
    let node_type = node["node_type"]
      .as_str()
      .context("hardware node lacks type")?;
    let device_id = node
      .pointer("/adapter/settings/device_id")
      .and_then(Value::as_str)
      .context("package hardware node lacks device_id")?;
    ensure!(
      contributions
        .runtime_services
        .iter()
        .any(|service| service.config_service_type == instance
          && service.node_types.iter().any(|ty| ty == node_type)),
      "undeclared service or hardware node type {instance}/{node_type}"
    );
    ensure!(
      devices.entry(instance).or_default().insert(device_id),
      "duplicate package device {instance}/{device_id}"
    );
  }
  ensure!(
    !devices.is_empty(),
    "candidate graph selects no checked package hardware"
  );
  for (&instance, selected) in &devices {
    let preset = contributions
      .node_sets
      .iter()
      .find(|set| set.id == instance)
      .with_context(|| format!("runtime service {instance} has no matching node preset"))?;
    let expected = preset
      .nodes
      .iter()
      .map(|node| {
        node
          .profile
          .pointer("/adapter/settings/device_id")
          .and_then(Value::as_str)
          .context("preset node has no device ID")
      })
      .collect::<Result<BTreeSet<_>>>()?;
    ensure!(
      *selected == expected,
      "candidate graph must select every device in {instance} preset exactly once"
    );
  }
  Ok(devices)
}

/// Every selected service must be declared by the exact package release.
pub(super) fn selected_service_instances(
  graphs: &[PathBuf],
  release: &Release,
) -> Result<Vec<String>> {
  let mut selected = BTreeSet::new();
  for graph in graphs {
    let graph: Value = crate::runtime::process::normalize_source(&fs::read_to_string(graph)?)?;
    let (_, eos) = service_owner(&graph)?;
    selected.extend(
      service_devices(&selected_hardware(&eos, release)?, release)?
        .into_keys()
        .map(str::to_owned),
    );
  }
  ensure!(
    !selected.is_empty(),
    "candidate graphs select no runtime services"
  );
  Ok(selected.into_iter().collect())
}

struct ReplayOwners(crate::runtime::owners::owner_services::SharedOwners);
impl Drop for ReplayOwners {
  fn drop(&mut self) {
    self
      .0
      .lock()
      .expect("owner supervisor poisoned")
      .shutdown_owned();
  }
}
struct StopGuard<'a> {
  paths: &'a Paths,
  name: &'a str,
  armed: bool,
}
impl Drop for StopGuard<'_> {
  fn drop(&mut self) {
    if self.armed {
      let _ = crate::runtime::manager::owner_deployment::stop(self.paths, self.name);
    }
  }
}

struct ServiceStopGuard<'a> {
  paths: &'a Paths,
  name: &'a str,
  run_id: &'a str,
  revision: &'a str,
  armed: bool,
}
impl Drop for ServiceStopGuard<'_> {
  fn drop(&mut self) {
    if self.armed {
      let _ = crate::runtime::manager::package_services::stop_candidate_services(
        self.paths,
        self.name,
        self.run_id,
        self.revision,
      );
    }
  }
}

fn dispatcher_part(eos: &Value, hardware: &str, input: &str) -> Result<(String, String)> {
  let mut selected = None;
  for instance in graph_contract::instances(eos) {
    if instance.node["node_type"] == "eos.dispatcher.parts.part@v0.2" {
      if instance.node["settings"]["hardware_node"] == hardware
        && instance.node["settings"]["hardware_input"] == input
      {
        ensure!(
          selected.is_none(),
          "ambiguous Dispatcher owner for {hardware}/{input}"
        );
        selected = Some((instance.path.clone(), "command".to_owned()));
      }
      continue;
    }
    if !crate::domain::graph::multi_eos::is_multi_parts_dispatcher(instance.node) {
      continue;
    }
    for part in instance.node["settings"]["parts"]
      .as_array()
      .into_iter()
      .flatten()
    {
      if part["hardware_node"] == hardware && part["hardware_input"] == input {
        ensure!(
          selected.is_none(),
          "ambiguous Dispatcher owner for {hardware}/{input}"
        );
        selected = Some((
          instance.path.clone(),
          part["port"]
            .as_str()
            .context("part port missing")?
            .to_owned(),
        ));
      }
    }
  }
  selected.context(format!("no Dispatcher owner for {hardware}/{input}"))
}

struct Owner {
  child: Child,
  socket: PathBuf,
}
impl Drop for Owner {
  fn drop(&mut self) {
    let _ = self.child.kill();
    let _ = self.child.wait();
    let _ = fs::remove_file(&self.socket);
  }
}

fn exchange(socket: &Path, op: &str, request: &Value) -> Result<Value> {
  let bytes = serde_json::to_vec(request)?;
  ensure!(
    bytes.len() <= 1024 * 1024,
    "owner replay request exceeds 1 MiB"
  );
  let mut stream = UnixStream::connect(socket)?;
  stream.set_read_timeout(Some(Duration::from_secs(5)))?;
  stream.set_write_timeout(Some(Duration::from_secs(5)))?;
  write!(
    stream,
    "POST /v1/{op} HTTP/1.1\r\nHost: owner\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
    bytes.len()
  )?;
  stream.write_all(&bytes)?;
  stream.shutdown(Shutdown::Write)?;
  let mut reply = Vec::new();
  stream.take(20 * 1024 * 1024 + 1).read_to_end(&mut reply)?;
  ensure!(
    reply.len() <= 20 * 1024 * 1024,
    "owner replay reply exceeds 20 MiB"
  );
  let split = reply
    .windows(4)
    .position(|part| part == b"\r\n\r\n")
    .context("owner replay reply has no HTTP body")?
    + 4;
  let head = std::str::from_utf8(&reply[..split])?;
  ensure!(
    ["200", "409", "422", "503"]
      .iter()
      .any(|status| head.starts_with(&format!("HTTP/1.1 {status} "))),
    "owner replay {op} returned unexpected HTTP response"
  );
  Ok(serde_json::from_slice(&reply[split..])?)
}

struct ManagedOwner<'a> {
  socket: &'a Path,
  run_id: &'a str,
  revision: &'a str,
  session: &'a str,
}

impl ManagedOwner<'_> {
  fn matches_run(&self, reply: &Value) -> bool {
    reply["schema_version"] == 1
      && reply["core"] == "eos"
      && reply["run_id"] == self.run_id
      && reply["revision"] == self.revision
  }

  fn exchange(&self, op: &str, mut request: Value) -> Result<Value> {
    let session_field = if op == "status" {
      "session_id"
    } else {
      "core_session_id"
    };
    request["schema_version"] = json!(1);
    request["core"] = json!("eos");
    request["op"] = json!(op);
    request["run_id"] = json!(self.run_id);
    request["revision"] = json!(self.revision);
    request[session_field] = json!(self.session);
    let reply = exchange(self.socket, op, &request)?;
    ensure!(
      reply["ok"] != true || reply[session_field] == self.session,
      "EOS replay {op} did not confirm the selected core session"
    );
    Ok(reply)
  }
}

fn selected_process(graph: &Value, release: &Release) -> Result<(String, String, Value)> {
  let groups = graph
    .pointer("/cores/eos/layers/process/groups")
    .and_then(Value::as_object)
    .context("candidate graph has no EOS package process")?;
  let mut selected = None;
  for (group, entry) in groups {
    let Some(nodes) = entry.get("nodes").and_then(Value::as_object) else {
      continue;
    };
    for (id, node) in nodes {
      if node["package"]["id"] == release.id && node["package"]["version"] == release.version {
        ensure!(
          selected.is_none(),
          "candidate graph selects multiple package processes"
        );
        let ty = node["node_type"]
          .as_str()
          .context("package process type missing")?;
        selected = Some((
          format!("eos/process/{group}/{id}"),
          ty.to_owned(),
          node["settings"].clone(),
        ));
      }
    }
  }
  selected.context("candidate graph does not select checked package process")
}

fn observer_nodes(eos: &Value, release: &Release) -> Result<Vec<String>> {
  let mut nodes = Vec::new();
  if let Some(groups) = eos
    .pointer("/cores/eos/layers/hardware/groups")
    .and_then(Value::as_object)
  {
    for (group, entry) in groups {
      if let Some(instances) = entry.get("nodes").and_then(Value::as_object) {
        for (id, node) in instances {
          if node["adapter"]["package"]["id"] == release.id
            && node["adapter"]["package"]["version"] == release.version
          {
            ensure!(
              node["node_type"] == "eos.hardware.camera.device@v0.2",
              "managed replay does not yet exercise package hardware node eos/hardware/{group}/{id}"
            );
            nodes.push(format!("eos/hardware/{group}/{id}"));
          }
        }
      }
    }
  }
  Ok(nodes)
}

pub(super) fn software_qualification(release: &Release) -> bool {
  software::supported(release)
}

type StopProof<'a> = Box<dyn FnOnce(&Value) -> Result<()> + 'a>;

struct ReplayRun<'a> {
  paths: &'a Paths,
  graph: &'a Value,
  flat: &'a Value,
  verified: super::VerifiedPackage,
  name: String,
  revision: String,
  run_id: String,
  started: Value,
  selected: Value,
  armed: Cell<bool>,
  _owners: ReplayOwners,
}

impl<'a> ReplayRun<'a> {
  fn start(paths: &'a Paths, release: &Release, graph: &'a Value, flat: &'a Value) -> Result<Self> {
    use crate::runtime::{
      manager::owner_deployment,
      owners::{core_setup, owner_services},
    };

    let revision = graph_contract::revision(&serde_json::to_vec_pretty(flat)?);
    let name = format!("pkg_{}", &revision[..12]);
    let applied = graph_contract::read(&paths.node_graph_path(&name))?;
    ensure!(
      applied.revision == revision && &applied.value == graph,
      "candidate graph was not Applied exactly"
    );
    let verified = verify(paths, &release.id, &release.version)?;
    let receipt = verified.receipt_digest()?;
    core_setup::verify_launch_inputs(paths, &name)?;
    let owners = ReplayOwners(owner_services::supervisor(paths));
    let started = owner_deployment::run(paths, &name, Some(&revision), false, &owners.0)
      .context("IsOS manager Run failed for qualification replay")?;
    let mut guard = StopGuard {
      paths,
      name: &name,
      armed: true,
    };
    let run_id = started["run_id"]
      .as_str()
      .context("manager Run has no run ID")?
      .to_owned();
    let selected = owner_deployment::selected(paths, &name)?
      .context("manager replay has no active run receipt")?;
    ensure!(
      started["active_revision"] == revision
        && selected["run_id"] == run_id
        && selected["revision"] == revision
        && selected["package_inventory"]
          .as_array()
          .is_some_and(|slots| slots.iter().any(|slot| {
            slot["id"] == release.id
              && slot["version"] == release.version
              && slot["package_uuid"].is_null()
              && slot["receipt_sha256"] == receipt
          })),
      "qualification Run does not use the Applied graph and exact candidate receipt"
    );
    guard.armed = false;
    drop(guard);
    Ok(Self {
      paths,
      graph,
      flat,
      verified,
      name,
      revision,
      run_id,
      started,
      selected,
      armed: Cell::new(true),
      _owners: owners,
    })
  }

  fn write_started(&self, root: &Path, write_receipt: bool) -> Result<()> {
    software::write_evidence(root, "run.json", &self.started)?;
    if write_receipt {
      software::write_evidence(root, "run-receipt.json", &self.selected)?;
    }
    Ok(())
  }

  fn shared_status(&self, root: &Path, file: &str) -> Result<()> {
    let status = crate::runtime::manager::owner_deployment::status(self.paths, &self.name)?;
    software::write_evidence(root, file, &status)?;
    ensure!(
      status["state"] == "running"
        && status["run_id_state"] == "known"
        && status["run_id"] == self.run_id
        && status["active_revision"] == self.revision
        && status["data_admission_open"] == true
        && status["core_sessions"] == self.selected["core_sessions"],
      "shared qualification owners did not remain ready in the selected run"
    );
    Ok(())
  }

  fn stop(&self) -> Result<Value> {
    let stop = crate::runtime::manager::owner_deployment::stop(self.paths, &self.name)?;
    if self.confirmed(&stop) {
      self.armed.set(false);
    }
    Ok(stop)
  }

  fn confirmed(&self, stop: &Value) -> bool {
    stop["terminal"]["outcome"] == "confirmed" && stop["terminal"]["run_id"] == self.run_id
  }
}

impl Drop for ReplayRun<'_> {
  fn drop(&mut self) {
    if self.armed.get() {
      let _ = crate::runtime::manager::owner_deployment::stop(self.paths, &self.name);
    }
  }
}

enum ReplayKind {
  Hardware { composed: bool },
  Software(software::OwnerLane),
}

impl ReplayKind {
  fn evidence_directory(&self) -> &'static str {
    match self {
      Self::Hardware { .. } => "eos-hardware",
      Self::Software(software::OwnerLane::Ei) => "ei-worker",
      Self::Software(software::OwnerLane::EosSoftware) => "eos-software",
      Self::Software(software::OwnerLane::IsosUi) => "isos-ui",
    }
  }

  fn exercise<'a>(
    &self,
    run: &'a ReplayRun<'_>,
    root: &'a Path,
    shared: bool,
  ) -> Result<StopProof<'a>> {
    match self {
      Self::Hardware { composed } => exercise_hardware(run, root, *composed, shared),
      Self::Software(software::OwnerLane::Ei) => ei_worker::exercise(run, root),
      Self::Software(software::OwnerLane::EosSoftware) => eos_software::exercise(run, root),
      Self::Software(software::OwnerLane::IsosUi) => isos_ui::exercise(run, root),
    }
  }
}

fn replay_selected(
  paths: &Paths,
  release: &Release,
  graph: &Value,
  flat: &Value,
  roles: &[(ReplayKind, PathBuf)],
  shared_root: Option<&Path>,
) -> Result<()> {
  let run = ReplayRun::start(paths, release, graph, flat)?;
  let replay = (|| -> Result<Vec<StopProof<'_>>> {
    if let Some(root) = shared_root {
      run.write_started(root, true)?;
      run.shared_status(root, "status.json")?;
    }
    let mut proofs = Vec::with_capacity(roles.len());
    for (role, root) in roles {
      let write_receipt = !matches!(role, ReplayKind::Hardware { composed: false });
      run.write_started(root, write_receipt)?;
      proofs.push(role.exercise(&run, root, shared_root.is_some())?);
    }
    if let Some(root) = shared_root {
      run.shared_status(root, "before-stop-status.json")?;
    }
    Ok(proofs)
  })();
  let stop = run.stop();
  if let Ok(stop) = &stop {
    for root in roles
      .iter()
      .map(|(_, path)| path.as_path())
      .chain(shared_root)
    {
      software::write_evidence(root, "stop.json", stop)?;
    }
  }
  let proofs = replay?;
  let stop = stop?;
  ensure!(
    run.confirmed(&stop),
    "IsOS manager qualification Stop unconfirmed: {stop}"
  );
  for proof in proofs.into_iter().rev() {
    proof(&stop)?;
  }
  Ok(())
}

fn software_roles(
  flat: &Value,
  release: &Release,
  root: &Path,
) -> Result<Vec<(ReplayKind, PathBuf)>> {
  software::graph_lanes(flat, release)?
    .into_iter()
    .map(|lane| {
      let role = ReplayKind::Software(lane);
      let evidence = if software::mixed(release) {
        root.join(role.evidence_directory())
      } else {
        root.to_path_buf()
      };
      Ok((role, evidence))
    })
    .collect()
}

/// Replays the candidate's selected interfaces against the exact isolated
/// installation and writes the full owner exchanges.
pub(super) fn managed_replay(
  paths: &Paths,
  release: &Release,
  graph_path: &Path,
  output: &Path,
  planned: Option<&composition::GraphPlan>,
) -> Result<()> {
  let root = output.join("managed-replay");
  if let Some(planned) = planned {
    let graph = software::read_graph(graph_path)?;
    let flat = qualification_graph(&graph)?;
    let revision = graph_contract::revision(&serde_json::to_vec_pretty(&flat)?);
    ensure!(
      composition::required(release) && revision == planned.revision,
      "mixed qualification graph differs from the verified replay plan"
    );
    return match planned.role {
      composition::GraphRole::Hardware => {
        let roles = [(
          ReplayKind::Hardware { composed: true },
          root.join("eos-hardware"),
        )];
        replay_selected(paths, release, &graph, &flat, &roles, None)
      }
      composition::GraphRole::Software => {
        for role in software_roles(&flat, release, &root)? {
          replay_selected(paths, release, &graph, &flat, &[role], None)?;
        }
        Ok(())
      }
      composition::GraphRole::Shared => {
        let mut roles = vec![(
          ReplayKind::Hardware { composed: true },
          root.join("eos-hardware"),
        )];
        roles.extend(software_roles(&flat, release, &root)?);
        replay_selected(paths, release, &graph, &flat, &roles, Some(&root))
      }
    };
  }
  ensure!(
    !composition::required(release),
    "mixed qualification requires the verified replay plan"
  );
  if software_qualification(release) {
    let graph = software::read_graph(graph_path)?;
    let flat = qualification_graph(&graph)?;
    for role in software_roles(&flat, release, &root)? {
      replay_selected(paths, release, &graph, &flat, &[role], None)?;
    }
    return Ok(());
  }
  ensure!(
    !software::declares_isos_ui(release),
    "unsupported qualification: IsOS UI replay requires a supported software contribution set and owner-admitted UI declarations"
  );
  if super::uses_managed_qualification(release) {
    ensure!(
      release
        .node_contributions
        .as_ref()
        .is_some_and(|contributions| !contributions.runtime_services.is_empty()),
      "unsupported qualification: this contribution set needs a supported software replay or EOS runtime services with observable package hardware"
    );
    let graph = crate::runtime::process::normalize_source(&fs::read_to_string(graph_path)?)?;
    let flat = qualification_graph(&graph)?;
    return replay_selected(
      paths,
      release,
      &graph,
      &flat,
      &[(ReplayKind::Hardware { composed: false }, root)],
      None,
    );
  }
  let graph: Value = crate::runtime::process::normalize_source(&fs::read_to_string(graph_path)?)?;
  let eos = single_core::owner_projection(&graph, "eos")?;
  let (node_path, node_type, settings) = selected_process(&graph, release)?;
  let package = launch::PackageIdentity {
    id: release.id.clone(),
    version: release.version.clone(),
    store_uuid: None,
  };
  let resolved = launch::resolve(paths, &package, &node_type, &node_path, &settings)?
    .context("selected package process has no verified launch")?;
  let verified = verify(paths, &release.id, &release.version)?;
  let sidecar = verified
    .sidecar
    .context("checked package has no node type sidecar")?;
  let observers = observer_nodes(&eos, release)?;
  ensure!(
    !observers.is_empty(),
    "candidate has no package camera observer to exercise"
  );
  fs::create_dir(&root)?;
  let logs = root.join("logs");
  fs::create_dir(&logs)?;
  let handoff = root.join("package-process.json");
  config::atomic_write(&handoff, &resolved.launch_bytes)?;
  let socket_guard = tempfile::Builder::new().prefix("isos-replay-").tempdir()?;
  let owner_socket = socket_guard.path().join("eos-owner.sock");
  let runtime = core_bins::resolve("aether-runtime")?;
  let profile = core_bins::resolve("aether-profile")?;
  let mut command = Command::new(profile);
  command
    .args(["owner", "--socket"])
    .arg(&owner_socket)
    .arg("--node-types")
    .arg(&sidecar)
    .arg("--package-process")
    .arg(&handoff)
    .envs(resolved.environment)
    .stdin(Stdio::null())
    .stdout(Stdio::from(fs::File::create(
      root.join("owner.stdout.log"),
    )?))
    .stderr(Stdio::from(fs::File::create(
      root.join("owner.stderr.log"),
    )?));
  crate::runtime::logs::configure_child(&mut command, &logs);
  for adapter in &release.adapters {
    let (library, sha) =
      verified_adapter_library(paths, &release.id, &release.version, &adapter.family)?;
    command.arg("--adapter-library").arg(format!(
      "{}={}@{}",
      adapter.family,
      library.display(),
      sha
    ));
  }
  let mut owner = Owner {
    child: command.spawn().context("launch EOS replay owner")?,
    socket: owner_socket,
  };
  let deadline = Instant::now() + Duration::from_secs(5);
  while !owner.socket.exists() {
    ensure!(
      Instant::now() < deadline,
      "EOS replay owner did not become ready"
    );
    ensure!(
      owner.child.try_wait()?.is_none(),
      "EOS replay owner exited during setup"
    );
    thread::sleep(Duration::from_millis(20));
  }
  let revision = digest(&serde_json::to_vec(&graph)?);
  let run_id = "pkg_check_1";
  let packages = json!([{"id":release.id,"version":release.version,
    "path":verified.store,"payload_root":verified.root}]);
  let run = exchange(
    &owner.socket,
    "run",
    &json!({"schema_version":1,"core":"eos","op":"run",
    "run_id":run_id,"revision":revision,"graph":eos,"packages":packages,
    "launch":{"sha256":digest(&fs::read(runtime)?),"args":[],"env":{}}}),
  )?;
  config::atomic_write(&root.join("run.json"), &serde_json::to_vec_pretty(&run)?)?;
  if (run["ok"] != true || run["state"] != "ready")
    && let Ok(stop) = exchange(
      &owner.socket,
      "stop",
      &json!({"schema_version":1,"core":"eos",
      "op":"stop","run_id":run_id,"revision":revision}),
    )
  {
    let _ = config::atomic_write(
      &root.join("stop-after-failed-run.json"),
      &serde_json::to_vec_pretty(&stop)?,
    );
  }
  ensure!(
    run["ok"] == true && run["state"] == "ready",
    "EOS replay Run failed: {run}"
  );
  let replay = (|| -> Result<()> {
    let status = exchange(
      &owner.socket,
      "status",
      &json!({"schema_version":1,"core":"eos","op":"status","run_id":run_id,"revision":revision}),
    )?;
    config::atomic_write(
      &root.join("status.json"),
      &serde_json::to_vec_pretty(&status)?,
    )?;
    ensure!(
      status["ok"] == true && status["state"] == "ready",
      "EOS replay readiness failed: {status}"
    );
    let stale = exchange(
      &owner.socket,
      "observe",
      &json!({"schema_version":1,"core":"eos",
      "op":"observe","run_id":run_id,"revision":"0".repeat(64),"node":observers[0]}),
    )?;
    config::atomic_write(
      &root.join("stale-observe.json"),
      &serde_json::to_vec_pretty(&stale)?,
    )?;
    ensure!(
      stale["ok"] == false,
      "EOS replay accepted stale observation identity"
    );
    let direct = exchange(
      &owner.socket,
      "input",
      &json!({"schema_version":1,"core":"eos",
      "op":"input","run_id":run_id,"revision":revision,"node":observers[0],
      "source_node":"isos/ui/direct","source_port":"command","port":"command",
      "payload":{"op":"move"}}),
    )?;
    config::atomic_write(
      &root.join("rejected-direct-control.json"),
      &serde_json::to_vec_pretty(&direct)?,
    )?;
    ensure!(
      direct["ok"] == false,
      "EOS replay admitted undeclared direct control route"
    );
    for (index, node) in observers.iter().enumerate() {
      let observed = exchange(
        &owner.socket,
        "observe",
        &json!({"schema_version":1,"core":"eos","op":"observe","run_id":run_id,"revision":revision,"node":node}),
      )?;
      config::atomic_write(
        &root.join(format!("observe-{index}.json")),
        &serde_json::to_vec_pretty(&observed)?,
      )?;
      ensure!(
        observed["ok"] == true
          && observed["outputs"]
            .as_array()
            .is_some_and(|items| !items.is_empty()),
        "EOS replay observation failed for {node}: {observed}"
      );
    }
    Ok(())
  })();
  let stopped = exchange(
    &owner.socket,
    "stop",
    &json!({"schema_version":1,"core":"eos","op":"stop","run_id":run_id,"revision":revision}),
  )?;
  config::atomic_write(
    &root.join("stop.json"),
    &serde_json::to_vec_pretty(&stopped)?,
  )?;
  ensure!(
    stopped["ok"] == true && stopped["state"] == "stopped",
    "EOS replay Stop unconfirmed: {stopped}"
  );
  let socket_removed = !socket_guard.path().join("eos-package.sock").exists();
  config::atomic_write(
    &root.join("socket-cleanup.json"),
    &serde_json::to_vec_pretty(&json!({"package_socket_removed":socket_removed}))?,
  )?;
  ensure!(socket_removed, "EOS replay package socket survived Stop");
  let log = fs::read(logs.join("eos.jsonl")).context("EOS replay log missing")?;
  ensure!(
    log
      .windows(run_id.len())
      .any(|part| part == run_id.as_bytes()),
    "EOS replay log lacks run identity"
  );
  replay?;
  Ok(())
}

fn run_log(run_id: &str, mut page_at: impl FnMut(u64) -> Result<Value>) -> Result<Vec<u8>> {
  let mut log = Vec::new();
  let mut cursor = 0;
  for _ in 0..256 {
    let page = page_at(cursor)?;
    for entry in page["entries"]
      .as_array()
      .context("EOS manager log entries missing")?
    {
      if entry["run_id"] == run_id {
        serde_json::to_writer(&mut log, entry)?;
        log.push(b'\n');
      }
    }
    let next = page["next_cursor"]
      .as_u64()
      .context("EOS manager log cursor missing")?;
    if next == cursor {
      return Ok(log);
    }
    ensure!(next > cursor, "EOS manager log cursor regressed");
    cursor = next;
  }
  anyhow::bail!("EOS manager log exceeds page limit")
}

fn verify_mixed_services(
  release: &Release,
  owner: &ManagedOwner<'_>,
  devices: &BTreeMap<&str, BTreeSet<&str>>,
  config_revision: &str,
  receipt: &Value,
  health: &Value,
) -> Result<Value> {
  let services = &release
    .node_contributions
    .as_ref()
    .context("missing service declaration")?
    .runtime_services;
  let children = receipt["children"]
    .as_array()
    .context("package service receipt has no children")?;
  let running = health["children"]
    .as_array()
    .context("package service status has no children")?;
  ensure!(
    receipt["run_id"] == owner.run_id
      && receipt["revision"] == owner.revision
      && children.len() == devices.len()
      && health["ready"] == true
      && running.len() == devices.len(),
    "package services do not match the selected hardware replay run"
  );
  let mut seen = BTreeSet::new();
  let mut proved = Vec::new();
  for child in children {
    let instance = child["instance"]
      .as_str()
      .context("package service instance is missing")?;
    let expected = devices
      .get(instance)
      .context("unexpected runtime service instance")?;
    let service = services
      .iter()
      .find(|service| service.config_service_type == instance)
      .context("runtime service instance was not declared")?;
    let actual = child["devices"]
      .as_array()
      .context("runtime service devices are missing")?
      .iter()
      .map(|device| device.as_str().context("invalid runtime service device"))
      .collect::<Result<BTreeSet<_>>>()?;
    let key = format!("{}@{}/{instance}", release.id, release.version);
    let generation = digest(format!("{}:{}:{key}", owner.run_id, owner.revision).as_bytes());
    ensure!(
      seen.insert(instance)
        && child["id"] == release.id
        && child["version"] == release.version
        && child["generation"] == generation
        && child["config_digest"] == config_revision
        && child["devices"]
          .as_array()
          .is_some_and(|items| items.len() == expected.len())
        && &actual == expected
        && child["pid"].as_u64().is_some_and(|pid| pid > 0)
        && running.iter().any(|process| process["id"] == key
          && process["service_generation"] == generation
          && process["pid"] == child["pid"]
          && process["state"] == "running"
          && process["ready"] == true),
      "runtime service {instance} does not match the selected package devices"
    );
    proved.push(json!({
      "id":release.id,"version":release.version,"instance":instance,"service_id":service.id,
      "devices":actual,"pid":child["pid"],"generation":generation,"config_digest":child["config_digest"],
    }));
  }
  Ok(json!({"run_id":owner.run_id,"revision":owner.revision,"children":proved}))
}

fn missing_path(path: &Path) -> Result<bool> {
  match fs::symlink_metadata(path) {
    Ok(_) => Ok(false),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(true),
    Err(error) => Err(error.into()),
  }
}

fn hardware_observation(
  reply: Value,
  path: &str,
  mixed: bool,
  routed: Option<SourceKind>,
) -> Result<Value> {
  let outputs = reply["outputs"]
    .as_array()
    .context("EOS observation did not return its outputs")?;
  let Some(kind) = routed else {
    ensure!(
      !outputs.is_empty()
        && (!mixed
          || outputs.iter().all(|output| output["node"] == path
            && output["output"]["port"].is_string()
            && output["output"].get("payload").is_some())),
      "EOS observation omitted the selected hardware outputs"
    );
    return Ok(reply);
  };

  let label = match kind {
    SourceKind::Camera => "camera frame",
    SourceKind::ServiceJoints => "joint observation",
    SourceKind::MockArm => anyhow::bail!("Mock route cannot provide service hardware evidence"),
  };
  let port = kind.source_port();
  let mut selected = outputs
    .iter()
    .filter(|output| output["node"] == path && output["output"]["port"] == port);
  let sample = selected
    .next()
    .with_context(|| format!("EOS observation omitted the selected {label}"))?;
  ensure!(
    selected.next().is_none(),
    "EOS observation returned duplicate selected {label}s"
  );
  let payload = &sample["output"]["payload"];
  let payload = if kind == SourceKind::Camera {
    eos_pool_route::frame_witness(payload)?
  } else {
    eos_pool_route::validate_joint_observation(payload)?;
    payload.clone()
  };
  Ok(json!({
    "schema_version":reply["schema_version"],"core":reply["core"],"ok":reply["ok"],
    "run_id":reply["run_id"],"revision":reply["revision"],"core_session_id":reply["core_session_id"],
    "outputs":[{"node":path,"output":{"port":port,"payload":payload}}],
  }))
}

fn routed_hardware_paths(
  run: &ReplayRun<'_>,
  instance: &str,
  shared: bool,
) -> Result<BTreeMap<String, SourceKind>> {
  use eos_pool_route::contract;

  let release = &run.verified.release;
  if !shared || !software::supports(release, software::OwnerLane::EosSoftware) {
    return Ok(BTreeMap::new());
  }
  let probe = contract::read_probe(&run.verified.root, release)?;
  let prefix = format!("eos/{instance}/");
  contract::targets(run.flat, release, probe.as_ref().map(|(probe, _)| probe))?
    .into_iter()
    .filter(|target| target.kind != SourceKind::MockArm)
    .map(|target| {
      target
        .source
        .strip_prefix(&prefix)
        .map(|local| (format!("eos/{local}"), target.kind))
        .context("routed hardware belongs to a different EOS instance")
    })
    .collect()
}

fn exercise_hardware<'a>(
  run: &'a ReplayRun<'_>,
  root: &'a Path,
  mixed: bool,
  shared: bool,
) -> Result<StopProof<'a>> {
  let paths = run.paths;
  let verified = &run.verified;
  let release = &verified.release;
  let name = run.name.as_str();
  let revision = run.revision.as_str();
  let run_id = run.run_id.as_str();
  let (owner_key, eos) = service_owner(run.graph)?;
  let hardware = selected_hardware(&eos, release)?;
  let owner_socket = crate::runtime::owners::owner_services::socket(paths, &owner_key);
  let owner = ManagedOwner {
    socket: &owner_socket,
    run_id,
    revision,
    session: run.selected["core_sessions"][&owner_key]
      .as_str()
      .context("manager replay receipt has no selected EOS core session")?,
  };
  let instance = owner_key
    .strip_prefix("eos-")
    .context("missing EOS instance")?;
  let service_name =
    crate::runtime::manager::owner_deployment::package_service_name(name, instance);
  let routed_hardware = routed_hardware_paths(run, instance, shared)?;
  let service_receipt_path = paths
    .runtime
    .join(format!("{service_name}.package-services.json"));
  let receipt: Value = serde_json::from_slice(&fs::read(&service_receipt_path)?)?;
  let sockets = receipt["children"]
    .as_array()
    .context("manager package service receipt has no children")?
    .iter()
    .map(|child| {
      child["socket"]
        .as_str()
        .map(str::to_owned)
        .context("service socket missing")
    })
    .collect::<Result<Vec<_>>>()?;

  if mixed {
    let health =
      crate::runtime::manager::package_services::status(paths, &service_name, run_id, revision)?;
    let devices = service_devices(&hardware, release)?;
    let instances = devices
      .keys()
      .copied()
      .map(str::to_owned)
      .collect::<Vec<_>>();
    let saved = super::package_config::selected_verified(paths, name, verified, &instances)?;
    let services = verify_mixed_services(
      release,
      &owner,
      &devices,
      &saved.revision,
      &receipt,
      &health,
    )?;
    software::write_evidence(root, "service-receipt.json", &services)?;
  }
  let status = owner.exchange("status", json!({}))?;
  config::atomic_write(
    &root.join("status.json"),
    &serde_json::to_vec_pretty(&status)?,
  )?;
  ensure!(
    status["ok"] == true
      && status["state"] == "ready"
      && (!mixed || (status["data_admission_open"] == true && owner.matches_run(&status))),
    "EOS replay readiness failed: {status}"
  );
  let mut observed_count = 0;
  let mut observed_devices = BTreeMap::new();
  for (path, node) in &hardware {
    if node.get("observation").is_none() {
      continue;
    }
    let reply = owner.exchange("observe", json!({"node":path}))?;
    ensure!(
      reply["ok"] == true && (!mixed || owner.matches_run(&reply)),
      "EOS observation failed for {path}"
    );
    let observed = hardware_observation(reply, path, mixed, routed_hardware.get(path).copied())
      .with_context(|| format!("EOS observation proof failed for {path}"))?;
    software::write_evidence(root, &format!("observe-{observed_count}.json"), &observed)?;
    observed_devices.insert(path.as_str(), observed_count);
    observed_count += 1;
  }
  ensure!(
    mixed || observed_count > 0,
    "candidate has no observable package hardware"
  );
  let mut command_count = 0;
  let mut commanded_devices = BTreeMap::<&str, Vec<usize>>::new();
  for (path, node) in &hardware {
    let Some(node_type) = node["node_type"].as_str() else {
      continue;
    };
    for (port, payload) in command_cases(node_type, node) {
      if mixed && node["inputs"].get(port).is_none() {
        continue;
      }
      let route = dispatcher_part(&eos, path, port);
      if !mixed && port == "mode" && route.is_err() {
        continue;
      }
      let (dispatcher, part_port) = route?;
      let command_id = format!("pkg-check-{command_count}");
      let envelope = json!({"node":path,"port":port,"dispatcher":dispatcher,
            "part_port":part_port,"command_id":command_id,"payload":payload});
      let correlated = |reply: &Value| {
        owner.matches_run(reply)
          && reply["command_id"] == envelope["command_id"]
          && reply["dispatcher"] == envelope["dispatcher"]
          && reply["part_port"] == envelope["part_port"]
      };
      let reply = owner.exchange("command", envelope.clone())?;
      config::atomic_write(
        &root.join(format!("command-{command_count}.json")),
        &serde_json::to_vec_pretty(&reply)?,
      )?;
      ensure!(
        reply["ok"] == true && reply["outcome"] == "completed" && (!mixed || correlated(&reply)),
        "EOS command failed for {path}/{port}: {reply}"
      );
      let duplicate = owner.exchange("command", envelope.clone())?;
      config::atomic_write(
        &root.join(format!("duplicate-{command_count}.json")),
        &serde_json::to_vec_pretty(&duplicate)?,
      )?;
      ensure!(
        duplicate["ok"] == true
          && duplicate["outcome"] == "completed"
          && (!mixed || correlated(&duplicate)),
        "EOS did not return the stored result for {path}/{port}"
      );
      let mut reused = envelope.clone();
      reused["payload"] = distinct_valid_payload(&payload)?;
      let reuse_rejected = owner.exchange("command", reused)?;
      config::atomic_write(
        &root.join(format!("reused-id-{command_count}.json")),
        &serde_json::to_vec_pretty(&reuse_rejected)?,
      )?;
      ensure!(
        reuse_rejected["ok"] == false && reuse_rejected["outcome"] == "rejected",
        "EOS reused command ID with changed payload for {path}/{port}"
      );
      let mut invalid = envelope;
      invalid["command_id"] = json!(format!("pkg-check-invalid-{command_count}"));
      invalid["payload"] = json!({"invalid_axis":999});
      let rejected = owner.exchange("command", invalid)?;
      config::atomic_write(
        &root.join(format!("rejected-{command_count}.json")),
        &serde_json::to_vec_pretty(&rejected)?,
      )?;
      ensure!(
        rejected["ok"] == false,
        "EOS accepted invalid command for {path}/{port}"
      );
      commanded_devices
        .entry(path.as_str())
        .or_default()
        .push(command_count);
      command_count += 1;
    }
  }
  if mixed {
    let declared = &software::declarations(&verified.release)?.node_types;
    let mut proofs = Vec::new();
    for (path, node) in &hardware {
      let observe = observed_devices
        .get(path.as_str())
        .map(|index| format!("observe-{index}.json"));
      let commands = commanded_devices
        .get(path.as_str())
        .into_iter()
        .flatten()
        .map(|index| format!("command-{index}.json"))
        .collect::<Vec<_>>();
      let definition = declared
        .iter()
        .find(|definition| definition["id"] == node["node_type"])
        .with_context(|| format!("mixed hardware qualification type is undeclared for {path}"))?;
      ensure!(
        definition["safety_adapter_type"].is_null() || !commands.is_empty(),
        "mixed hardware qualification requires a supported Dispatcher command for {path}"
      );
      ensure!(
        observe.is_some() || !commands.is_empty(),
        "mixed hardware qualification has no observation or supported Dispatcher case for {path}"
      );
      proofs.push(json!({
        "node":path,"node_type":node["node_type"],"observation":observe,"commands":commands,
        "service_instance":node["adapter"]["settings"]["service_instance"],
        "device_id":node["adapter"]["settings"]["device_id"],
      }));
    }
    software::write_evidence(root, "device-coverage.json", &json!({"devices":proofs}))?;
  } else {
    ensure!(command_count > 0, "candidate has no actuator commands");
  }
  Ok(Box::new(move |stop| {
    if mixed {
      ensure!(
        stop["terminal"]["run_id"] == run_id
          && stop["stopped"]
            .as_array()
            .is_some_and(|owners| owners.iter().any(|owner| owner == &owner_key)),
        "mixed hardware Stop did not confirm the selected EOS owner"
      );
      ensure!(
        missing_path(&service_receipt_path)?,
        "mixed hardware service receipt survived confirmed Stop"
      );
    }
    for socket in &sockets {
      let removed = if mixed {
        missing_path(Path::new(socket))? && missing_path(Path::new(&format!("{socket}.stop")))?
      } else {
        !Path::new(socket).exists()
      };
      ensure!(
        removed,
        "package service socket or stop marker survived Stop: {socket}"
      );
    }
    config::atomic_write(
      &root.join("socket-cleanup.json"),
      &serde_json::to_vec_pretty(&json!({"removed":true,"services":sockets.len()}))?,
    )?;
    // The owner is persistent across graph replays. Its log directory belongs to
    // the first deployment that started it, so read through the owner endpoint.
    let eos_log = run_log(run_id, |cursor| {
      crate::runtime::owners::owner_services::log_page(paths, &owner_key, cursor)
        .context("EOS manager replay log unavailable")
    })?;
    config::atomic_write(&root.join("eos.jsonl"), &eos_log)?;
    ensure!(
      eos_log
        .windows(run_id.len())
        .any(|part| part == run_id.as_bytes()),
      "EOS replay log lacks run identity"
    );
    let isos_log_path = crate::runtime::logs::directory(paths, &service_name)?.join("isos.jsonl");
    let isos_log = fs::read(&isos_log_path).context("package service replay log unavailable")?;
    ensure!(
      isos_log
        .windows(run_id.len())
        .any(|part| part == run_id.as_bytes()),
      "package service log lacks run identity"
    );
    config::atomic_write(&root.join("isos.jsonl"), &isos_log)?;
    child_failure_probe(paths, release, &eos, revision, verified, root, name)?;
    Ok(())
  }))
}

fn child_failure_probe(
  paths: &Paths,
  release: &Release,
  graph: &Value,
  revision: &str,
  verified: &super::VerifiedPackage,
  root: &Path,
  source_name: &str,
) -> Result<()> {
  let name = format!("fail_{}", &revision[..12]);
  let run_id = "pkg_check_failure";
  let source = super::package_config::show(paths, source_name, &release.id, &release.version)?.toml;
  let initial = super::package_config::show(paths, &name, &release.id, &release.version)?;
  super::package_config::save(
    paths,
    &name,
    &release.id,
    &release.version,
    &initial.revision,
    &source,
  )?;
  crate::runtime::manager::package_services::start_candidate_services(
    paths,
    &name,
    &name,
    graph,
    run_id,
    revision,
    std::slice::from_ref(verified),
  )?;
  let mut service_guard = ServiceStopGuard {
    paths,
    name: &name,
    run_id,
    revision,
    armed: true,
  };
  let ready = crate::runtime::manager::package_services::status(paths, &name, run_id, revision)?;
  ensure!(
    ready["ready"] == true,
    "failure probe child was not initially ready"
  );
  let receipt_path = paths.runtime.join(format!("{name}.package-services.json"));
  let receipt: Value = serde_json::from_slice(&fs::read(&receipt_path)?)?;
  ensure!(
    receipt["run_id"] == run_id && receipt["revision"] == revision,
    "failure probe receipt fence changed"
  );
  let child = receipt["children"]
    .as_array()
    .and_then(|children| children.first())
    .context("failure probe has no child")?;
  let pid = child["pid"].as_u64().context("failure probe has no PID")?;
  let ticks = child["start_ticks"]
    .as_u64()
    .context("failure probe has no process identity")?;
  let stat = fs::read_to_string(format!("/proc/{pid}/stat"))?;
  let actual: u64 = stat
    .rsplit_once(") ")
    .context("invalid child process identity")?
    .1
    .split_whitespace()
    .nth(19)
    .context("missing child start ticks")?
    .parse()?;
  ensure!(actual == ticks, "failure probe process identity changed");
  ensure!(
    unsafe { libc::kill(pid as i32, libc::SIGKILL) } == 0,
    "failure probe could not terminate owned child"
  );
  let deadline = Instant::now() + Duration::from_secs(3);
  let status = loop {
    let status = crate::runtime::manager::package_services::status(paths, &name, run_id, revision)?;
    if status["ready"] == false {
      break status;
    }
    ensure!(
      Instant::now() < deadline,
      "package child failure was not detected"
    );
    thread::sleep(Duration::from_millis(30));
  };
  config::atomic_write(
    &root.join("child-failure.json"),
    &serde_json::to_vec_pretty(&status)?,
  )?;
  let stop = crate::runtime::manager::package_services::stop_candidate_services(
    paths, &name, run_id, revision,
  );
  service_guard.armed = false;
  ensure!(
    stop.is_err(),
    "failed package child incorrectly reported confirmed Stop"
  );
  config::atomic_write(
    &root.join("child-failure-stop.json"),
    &serde_json::to_vec_pretty(
      &json!({"stop_confirmed":false,"error":format!("{:#}",stop.unwrap_err())}),
    )?,
  )?;
  Ok(())
}

fn command_cases(node_type: &str, node: &Value) -> Vec<(&'static str, Value)> {
  match node_type {
    "eos.hardware.base.device@v0.2" => vec![(
      "command",
      json!({"frame_id":node["frame_id"],"vx_m_s":0.0,"vy_m_s":0.0,"yaw_rate_rad_s":0.0,"lease_ms":100}),
    )],
    "eos.hardware.manipulator.device@v0.2" if node["inputs"].get("pose").is_some() => vec![(
      "pose",
      json!({"reference":"relative","position_m":[0.0,0.0,0.0],"orientation_quat_xyzw":[0.0,0.0,0.0,1.0]}),
    )],
    "eos.hardware.manipulator.device@v0.2" => vec![(
      "command",
      json!({"joint_names":node["joint_names"],"position_rad":[0.0,0.0,0.0,0.0,0.0,0.0]}),
    )],
    "eos.hardware.gripper.binary@v0.2" => vec![
      ("command", json!({"action":"open"})),
      ("command", json!({"action":"close"})),
    ],
    "eos.hardware.base.normalized_axes@v0.2" => vec![(
      "command",
      json!({"axes":{"x":0.0,"y":0.0,"yaw":0.0},"lease_ms":100}),
    )],
    "eos.hardware.manipulator.normalized_cartesian@v0.2" => vec![
      (
        "command",
        json!({"axes":{"dx":0.0,"dy":0.0,"dz":0.0,"droll":0.0,"dpitch":0.0,"dyaw":0.0},"lease_ms":100}),
      ),
      ("mode", json!({"mode":"0"})),
      ("mode", json!({"mode":"1"})),
    ],
    "eos.hardware.torso.normalized_axes@v0.2" => {
      vec![("command", json!({"axes":{"lift":0.0},"lease_ms":100}))]
    }
    "eos.hardware.gimbal.normalized_axes@v0.2" => {
      vec![(
        "command",
        json!({"axes":{"pan":0.0,"tilt":0.0},"lease_ms":100}),
      )]
    }
    _ => Vec::new(),
  }
}

fn distinct_valid_payload(original: &Value) -> Result<Value> {
  let mut changed = original.clone();
  if changed.get("vx_m_s").is_some() {
    changed["vx_m_s"] = json!(0.1);
  } else if changed.get("position_rad").is_some() {
    changed["position_rad"][0] = json!(0.1);
  } else if changed.get("orientation_quat_xyzw").is_some() {
    changed["position_m"][0] = json!(0.01);
  } else if let Some(action) = changed["action"].as_str() {
    changed["action"] = json!(if action == "open" { "close" } else { "open" });
  } else if let Some(mode) = changed["mode"].as_str() {
    changed["mode"] = json!(if mode == "0" { "1" } else { "0" });
  } else if let Some(axes) = changed["axes"].as_object_mut() {
    let key = axes
      .keys()
      .next()
      .cloned()
      .context("axes payload is empty")?;
    axes.insert(key, json!(0.1));
  } else {
    anyhow::bail!("no valid distinct payload for checked command")
  }
  ensure!(
    changed != *original,
    "command replay payload did not change"
  );
  Ok(changed)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn mixed_hardware_evidence_uses_only_the_unique_camera_port() {
    let routed = Some(SourceKind::Camera);
    let path = "eos/hardware/camera/front";
    let image = json!({
      "sample":{"sequence":4,"source_time_ns":8,"clock":"simulation","frame_id":"front"},
      "width_px":32,"height_px":24,"encoding":"jpeg","data":"/9j/2Q==",
    });
    let own = json!({"node":path,"output":{"port":"frame","payload":image}});
    let mut reply = json!({
      "schema_version":1,"core":"eos","ok":true,"run_id":"run","revision":"revision","core_session_id":"session",
      "outputs":[own,{"node":"eos/pool/vision/front","output":{"port":"data","payload":image}},
        {"node":"eos/software/vision/witness","output":{"port":"witness","payload":{"private":"unrelated"}}}],
    });
    let proof = hardware_observation(reply.clone(), path, true, routed).unwrap();
    assert_eq!(proof["core_session_id"], "session");
    assert_eq!(proof["outputs"].as_array().unwrap().len(), 1);
    let output = &proof["outputs"][0];
    assert_eq!(output["node"], path);
    assert_eq!(output["output"]["port"], "frame");
    assert!(output["output"]["payload"].get("data").is_none());
    assert_eq!(
      output["output"]["payload"]["data_sha256"],
      digest(b"/9j/2Q==")
    );

    reply["outputs"].as_array_mut().unwrap().push(own);
    assert!(hardware_observation(reply.clone(), path, true, routed).is_err());
    reply["outputs"].as_array_mut().unwrap().remove(0);
    reply["outputs"][2]["output"]["port"] = json!("unrelated");
    assert!(hardware_observation(reply, path, true, routed).is_err());
  }

  #[test]
  fn routed_hardware_evidence_keeps_only_the_manipulator_joint_observation() {
    let path = "eos/hardware/manipulator/arm";
    let routed = Some(SourceKind::ServiceJoints);
    let observation = json!({
      "sample":{"sequence":4,"source_time_ns":8,"clock":"simulation","frame_id":"robot_base"},
      "joint_names":["shoulder"],"position_rad":[0.0],"velocity_rad_s":[0.0]
    });
    let joint = json!({"node":path,"output":{"port":"observation","payload":observation}});
    let mut reply = json!({
      "schema_version":1,"core":"eos","ok":true,"run_id":"run","revision":"revision","core_session_id":"session",
      "outputs":[joint,
        {"node":path,"output":{"port":"end_effector_pose","payload":{}}},
        {"node":"eos/pool/status/joints","output":{"port":"data","payload":observation}},
        {"node":"eos/software/observer/witness","output":{"port":"witness","payload":{"observation":observation}}}],
    });
    let proof = hardware_observation(reply.clone(), path, true, routed).unwrap();
    assert_eq!(proof["core_session_id"], "session");
    assert_eq!(proof["outputs"], json!([joint]));
    reply["outputs"].as_array_mut().unwrap().push(joint);
    assert!(hardware_observation(reply, path, true, routed).is_err());
  }

  #[test]
  fn non_routed_mixed_hardware_keeps_multiple_owned_outputs() {
    let path = "eos/hardware/manipulator/arm";
    let reply = json!({
      "ok":true,"outputs":[
        {"node":path,"output":{"port":"joint_state","payload":{"position_rad":[0.0]}}},
        {"node":path,"output":{"port":"end_effector_pose","payload":{"position_m":[0.0,0.0,0.0]}}},
      ],
    });
    assert_eq!(
      hardware_observation(reply.clone(), path, true, None).unwrap(),
      reply
    );
  }

  #[test]
  fn managed_replay_fences_lifecycle_and_data_to_the_selected_owner() {
    use std::os::unix::net::UnixListener;

    let root = tempfile::tempdir().unwrap();
    let socket = root.path().join("owner.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let revision = "a".repeat(64);
    let owner = ManagedOwner {
      socket: &socket,
      run_id: "pkg-check",
      revision: &revision,
      session: "id1_0123456789abcdef0123456789abcdef",
    };
    let (owner, listener) = (&owner, &listener);
    std::thread::scope(|scope| {
      for (op, field, accepted) in [
        ("status", "session_id", true),
        ("observe", "core_session_id", true),
        ("command", "core_session_id", false),
      ] {
        let responder = scope.spawn(move || {
          let (mut stream, _) = listener.accept().unwrap();
          let mut request = String::new();
          stream.read_to_string(&mut request).unwrap();
          let (head, body) = request.split_once("\r\n\r\n").unwrap();
          assert!(head.starts_with(&format!("POST /v1/{op} ")));
          let request: Value = serde_json::from_str(body).unwrap();
          assert_eq!(request["run_id"], owner.run_id);
          assert_eq!(request["revision"], owner.revision);
          assert_eq!(request[field], owner.session);
          let reply = json!({"ok":true,(field):if accepted { owner.session } else { "other" }});
          write!(stream, "HTTP/1.1 200 OK\r\n\r\n{reply}").unwrap();
        });
        assert_eq!(owner.exchange(op, json!({})).is_ok(), accepted);
        responder.join().unwrap();
      }
    });
  }

  #[test]
  fn command_route_requires_exact_dispatcher_part_owner() {
    let eos = json!({"cores":{"eos":{"layers":{"dispatcher":{"groups":{"parts":{"nodes":{
      "control":{"node_type":"eos.dispatcher.parts.control@v0.2","settings":{"parts":[
        {"port":"drive","hardware_node":"eos/hardware/base/main","hardware_input":"command"}]}}
    }}}}}}}});
    assert_eq!(
      dispatcher_part(&eos, "eos/hardware/base/main", "command").unwrap(),
      ("eos/dispatcher/parts/control".into(), "drive".into())
    );
    assert!(dispatcher_part(&eos, "eos/hardware/base/main", "mode").is_err());
  }

  #[test]
  fn individual_part_replay_finds_exact_binding_and_rejects_ambiguous_ownership() {
    let mut eos = json!({"cores":{"eos":{"layers":{"dispatcher":{"groups":{"parts":{"nodes":{
      "left":{"node_type":"eos.dispatcher.parts.part@v0.2","settings":{"hardware_node":"eos/hardware/base/main","hardware_input":"command"}}
    }}}}}}}});
    assert_eq!(
      dispatcher_part(&eos, "eos/hardware/base/main", "command").unwrap(),
      ("eos/dispatcher/parts/left".into(), "command".into())
    );
    assert!(dispatcher_part(&eos, "eos/hardware/base/main", "mode").is_err());
    eos["cores"]["eos"]["layers"]["dispatcher"]["groups"]["parts"]["nodes"]["legacy"] = json!({"node_type":"eos.dispatcher.parts.control@v0.2","settings":{"parts":[{"port":"arm","hardware_node":"eos/hardware/base/main","hardware_input":"command"}]}});
    assert!(dispatcher_part(&eos, "eos/hardware/base/main", "command").is_err());
  }

  #[test]
  fn current_saved_and_internal_views_share_qualification_identity_and_owner() {
    let mut saved = json!({"version":"0.2.1","robots":{"r":{"id":"r","name":"Robot"}},
      "eos_instances":{"left":{"robot_id":"r"}},"nodes":{
      "eos/left/hardware/camera/front":{"node_type":"eos.hardware.camera.device@v0.2",
        "settings":{"width_px":1280,"height_px":720},
        "adapter":{"package":{"id":"vendor/device","version":"0.2.1"}}}
    }});
    crate::domain::graph::requirements::refresh(&mut saved).unwrap();
    let internal = graph_contract::to_internal(&saved).unwrap();
    assert_eq!(qualification_graph(&internal).unwrap(), saved);
    assert_eq!(
      qualification_name(&internal).unwrap(),
      qualification_name(&saved).unwrap()
    );
    let (key, owner) = service_owner(&internal).unwrap();
    assert_eq!(key, "eos-left");
    assert_eq!(owner["cores"]["eos"]["instance_id"], "left");
    assert_eq!(
      owner["cores"]["eos"]["layers"]["hardware"]["groups"]["camera"]["nodes"]["front"]["settings"],
      saved["nodes"]["eos/left/hardware/camera/front"]["settings"]
    );
    let mut multiple = saved.clone();
    multiple["eos_instances"]["right"] = json!({"robot_id":"r"});
    assert!(
      service_owner(&multiple)
        .unwrap_err()
        .to_string()
        .contains("exactly one EOS")
    );
    let mut unsupported = saved;
    unsupported["version"] = json!("0.3.0");
    assert!(
      service_owner(&unsupported)
        .unwrap_err()
        .to_string()
        .contains("multi-EOS saved graph")
    );
  }

  #[test]
  fn persistent_owner_log_selects_later_run_across_pages() {
    let log = run_log("run-2", |cursor| {
      Ok(match cursor {
        0 => json!({"next_cursor": 100, "entries": [
          {"run_id":"run-1","message":"EOS run ready"}
        ]}),
        100 => json!({"next_cursor": 200, "entries": [
          {"run_id":"run-2","message":"EOS run ready"}
        ]}),
        200 => json!({"next_cursor": 200, "entries": []}),
        _ => unreachable!(),
      })
    })
    .unwrap();
    let text = String::from_utf8(log).unwrap();
    assert!(text.contains("run-2"));
    assert!(!text.contains("run-1"));
  }

  #[test]
  fn command_id_reuse_probe_changes_a_valid_field() {
    let base =
      json!({"frame_id":"base-0","vx_m_s":0.0,"vy_m_s":0.0,"yaw_rate_rad_s":0.0,"lease_ms":100});
    assert_eq!(distinct_valid_payload(&base).unwrap()["vx_m_s"], 0.1);
    let axes = json!({"axes":{"x":0.0,"y":0.0,"yaw":0.0},"lease_ms":100});
    assert_eq!(distinct_valid_payload(&axes).unwrap()["axes"]["x"], 0.1);
    let pose = json!({"reference":"relative","position_m":[0.0,0.0,0.0],"orientation_quat_xyzw":[0.0,0.0,0.0,1.0]});
    assert_eq!(
      distinct_valid_payload(&pose).unwrap()["position_m"][0],
      0.01
    );
    let mode = json!({"mode":"0"});
    assert_eq!(distinct_valid_payload(&mode).unwrap()["mode"], "1");
  }

  #[test]
  fn owner_replay_accepts_observation_reply_over_one_mib() {
    use std::os::unix::net::UnixListener;
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("owner.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let server = thread::spawn(move || {
      let (mut stream, _) = listener.accept().unwrap();
      let mut request = Vec::new();
      stream.read_to_end(&mut request).unwrap();
      let body = json!({"ok":true,"payload":"a".repeat(2 * 1024 * 1024)}).to_string();
      write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
      )
      .unwrap();
    });
    let reply = exchange(&socket, "observe", &json!({"op":"observe"})).unwrap();
    assert_eq!(reply["payload"].as_str().unwrap().len(), 2 * 1024 * 1024);
    server.join().unwrap();
  }

  fn release() -> Release {
    serde_json::from_value(json!({
      "contract":"isos.package@v1","schema_version":"0.2.0","id":"vendor/device",
      "kind":"component","version":"0.2.0","source_commit":"a".repeat(40),
      "node_contributions":{},
      "assets":[{"os":"linux","arch":"x86_64","url":"https://github.com/vendor/device/releases/download/v0.2.0/bundle.tar.gz","size_bytes":1,"sha256":"b".repeat(64)}]
    })).unwrap()
  }

  #[test]
  fn eos_software_qualification_requires_isolated_contributions() {
    let mut release = release();
    release.schema_version = "0.2.3".into();
    release.node_contributions = Some(
      serde_json::from_value(json!({
        "node_types":[{"core":"eos","layer":"software","kind":"software", "implementation":{
          "kind":"native_plugin","abi":"isos_node_v1","library":"lib/counter.so"
        }}],
        "libraries":[{"path":"lib/counter.so","sha256":"a".repeat(64)}]
      }))
      .unwrap(),
    );
    assert!(software_qualification(&release));

    let declared = release.node_contributions.as_mut().unwrap();
    declared.port_routes.push(json!({"source":"some_output"}));
    assert!(!software_qualification(&release));
  }

  #[test]
  fn extension_schema_without_service_replay_cannot_claim_qualification() {
    let temp = tempfile::tempdir().unwrap();
    let mut release = release();
    release.schema_version = "0.2.2".into();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let result = managed_replay(
      &paths,
      &release,
      &temp.path().join("unused-graph"),
      &temp.path().join("output"),
      None,
    );
    assert!(
      result
        .unwrap_err()
        .to_string()
        .contains("unsupported qualification")
    );
    assert!(!temp.path().join("output").exists());
  }

  #[test]
  fn v2_candidate_requires_exact_service_preset_devices() {
    let mut release = release();
    release.schema_version = "0.2.1".into();
    release.version = "0.2.1".into();
    release.node_contributions = Some(serde_json::from_value(json!({
      "runtime_services":[
        {"id":"native","entrypoint":"bin/service","config_service_type":"native","node_types":["eos.hardware.camera.device@v0.2"]},
        {"id":"dependent","entrypoint":"bin/service","config_service_type":"secondary","node_types":["eos.hardware.camera.device@v0.2"],"depends_on":["native"]}
      ],
      "node_sets":[{"id":"native","parameters":{},"nodes":[
        {"ref":"front","core":"eos","layer":"hardware","group":"camera","profile":{"adapter":{"settings":{"device_id":"cam-0"}}}},
        {"ref":"rear","core":"eos","layer":"hardware","group":"camera","profile":{"adapter":{"settings":{"device_id":"cam-1"}}}}
      ]},{"id":"secondary","parameters":{},"nodes":[
        {"ref":"auxiliary","core":"eos","layer":"hardware","group":"camera","profile":{"adapter":{"settings":{"device_id":"cam-2"}}}}
      ]}]
    })).unwrap());
    let directory = tempfile::tempdir().unwrap();
    let graph = directory.path().join("candidate.json");
    let node = |device| {
      json!({"id":if device == "cam-0" {"front"} else {"rear"},"node_type":"eos.hardware.camera.device@v0.2",
      "adapter":{"package":{"id":"vendor/device","version":"0.2.1"},"settings":{"service_instance":"native","device_id":device}}})
    };
    let mut value = json!({"version":"0.2.1","robot":{"id":"r","name":"R"},"cores":{"eos":{"layers":{"hardware":{"groups":{"camera":{"nodes":{"front":node("cam-0")}}}}}}}});
    value["cores"]["ei"] = json!({"layers":{}});
    value["cores"]["isos"] = json!({"layers":{}});
    fs::write(
      &graph,
      serde_json::to_vec(&graph_contract::to_flat(&value).unwrap()).unwrap(),
    )
    .unwrap();
    assert!(selected_service_instances(std::slice::from_ref(&graph), &release).is_err());
    value["cores"]["eos"]["layers"]["hardware"]["groups"]["camera"]["nodes"]["rear"] =
      node("cam-1");
    fs::write(
      &graph,
      serde_json::to_vec(&graph_contract::to_flat(&value).unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
      selected_service_instances(std::slice::from_ref(&graph), &release).unwrap(),
      ["native"]
    );
    value["cores"]["eos"]["layers"]["hardware"]["groups"]["camera"]["nodes"]["rear"]["adapter"]["settings"]
      ["device_id"] = json!("cam-0");
    fs::write(
      &graph,
      serde_json::to_vec(&graph_contract::to_flat(&value).unwrap()).unwrap(),
    )
    .unwrap();
    assert!(selected_service_instances(std::slice::from_ref(&graph), &release).is_err());

    let nodes = &mut value["cores"]["eos"]["layers"]["hardware"]["groups"]["camera"]["nodes"];
    nodes["rear"] = node("cam-1");
    nodes["auxiliary"] = node("cam-2");
    nodes["auxiliary"]["id"] = json!("auxiliary");
    nodes["auxiliary"]["adapter"]["settings"]["service_instance"] = json!("secondary");
    fs::write(
      &graph,
      serde_json::to_vec(&graph_contract::to_flat(&value).unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
      selected_service_instances(std::slice::from_ref(&graph), &release).unwrap(),
      ["native", "secondary"]
    );
  }

  #[test]
  fn replay_selects_only_checked_package_process_and_camera() {
    let package = json!({"id":"vendor/device","version":"0.2.0"});
    let graph = json!({"cores":{"eos":{"layers":{
      "process":{"groups":{"sim":{"nodes":{"main":{"node_type":"eos.process.sim.main@v0.2","package":package,"settings":{"scene":"one"}}}}}},
      "hardware":{"groups":{"camera":{"nodes":{"front":{"node_type":"eos.hardware.camera.device@v0.2","adapter":{"package":package}}}}}}
    }}}});
    let selected = selected_process(&graph, &release()).unwrap();
    assert_eq!(selected.0, "eos/process/sim/main");
    assert_eq!(selected.2["scene"], "one");
    assert_eq!(
      observer_nodes(&graph, &release()).unwrap(),
      ["eos/hardware/camera/front"]
    );
    let mut unsupported = graph;
    unsupported["cores"]["eos"]["layers"]["hardware"]["groups"]["base"]["nodes"]["drive"] =
      json!({"node_type":"eos.hardware.base.device@v0.2","adapter":{"package":package}});
    assert!(observer_nodes(&unsupported, &release()).is_err());
  }
}
