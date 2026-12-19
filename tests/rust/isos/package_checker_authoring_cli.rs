//! Exercise guided checker source, archive admission, and the installed checker.

#![cfg(target_os = "linux")]

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
  ffi::OsStr,
  fs::{self, File},
  io::{self, Write},
  os::unix::fs::PermissionsExt,
  path::{Path, PathBuf},
  process::{Command, Output},
};
use tempfile::TempDir;

const PIN: &str = "test/checker@0.2.0";

struct Fixture {
  directory: TempDir,
  repository: PathBuf,
  checkout: PathBuf,
}

impl Fixture {
  fn new() -> Self {
    let directory = tempfile::tempdir().unwrap();
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
      .join("../..")
      .canonicalize()
      .unwrap();
    let checkout = directory.path().join("checkout");
    Self {
      directory,
      repository,
      checkout,
    }
  }

  fn command(&self) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_isos"));
    command
      .current_dir(self.directory.path())
      .env("ISOS_HOME", self.directory.path().join("home"))
      .env_remove("ISOS_CONFIG")
      .env_remove("ISOS_PROFILE")
      .env_remove("ISOS_MODE")
      .env_remove("ISOS_DEPLOYMENT");
    command
  }

  fn isos(&self, args: &[&str], authoring: bool) -> Output {
    let mut command = self.command();
    command.args(args);
    if authoring {
      let modules = std::env::join_paths([
        &self.repository,
        &self.repository.join("crates/island-foundation/python"),
      ])
      .unwrap();
      command
        .env("PYTHONPATH", modules)
        .env("CARGO_NET_OFFLINE", "true")
        .env("CARGO_TARGET_DIR", self.checkout.join("target"));
    } else {
      command
        .env("PATH", "")
        .env_remove("PYTHONPATH")
        .env_remove("PYTHONHOME");
    }
    command.output().unwrap()
  }

  fn prepare_python_runtime(&self, args: &[&str]) -> Output {
    self
      .command()
      .args(["pkg", "prepare-checker-runtime"])
      .args(args)
      .env_remove("EI_PYTHON")
      .env_remove("ISLAND_PREFIX")
      .env_remove("PYTHONHOME")
      .env_remove("PYTHONPATH")
      .output()
      .unwrap()
  }

  fn scaffold(&self, interface: &str, sdk_source: Option<&OsStr>, with_check: bool) {
    let mut args = vec![
      "pkg",
      "new",
      "test/checker",
      "--interface",
      interface,
      "--output",
      "checkout",
    ];
    if let Some(sdk_source) = sdk_source {
      args.extend(["--sdk-source", sdk_source.to_str().unwrap()]);
    }
    if with_check {
      args.push("--with-check");
    }
    success(self.isos(&args, true));
  }

  fn build(&self) {
    success(self.isos(
      &["pkg", "build", "--source", "checkout", "--output", "bundle"],
      true,
    ));
  }

  fn read_source(&self) -> serde_json::Value {
    toml::from_str(&fs::read_to_string(self.checkout.join("isos-package.toml")).unwrap()).unwrap()
  }

  fn set_shipped_width(&self, width: i64) {
    let declaration = self.read_source();
    let path = self
      .checkout
      .join(declaration["package_config"]["template"].as_str().unwrap());
    let mut template: toml::Value = toml::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    template["host"]["width"] = toml::Value::Integer(width);
    fs::write(path, toml::to_string(&template).unwrap()).unwrap();
  }

  fn install_archive(&self) {
    let manifest = "bundle/release.json";
    let archive = "bundle/payload.tar.gz";
    let release: Value =
      serde_json::from_slice(&fs::read(self.directory.path().join(manifest)).unwrap()).unwrap();
    assert!(release["package_config"]["descriptor"].is_string());
    assert!(release["package_config"]["template"].is_string());
    success(self.isos(&["pkg", "verify", manifest, archive], false));
    let mut install = vec![
      "pkg",
      "install",
      "--manifest",
      manifest,
      "--asset",
      archive,
      "--allow-unapproved",
    ];
    let preview = self.isos(&install, false);
    assert!(!preview.status.success());
    let plan = json_output(&preview);
    assert_eq!(plan["download_bytes"], 0);
    install.extend(["--approve-plan", plan["approval"].as_str().unwrap()]);
    success(self.isos(&install, false));
    let inventory = self.isos(&["pkg", "list", "--json"], false);
    assert!(inventory.status.success());
    assert_eq!(json_output(&inventory)[0]["status"], "verified");
    fs::remove_dir_all(&self.checkout).unwrap();
    fs::remove_dir_all(self.directory.path().join("bundle")).unwrap();
  }

  fn assert_installed_check(&self, shipped_width: i64, draft_width: i64) {
    let saved = success(self.isos(&["pkg", "config", "show", PIN], false));
    let mut config: toml::Value = toml::from_str(std::str::from_utf8(&saved).unwrap()).unwrap();
    assert_eq!(config["host"]["width"].as_integer(), Some(shipped_width));
    assert_check(
      &self.isos(&["pkg", "config", "check", PIN], false),
      shipped_width == 1280,
    );
    config["host"]["width"] = toml::Value::Integer(draft_width);
    fs::write(
      self.directory.path().join("draft.toml"),
      toml::to_string(&config).unwrap(),
    )
    .unwrap();
    // Both fixture widths meet the declarative constraints. The checker decides
    // whether the value meets the package-specific rule.
    success(self.isos(&["pkg", "config", "validate", PIN, "draft.toml"], false));
    assert_check(
      &self.isos(&["pkg", "config", "check", PIN, "draft.toml"], false),
      draft_width == 1280,
    );
    assert_eq!(
      success(self.isos(&["pkg", "config", "show", PIN], false)),
      saved
    );
  }
}

