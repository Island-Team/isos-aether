use std::{env, path::PathBuf, process::Command};

fn main() {
  let crate_root =
    PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("Cargo manifest directory"));
  let root = crate_root.join("../..");
  let generator = root.join("scripts/generate_client_contracts.mjs");
  for input in [
    "scripts/generate_client_contracts.mjs",
    "contract/isos/client",
    "ui/package-lock.json",
    "ui/node_modules/typescript/package.json",
  ] {
    println!("cargo:rerun-if-changed={}", root.join(input).display());
  }
  let output = env::var_os("OUT_DIR").expect("Cargo output directory");
  let status = Command::new("node")
    .arg(generator)
    .arg("--output")
    .arg(output)
    .status()
    .expect("Node.js is required to build IsOS client contracts");
  assert!(
    status.success(),
    "client contract generation failed; prepare dependencies with npm ci --prefix ui"
  );
}
