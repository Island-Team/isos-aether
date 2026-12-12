//! Build and package a Linux EOS native software node.
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
  fs,
  path::{Path, PathBuf},
  process::Command,
};

const FACADE: &[u8] =
  include_bytes!("../../../../../../eos-node-interface/include/isos_node_v1.hpp");
const JSON_READER: &[u8] =
  include_bytes!("../../../../../../eos-node-interface/include/isos_node_json.hpp");
const PACKAGE_CHECK: &[u8] =
  include_bytes!("../../../../../../eos-node-interface/include/isos_package_check.hpp");
const C_ABI: &[u8] = include_bytes!("../../../../../../../contract/node/isos_node_v1.h");
const CMAKE: &[u8] = include_bytes!("../../../../../../eos-node-interface/cmake/IsosNode.cmake");
pub(super) const TARGET: &str = "eos-node";

pub(super) fn scaffold(
  path: &Path,
  namespace: &str,
  group: &str,
  proto_package: Option<&str>,
) -> Result<()> {
  let sdk = path.join("sdk");
  fs::create_dir(&sdk)?;
  for (file, bytes) in [
    ("isos_node_v1.hpp", FACADE),
    ("isos_node_json.hpp", JSON_READER),
    ("isos_package_check.hpp", PACKAGE_CHECK),
    ("isos_node_v1.h", C_ABI),
    ("IsosNode.cmake", CMAKE),
  ] {
    fs::write(sdk.join(file), bytes)?;
  }
  fs::write(
    path.join("CMakeLists.txt"),
    "cmake_minimum_required(VERSION 3.18)\nproject(isos_cpp_node LANGUAGES CXX)\ninclude(sdk/IsosNode.cmake)\nisos_add_eos_node(eos-node node.cpp)\n",
  )?;
  let (declaration, count_type, count_expression, invalid) = match proto_package {
    Some(package) => {
      let namespace = package
        .split('.')
        .map(|part| format!("::p_{part}"))
        .collect::<String>();
      (
        format!(
          "#include <isos/payloads/{package}.Sample.hpp>\n\nusing Sample = isos::payloads{namespace}::m_Sample;"
        ),
        "std::int64_t",
        "std::int64_t{++count}",
        json!({"value":"invalid"}),
      )
    }
    None => (
      include_str!("sample_payload.hpp.in")
        .replace("__NAMESPACE__", namespace)
        .replace("__GROUP__", group),
      "std::uint64_t",
      "++count",
      json!({"value":-1}),
    ),
  };
  fs::write(
    path.join("node.cpp"),
    include_str!("node.cpp.in")
      .replace("__PAYLOAD_DECLARATION__", declaration.trim_end())
      .replace("__GROUP__", group)
      .replace("__COUNT_TYPE__", count_type)
      .replace("__COUNT_EXPRESSION__", count_expression),
  )?;
  super::qualification::write_scaffold_probe(
    path,
    crate::domain::packages::EOS_SOFTWARE_PROBE_PATH,
    json!({
      "node_type": format!("eos.software.{group}.count@v0.2"),
      "input_port": "sample",
      "input": {"value": 0},
      "output_port": "count",
      "expected_output": {"value": 1},
      "invalid_input": invalid,
    }),
  )?;
  Ok(())
}

pub(super) fn build(
  source: &Path,
  target: &str,
  output: &Path,
  contracts: Option<&Path>,
) -> Result<(PathBuf, Value)> {
  let build = output.join("cmake");
  let mut configure = Command::new("cmake");
  configure
    .arg("-S")
    .arg(source)
    .arg("-B")
    .arg(&build)
    .arg("-DCMAKE_BUILD_TYPE=Release");
  if let Some(contracts) = contracts {
    let mut setting = std::ffi::OsString::from("-DISOS_GENERATED_CONTRACTS_DIR:PATH=");
    setting.push(contracts);
    configure.arg(setting);
  }
  require_success(&mut configure, "configure C++ package")?;
  let exporter = format!("{target}_inventory");
  let mut compile = Command::new("cmake");
  compile
    .arg("--build")
    .arg(&build)
    .args(["--config", "Release", "--target", target, &exporter]);
  require_success(&mut compile, "build C++ node and inventory exporter")?;
  let artifact = build.join("artifacts");
  let artifact = if artifact.join("Release").is_dir() {
    artifact.join("Release")
  } else {
    artifact
  };
  let library = artifact.join(format!("{target}.so"));
  ensure!(
    library.is_file(),
    "C++ target {target} did not produce its .so"
  );
  let result = Command::new(artifact.join(exporter))
    .current_dir(source)
    .output()
    .context("run C++ SDK inventory exporter")?;
  ensure!(
    result.status.success(),
    "{target}: C++ SDK export failed: {}",
    String::from_utf8_lossy(&result.stderr)
  );
  let inventory = serde_json::from_slice(&result.stdout).context("parse C++ SDK inventory")?;
  Ok((library, inventory))
}

fn require_success(command: &mut Command, stage: &str) -> Result<()> {
  let result = command.output().with_context(|| stage.to_owned())?;
  ensure!(
    result.status.success(),
    "{stage}: {}\n{}",
    String::from_utf8_lossy(&result.stdout),
    String::from_utf8_lossy(&result.stderr)
  );
  Ok(())
}