fn success(output: Output) -> Vec<u8> {
  assert!(
    output.status.success(),
    "stdout={} stderr={}",
    String::from_utf8_lossy(&output.stdout),
    String::from_utf8_lossy(&output.stderr)
  );
  output.stdout
}

fn json_output(output: &Output) -> Value {
  serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
    panic!(
      "{error}\nstdout={} stderr={}",
      String::from_utf8_lossy(&output.stdout),
      String::from_utf8_lossy(&output.stderr)
    )
  })
}

fn assert_check(output: &Output, accepted: bool) {
  let response = json_output(output);
  assert_eq!(output.status.success(), accepted, "{response}");
  assert_eq!(response["valid"], accepted);
  let check = &response["package_check"];
  assert_eq!(check["state"], if accepted { "passed" } else { "rejected" });
  assert!(!check["message"].as_str().unwrap().trim().is_empty());
  if accepted {
    assert_eq!(response["diagnostics"], json!([]));
  } else {
    assert_eq!(check["path"], "/host/width");
    assert_eq!(response["diagnostics"][0]["path"], "/host/width");
  }
}

fn runtime_minor(runtime: &Path) -> &str {
  let versions: Vec<_> = ["10", "11", "12", "13", "14"]
    .into_iter()
    .filter(|minor| runtime.join(format!("bin/python3.{minor}")).is_file())
    .collect();
  assert_eq!(versions.len(), 1, "expected one supported interpreter");
  versions[0]
}

fn assert_prepared_runtime(runtime: &Path) {
  let minor = runtime_minor(runtime);
  for (name, magic) in [
    (format!("bin/python3.{minor}"), b"\x7fELF"),
    ("lib/loader.so".to_owned(), b"\x7fELF"),
    (format!("lib/python3{minor}.zip"), b"PK\x03\x04"),
  ] {
    assert!(
      fs::read(runtime.join(&name)).unwrap().starts_with(magic),
      "{name}"
    );
  }
}

type KitTar = tar::Builder<flate2::write::GzEncoder<File>>;

