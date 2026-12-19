//! Stage one exact worker module through the selected EI SDK exporter.

use super::*;
use crate::domain::{packages::EI_WORKER_PROBE_PATH, registry::release::valid_python_module};
use std::{env, process::Command};

pub(super) fn scaffold(
  stage: &Path,
  sdk_source: Option<&Path>,
  id: &str,
  uuid: &str,
  proto_package: Option<&str>,
) -> Result<NodeTarget> {
  let interpreter = sdk_source.map(std::path::absolute).transpose()?;
  if let Some(path) = &interpreter {
    ensure!(
      path.is_file(),
      "--sdk-source must select an EI SDK Python interpreter"
    );
  }
  let (namespace, name) = packages::validate_identity(id, VERSION)?;
  let group = format!("pkg_{namespace}_{name}").replace('-', "_");
  let (source, example, invalid) = match proto_package {
    Some(package) => (
      include_str!("worker_proto.py.in").replace("__PROTO_PACKAGE__", package),
      json!({"value":7}),
      json!({"value":"invalid"}),
    ),
    None => (
      include_str!("worker.py.in").replace("__NAMESPACE__", &format!("p{}", uuid.replace('-', ""))),
      json!({"text":"hello"}),
      json!({"text":7}),
    ),
  };
  fs::write(stage.join("worker.py"), source.replace("__GROUP__", &group))?;
  qualification::write_scaffold_probe(
    stage,
    EI_WORKER_PROBE_PATH,
    json!({
      "node_type": format!("ei.cognition.{group}.echo@v0.2"),
      "input_port": if proto_package.is_some() { "sample" } else { "text" },
      "input": example,
      "output_port": "result",
      "expected_output": example,
      "invalid_input": invalid,
    }),
  )?;
  Ok(NodeTarget {
    interface: TargetInterface::EiWorker,
    target: "worker".into(),
    python: interpreter,
  })
}

fn default_launcher(executable: &Path) -> PathBuf {
  if executable.ends_with("libexec/isos")
    && let Some(prefix) = executable.parent().and_then(Path::parent)
  {
    return prefix.join("share/isos/ei/bin/ei");
  }
  Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ei/bin/ei")
}

fn sdk_command(operation: &str) -> Result<Command> {
  let executable = env::current_exe()?.canonicalize()?;
  let launcher = default_launcher(&executable);
  ensure!(
    launcher.is_file(),
    "EI SDK launcher unavailable at {}. Select a prepared interpreter with --sdk-source.",
    launcher.display()
  );
  let search = env::var_os("PATH").unwrap_or_default();
  let path = env::join_paths(env::split_paths(&search).filter(|directory| directory.is_absolute()))
    .context("resolve the EI launcher tool path")?;
  let mut exporter = Command::new(launcher);
  exporter.arg(operation).env("PATH", path);
  for (name, _) in env::vars_os() {
    let key = name.as_encoded_bytes();
    if key.starts_with(b"ISLAND_") || key.starts_with(b"EI_") || key.starts_with(b"PYTHON") {
      exporter.env_remove(name);
    }
  }
  Ok(exporter)
}

pub(super) fn canonical_proto_root() -> Result<PathBuf> {
  let executable = env::current_exe()?.canonicalize()?;
  Ok(if executable.ends_with("libexec/isos") {
    executable
      .parent()
      .and_then(Path::parent)
      .context("locate installed SDK root")?
      .join("share/isos/contract/proto")
  } else {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/proto")
  })
}

pub(super) fn compiler_proto_root() -> Result<PathBuf> {
  let output = sdk_command("package-proto")?
    .arg("--print-compiler-include")
    .output()?;
  ensure!(
    output.status.success(),
    "locate compiler Protobuf inputs: {}",
    String::from_utf8_lossy(&output.stderr).trim()
  );
  Ok(PathBuf::from(std::str::from_utf8(&output.stdout)?.trim()))
}

pub(super) fn proto_compiler(input: &Path, output: &Path) -> Result<Command> {
  let mut command = sdk_command("package-proto")?;
  command.arg("--staged");
  command
    .arg("--proto-root")
    .arg(input)
    .arg("--output")
    .arg(output);
  Ok(command)
}

pub(super) fn export(
  source: &Path,
  target: &NodeTarget,
  output: &Path,
  contracts: Option<&Path>,
) -> Result<PathBuf> {
  ensure!(
    valid_python_module(&target.target),
    "invalid Python worker module name"
  );
  let mut exporter = if let Some(interpreter) = &target.python {
    ensure!(
      interpreter.is_absolute() && interpreter.is_file(),
      "Python worker interpreter must name an absolute file"
    );
    let mut exporter = Command::new(interpreter);
    exporter.args(["-s", "-B", "-c", r#"
import sys
if sys.path and sys.path[0] == "":
    del sys.path[0]
import runpy
sys.argv.pop(1)
runpy.run_module("ei.lib.node", run_name="__main__", alter_sys=True)
"#, "ei.lib.node", "package-inspect"]);
    exporter
  } else {
    sdk_command("package-inspect")?
  };
  let filename = format!("{}.py", target.target);
  let module = output.join(&filename);
  let original = packages::checked_file(source, &filename, false)?;
  fs::copy(original, &module).context("stage Python worker module")?;
  if let Some(path) = contracts {
    exporter.arg("--contracts").arg(path);
  }
  let result = exporter
    .arg(&module)
    .current_dir(source)
    .output()
    .context("run EI SDK exporter")?;
  ensure!(
    result.status.success(),
    "{}: EI SDK export failed: {}",
    target.target,
    String::from_utf8_lossy(&result.stderr).trim()
  );
  let inventory: Value =
    serde_json::from_slice(&result.stdout).context("decode EI SDK inventory")?;
  fs::create_dir(output.join("inventory"))?;
  serde_json::to_writer(
    File::create(output.join("inventory/inventory.json"))?,
    &inventory,
  )?;
  Ok(module)
}