fn write_kit(path: &Path, append: impl FnOnce(&mut KitTar)) -> String {
  let file = File::create(path).unwrap();
  let mut archive = tar::Builder::new(flate2::write::GzEncoder::new(
    file,
    flate2::Compression::fast(),
  ));
  append(&mut archive);
  archive.into_inner().unwrap().finish().unwrap();
  hex::encode(Sha256::digest(fs::read(path).unwrap()))
}

fn kit_entry(archive: &mut KitTar, name: &str, kind: tar::EntryType, bytes: &[u8]) {
  assert!(name.len() < 100);
  let mut header = tar::Header::new_ustar();
  // Encode the fixture's original name, including names the safe builder rejects.
  header.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
  header.set_size(bytes.len() as u64);
  header.set_mode(0o700);
  header.set_entry_type(kind);
  if kind.is_symlink() || kind.is_hard_link() {
    header.set_link_name("runtime/bin/python3.12").unwrap();
  }
  header.set_cksum();
  archive.append(&header, io::Cursor::new(bytes)).unwrap();
}

fn kit_import(fixture: &Fixture, args: &[&str]) -> Output {
  fixture.isos(
    &[&["pkg", "prepare-checker-runtime"][..], args].concat(),
    false,
  )
}

fn assert_kit_rejected(output: Output, diagnostic: &str) {
  let stderr = String::from_utf8_lossy(&output.stderr);
  assert!(!output.status.success(), "{output:?}");
  assert!(stderr.contains(diagnostic), "{stderr}");
}

fn entries(directory: &Path) -> Vec<std::ffi::OsString> {
  let mut names: Vec<_> = fs::read_dir(directory)
    .unwrap()
    .map(|entry| entry.unwrap().file_name())
    .collect();
  names.sort();
  names
}

#[test]
fn checker_configuration_is_opt_in() {
  let fixture = Fixture::new();
  fixture.scaffold("isos_node_v1", None, false);
  assert!(fixture.read_source().get("package_config").is_none());
}

#[test]
fn config_only_archive_preserves_the_form_without_a_checker() {
  let fixture = Fixture::new();
  fixture.scaffold("isos_node_v1", None, true);
  let mut source = fixture.read_source();
  source.as_object_mut().unwrap().remove("nodes");
  source["package_config"]
    .as_object_mut()
    .unwrap()
    .remove("checker");
  fs::write(
    fixture.checkout.join("isos-package.toml"),
    toml::to_string_pretty(&source).unwrap(),
  )
  .unwrap();

  let template = fixture
    .checkout
    .join(source["package_config"]["template"].as_str().unwrap());
  let valid = fs::read_to_string(&template)
    .unwrap()
    .replace("width = 1280\n", "");
  fs::write(&template, valid.replace("test/checker", "test/other")).unwrap();
  let rejected = fixture.isos(
    &["pkg", "build", "--source", "checkout", "--output", "bundle"],
    true,
  );
  assert!(!rejected.status.success());
  assert!(
    !fixture
      .directory
      .path()
      .join("bundle/release.json")
      .exists()
  );
  assert!(
    !fixture
      .directory
      .path()
      .join("bundle/payload.tar.gz")
      .exists()
  );

  fs::write(template, valid).unwrap();
  fixture.build();
  let release = fixture.directory.path().join("bundle/release.json");
  let release: Value = serde_json::from_slice(&fs::read(release).unwrap()).unwrap();
  assert_eq!(release["node_contributions"]["node_types"], json!([]));
  fixture.install_archive();
  let saved = success(fixture.isos(&["pkg", "config", "show", PIN], false));
  let config: toml::Value = toml::from_str(std::str::from_utf8(&saved).unwrap()).unwrap();
  assert_eq!(config["host"]["width"].as_integer(), Some(1280));
  let check = fixture.isos(&["pkg", "config", "check", PIN], false);
  assert!(check.status.success());
  let result = json_output(&check);
  assert_eq!(result["package_check"]["state"], "skipped");
  assert_eq!(result["package_check"]["reason"], "not_declared");
}

#[test]
fn toml_source_links_configuration_datatypes_and_service_dependencies() {
  let fixture = Fixture::new();
  fixture.scaffold("isos_node_v1", None, true);
  let entry = fixture.checkout.join("isos-package.toml");
  assert!(!fixture.checkout.join("isos-package.json").exists());
  assert!(!fixture.checkout.join("build.sh").exists());
  let mut spec = fixture.read_source();
  let schema: Value = serde_json::from_str(include_str!(
    "../../../contract/foundation/schemas/package/package-source-toml.v2.json"
  ))
  .unwrap();
  let validator = jsonschema::validator_for(&schema).unwrap();
  assert!(validator.is_valid(&spec));
  let v1: Value = serde_json::from_str(include_str!(
    "../../../contract/foundation/schemas/package/package-source-toml.v1.json"
  ))
  .unwrap();
  let v1_validator = jsonschema::validator_for(&v1).unwrap();
  let mut versioned = spec.clone();
  versioned["format_version"] = json!(1);
  assert!(v1_validator.is_valid(&versioned));
  versioned["compatibility"] = json!({
    "isos_min_inclusive":"0.2.2", "isos_max_exclusive":"0.3.0",
    "python_versions":["3.10","3.14"], "system_profiles":["ubuntu-22.04"]
  });
  assert!(!v1_validator.is_valid(&versioned));
  versioned["format_version"] = json!(2);
  assert!(validator.is_valid(&versioned));
  let mut legacy = spec.clone();
  let target = legacy["nodes"][0].as_object_mut().unwrap();
  target.remove("interface");
  target.insert("language".into(), json!("cpp"));
  assert!(!validator.is_valid(&legacy));
  let mut retired = spec.clone();
  retired["nodes"][0]["interface"] = json!("isos.ui.external.v1");
  assert!(!validator.is_valid(&retired));

  spec.as_object_mut().unwrap().remove("nodes");
  spec["package_config"] = json!({});
  spec["contributions"] = json!("config/contributions.json");
  spec["launch"] = json!("config/launch.json");
  spec["files"] = json!(["tools/service"]);
  assert!(validator.is_valid(&spec));
  fs::write(&entry, toml::to_string_pretty(&spec).unwrap()).unwrap();

  let type_id = "test.checker.sample@v1.0";
  let contributions = json!({"data_types":[{
    "id":type_id, "version":"1.0", "purpose":"Test sample",
    "media_type":"application/json", "codec":"json_v1",
    "schema":{"type":"object"}, "max_payload_bytes":128
  }]});
  fs::write(
    fixture.checkout.join("config/contributions.json"),
    serde_json::to_vec(&contributions).unwrap(),
  )
  .unwrap();
  let service = |id: &str| {
    json!({
      "id":id, "entrypoint":"tools/service", "config_service_type":id,
      "node_types":["eos.hardware.camera.device@v0.2"]
    })
  };
  let mut consumer = service("consumer");
  consumer["depends_on"] = json!(["provider"]);
  let launch = json!([consumer, service("provider")]);
  fs::write(
    fixture.checkout.join("config/launch.json"),
    serde_json::to_vec(&launch).unwrap(),
  )
  .unwrap();
  let descriptor_path = fixture.checkout.join("config/descriptor.json");
  let mut descriptor: Value = serde_json::from_slice(&fs::read(&descriptor_path).unwrap()).unwrap();
  let host = descriptor["sections"][1].clone();
  for name in ["consumer", "provider"] {
    let mut section = host.clone();
    section["id"] = json!(format!("services.{name}"));
    descriptor["sections"].as_array_mut().unwrap().push(section);
  }
  fs::write(descriptor_path, serde_json::to_vec(&descriptor).unwrap()).unwrap();
  let template = fixture.checkout.join("config/package.toml");
  let mut values = fs::read_to_string(&template).unwrap();
  values.push_str("\n[services.consumer]\nwidth = 1280\n\n[services.provider]\nwidth = 1280\n");
  fs::write(template, values).unwrap();
  fs::create_dir(fixture.checkout.join("tools")).unwrap();
  let program = fixture.checkout.join("tools/service");
  fs::write(&program, "#!/bin/sh\nexit 0\n").unwrap();

  let rejected = fixture.isos(
    &["pkg", "build", "--source", "checkout", "--output", "bundle"],
    true,
  );
  assert!(!rejected.status.success());
  let stderr = String::from_utf8_lossy(&rejected.stderr);
  assert!(stderr.contains("entrypoint is not executable"), "{stderr}");
  assert!(
    !fixture
      .directory
      .path()
      .join("bundle/release.json")
      .exists()
  );

  fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
  fixture.build();
  let release: Value = serde_json::from_slice(
    &fs::read(fixture.directory.path().join("bundle/release.json")).unwrap(),
  )
  .unwrap();
  assert_eq!(
    release["node_contributions"]["data_types"][0]["id"],
    type_id
  );
  assert_eq!(
    release["node_contributions"]["runtime_services"][0]["depends_on"],
    json!(["provider"])
  );
  success(fixture.isos(
    &["pkg", "add-path", fixture.checkout.to_str().unwrap()],
    false,
  ));
  let installed = fixture.isos(&["pkg", "list", "--json"], false);
  let installed = json_output(&installed);
  assert!(installed.as_array().unwrap().iter().any(|receipt| {
    receipt["id"] == "test/checker"
      && receipt["version"] == "source"
      && receipt["status"] == "verified"
  }));
}

#[test]
#[ignore = "requires bubblewrap user namespaces, CMake, and a static C++17 toolchain"]
fn guided_cpp_checker_is_admitted_before_its_first_check() {
  let fixture = Fixture::new();
  fixture.scaffold("isos_node_v1", None, true);
  fixture.set_shipped_width(1000);
  fixture.build();
  fixture.install_archive();
  fixture.assert_installed_check(1000, 1280);
}

#[test]
#[ignore = "requires bubblewrap user namespaces, Cargo dependencies, and static GNU libc"]
fn authored_rust_checker_runs_from_its_installed_archive() {
  let fixture = Fixture::new();
  let sdk = fixture.repository.join("crates/isos-node-interface");
  fixture.scaffold("isos_node_v1", None, true);
  let mut source = fixture.read_source();
  source.as_object_mut().unwrap().remove("nodes");
  source["package_config"]["checker"] = json!({"language":"rust","target":"isos-check"});
  fs::write(
    fixture.checkout.join("isos-package.toml"),
    toml::to_string_pretty(&source).unwrap(),
  )
  .unwrap();
  fs::write(
    fixture.checkout.join("Cargo.toml"),
    format!(
      r#"[workspace]
[package]
name = "fixture-checker"
version = "0.1.0"
edition = "2024"
[dependencies]
isos-node-interface = {{ path = {sdk:?} }}
"#
    ),
  )
  .unwrap();
  fs::create_dir_all(fixture.checkout.join("src/bin")).unwrap();
  fs::write(
    fixture.checkout.join("src/bin/isos-check.rs"),
    include_str!("../../../crates/isos-server/src/app/cli/package/authoring/check.rs.in"),
  )
  .unwrap();
  fs::copy(
    fixture.repository.join("Cargo.lock"),
    fixture.checkout.join("Cargo.lock"),
  )
  .unwrap();
  fixture.build();
  fixture.install_archive();
  fixture.assert_installed_check(1280, 1000);
}

#[test]
#[ignore = "requires bubblewrap user namespaces, ISOS_EI_TEST_PYTHON and local CPython 3.10–3.14"]
fn guided_python_checker_runs_from_its_installed_runtime() {
  let fixture = Fixture::new();
  let python = std::env::var_os("ISOS_EI_TEST_PYTHON").expect("prepared EI SDK interpreter");
  fixture.scaffold("ei.owner.stage.v1", Some(&python), true);
  let missing = fixture.isos(
    &["pkg", "build", "--source", "checkout", "--output", "bundle"],
    true,
  );
  assert!(!missing.status.success());
  assert!(
    String::from_utf8_lossy(&missing.stderr).contains("isos pkg prepare-checker-runtime"),
    "{}",
    String::from_utf8_lossy(&missing.stderr)
  );
  assert!(
    !fixture
      .directory
      .path()
      .join("bundle/release.json")
      .exists()
  );
  assert!(
    !fixture
      .directory
      .path()
      .join("bundle/payload.tar.gz")
      .exists()
  );

  let runtime = fixture.directory.path().join("checker-runtime");
  let interpreter = std::env::var("ISOS_TEST_CPYTHON").ok();
  let args = interpreter
    .as_deref()
    .map_or_else(Vec::new, |python| vec!["--python", python]);
  success(fixture.prepare_python_runtime(&args));
  assert_prepared_runtime(&runtime);

  let own_file = runtime.join("keep.txt");
  let standard_library = runtime.join(format!("lib/python3{}.zip", runtime_minor(&runtime)));
  let original = fs::read(&standard_library).unwrap();
  fs::write(&own_file, b"author-owned runtime data").unwrap();
  let duplicate = fixture.prepare_python_runtime(&args);
  assert!(!duplicate.status.success());
  assert!(String::from_utf8_lossy(&duplicate.stderr).contains("already exists"));
  assert_eq!(fs::read(&own_file).unwrap(), b"author-owned runtime data");
  assert_eq!(fs::read(standard_library).unwrap(), original);
  fs::remove_file(own_file).unwrap();
  fs::rename(runtime, fixture.checkout.join("checker-runtime")).unwrap();

  fixture.build();
  fixture.install_archive();
  fixture.assert_installed_check(1280, 1000);
}

#[test]
#[ignore = "requires a local glibc CPython 3.10–3.14 interpreter"]
fn checker_runtime_preparation_accepts_an_explicit_interpreter_and_output() {
  let fixture = Fixture::new();
  let python = std::env::var("ISOS_TEST_CPYTHON").unwrap_or_else(|_| "/usr/bin/python3".into());
  success(fixture.prepare_python_runtime(&["--python", &python, "--output", "explicit-runtime"]));
  assert_prepared_runtime(&fixture.directory.path().join("explicit-runtime"));
  assert!(!fixture.directory.path().join("checker-runtime").exists());
}

#[test]
fn failing_checker_runtime_preparation_leaves_no_output_or_temporary_tree() {
  let fixture = Fixture::new();
  let work = fixture.directory.path();
  let interpreter = work.join("failing-python");
  fs::write(
    &interpreter,
    r#"#!/bin/sh
set -eu
for candidate do :; done
mkdir "$candidate"
printf partial > "$candidate/stdlib"
exit 23
"#,
  )
  .unwrap();
  fs::set_permissions(&interpreter, fs::Permissions::from_mode(0o700)).unwrap();
  let failed = fixture.prepare_python_runtime(&["--python", interpreter.to_str().unwrap()]);
  assert!(!failed.status.success());
  let message = String::from_utf8_lossy(&failed.stderr);
  assert!(
    message.contains("Python checker runtime preparation failed"),
    "{message}"
  );
  assert!(message.contains("exit status: 23"), "{message}");
  let entries = fs::read_dir(work)
    .unwrap()
    .map(|entry| entry.unwrap().file_name())
    .collect::<Vec<_>>();
  assert_eq!(entries, ["failing-python"]);
}

#[test]
fn checker_kit_requires_an_explicit_digest_and_excludes_local_preparation() {
  let fixture = Fixture::new();
  let work = fixture.directory.path();
  let digest = write_kit(&work.join("kit.tar.gz"), |_| {});
  let before = entries(work);
  for (args, error) in [
    (vec!["--kit", "kit.tar.gz"], "--sha256"),
    (vec!["--sha256", &digest], "--kit"),
    (
      vec!["--kit", "kit.tar.gz", "--sha256", "deadbeef"],
      "64-digit",
    ),
    (
      vec!["--kit", "kit.tar.gz", "--sha256", &"0".repeat(64)],
      "SHA-256 mismatch",
    ),
    (
      vec![
        "--kit",
        "kit.tar.gz",
        "--sha256",
        &digest,
        "--python",
        "/nonexistent/python3.12",
      ],
      "cannot be used with",
    ),
  ] {
    assert_kit_rejected(kit_import(&fixture, &args), error);
    assert_eq!(
      entries(work),
      before,
      "a rejected import left a staging tree"
    );
  }
}

#[test]
fn checker_kit_rejects_unsafe_archive_contents_without_creating_output() {
  let fixture = Fixture::new();
  let work = fixture.directory.path();
  fs::write(work.join("keep"), b"original").unwrap();
  for (member, kind, error) in [
    ("runtime/../../keep", tar::EntryType::Regular, "unsafe path"),
    (
      "/runtime/bin/python3.12",
      tar::EntryType::Regular,
      "unsafe path",
    ),
    (
      "runtime/bin/python3.12",
      tar::EntryType::Symlink,
      "link or unsupported entry",
    ),
    (
      "runtime/bin/python3.12",
      tar::EntryType::Link,
      "link or unsupported entry",
    ),
    (
      "runtime/bin/python3.12",
      tar::EntryType::Fifo,
      "link or unsupported entry",
    ),
    (
      "runtime/pax",
      tar::EntryType::XHeader,
      "link or unsupported entry",
    ),
    ("runtime", tar::EntryType::Directory, "duplicate path"),
    (
      "unrelated",
      tar::EntryType::Directory,
      "only the runtime directory",
    ),
  ] {
    let digest = write_kit(&work.join("kit.tar.gz"), |archive| {
      kit_entry(archive, "runtime", tar::EntryType::Directory, b"");
      let bytes: &[u8] = if kind.is_file() { b"replacement" } else { b"" };
      kit_entry(archive, member, kind, bytes);
    });
    let before = entries(work);
    let output = kit_import(&fixture, &["--kit", "kit.tar.gz", "--sha256", &digest]);
    assert_kit_rejected(output, error);
    assert_eq!(
      entries(work),
      before,
      "{member} left output or temporary files"
    );
    assert_eq!(fs::read(work.join("keep")).unwrap(), b"original");
  }
}

#[test]
fn checker_kit_rejects_rehashed_corrupt_or_nonzero_gzip_tails() {
  let fixture = Fixture::new();
  let work = fixture.directory.path();
  let kit = work.join("kit.tar.gz");
  write_kit(&kit, |archive| {
    kit_entry(archive, "runtime", tar::EntryType::Directory, b"");
  });
  let clean = fs::read(&kit).unwrap();
  let mut corrupt_footer = clean.clone();
  let checksum_offset = corrupt_footer.len() - 8;
  corrupt_footer[checksum_offset] ^= 1;
  let mut extra_member = flate2::write::GzEncoder::new(clean.clone(), flate2::Compression::fast());
  extra_member
    .write_all(b"nonzero bytes after TAR padding")
    .unwrap();

  for (bytes, diagnostic) in [
    (corrupt_footer, "gzip stream"),
    (
      [clean.as_slice(), b"invalid gzip member"].concat(),
      "gzip stream",
    ),
    (
      extra_member.finish().unwrap(),
      "nonzero data after its TAR entries",
    ),
  ] {
    let digest = hex::encode(Sha256::digest(&bytes));
    fs::write(&kit, bytes).unwrap();
    assert_kit_rejected(
      kit_import(&fixture, &["--kit", "kit.tar.gz", "--sha256", &digest]),
      diagnostic,
    );
    assert_eq!(entries(work), ["kit.tar.gz"]);
  }
}

#[test]
#[ignore = "requires bubblewrap user namespaces, ISOS_EI_TEST_PYTHON and local glibc CPython 3.10–3.14"]
fn imported_python_checker_kit_runs_from_its_installed_archive() {
  let fixture = Fixture::new();
  let work = fixture.directory.path();
  let interpreter =
    std::env::var("ISOS_TEST_CPYTHON").unwrap_or_else(|_| "/usr/bin/python3".into());
  success(fixture.prepare_python_runtime(&[
    "--python",
    &interpreter,
    "--output",
    "prepared-runtime",
  ]));
  let prepared = work.join("prepared-runtime");
  let kit = work.join("kit.tar.gz");
  let digest = write_kit(&kit, |archive| {
    archive.append_dir_all("runtime", &prepared).unwrap()
  });
  let imported = work.join("checker-runtime");
  // The import command has empty PATH and no host Python environment.
  success(kit_import(
    &fixture,
    &["--kit", "kit.tar.gz", "--sha256", &digest],
  ));
  assert_prepared_runtime(&imported);
  for folder in ["bin", "lib"] {
    let source = prepared.join(folder);
    assert_eq!(entries(&imported.join(folder)), entries(&source));
    for name in entries(&source) {
      let original = source.join(&name);
      let imported_file = imported.join(folder).join(name);
      assert_eq!(
        fs::read(&imported_file).unwrap(),
        fs::read(&original).unwrap()
      );
      assert_eq!(
        fs::metadata(imported_file).unwrap().permissions().mode() & 0o777,
        fs::metadata(original).unwrap().permissions().mode() & 0o777,
      );
    }
  }

  let keep = imported.join("preserve.txt");
  fs::write(&keep, b"existing operator data").unwrap();
  assert_kit_rejected(
    kit_import(&fixture, &["--kit", "kit.tar.gz", "--sha256", &digest]),
    "already exists",
  );
  assert_eq!(fs::read(&keep).unwrap(), b"existing operator data");
  fs::remove_file(keep).unwrap();

  for executable in [
    format!("bin/python3.{}", runtime_minor(&prepared)),
    "lib/loader.so".to_owned(),
  ] {
    let binary_path = prepared.join(executable);
    let original = fs::read(&binary_path).unwrap();
    let mut other_arch = original.clone();
    assert_eq!(&other_arch[..6], b"\x7fELF\x02\x01");
    let foreign_machine = match u16::from_le_bytes(other_arch[18..20].try_into().unwrap()) {
      62 => 183_u16,
      183 => 62_u16,
      machine => panic!("unexpected authentic runtime ELF machine {machine}"),
    };
    other_arch[18..20].copy_from_slice(&foreign_machine.to_le_bytes());
    fs::write(&binary_path, other_arch).unwrap();
    let foreign = write_kit(&kit, |archive| {
      archive.append_dir_all("runtime", &prepared).unwrap()
    });
    let before = entries(work);
    assert_kit_rejected(
      kit_import(
        &fixture,
        &[
          "--kit",
          "kit.tar.gz",
          "--sha256",
          &foreign,
          "--output",
          "foreign-runtime",
        ],
      ),
      "ELF architecture differs",
    );
    assert_eq!(
      entries(work),
      before,
      "architecture rejection published files"
    );
    fs::write(binary_path, original).unwrap();
  }

  let sdk = std::env::var_os("ISOS_EI_TEST_PYTHON").expect("prepared EI SDK interpreter");
  fixture.scaffold("ei.owner.stage.v1", Some(&sdk), true);
  fs::remove_file(kit).unwrap();
  fs::remove_dir_all(prepared).unwrap();
  fs::rename(imported, fixture.checkout.join("checker-runtime")).unwrap();
  fixture.build();
  fixture.install_archive();
  fixture.assert_installed_check(1280, 1000);
}
