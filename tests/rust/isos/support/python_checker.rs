use super::*;
use std::io::Write;

#[test]
#[ignore = "requires bubblewrap user namespaces and a local CPython 3.10–3.14 runtime for the fixture"]
fn python_checker_installs_from_an_offline_archive_and_uses_only_pinned_runtime() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  let bundle = home.join("bundle");
  fs::create_dir(&bundle).unwrap();
  let script = bundle.join("checker.py");
  fs::write(
    &script,
    r#"
import os
import sys
from isos_package_check import Reply, serve_stdio

def check(request):
    assert sys.prefix == "/python"
    assert not os.path.exists("/etc/passwd")
    assert not os.path.exists("/usr/bin/python3")
    with open(request.inputs["sample"].path, "rb") as sample:
        accepted = sample.read() == b"approved fixture\n"
    if accepted:
        return Reply("ok", "Packaged Python accepted")
    return Reply("error", "Packaged Python rejected", "/host/reference")

serve_stdio(check)
"#,
  )
  .unwrap();
  let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
  let fixture_python = std::env::var_os("ISOS_TEST_CPYTHON").unwrap_or("python3".into());
  let files: Vec<String> = serde_json::from_slice(&success(
    Command::new(fixture_python)
      .arg(repository.join("tests/rust/isos/fixtures/package_check_python.py"))
      .arg(bundle.join("python-runtime"))
      .arg(repository.join("ei/lib/node/package_check.py"))
      .output()
      .unwrap(),
  ))
  .unwrap();
  let runtime: Vec<_> = files.iter().map(|path| {
    json!({"path":path,"sha256":digest(fs::read(bundle.join("python-runtime").join(path)).unwrap())})
  }).collect();
  write_descriptor(
    &bundle,
    "0.4.0",
    json!({
      "entrypoint":"checker.py","sha256":digest(fs::read(&script).unwrap()),
      "inputs":[{"id":"sample","section":"host","field":"reference"}],
      "python":{"root":"python-runtime","files":runtime}
    }),
  );
  let mut release: Value =
    serde_json::from_slice(&fs::read(bundle.join("release.json")).unwrap()).unwrap();
  let archive = home.join("asset.tgz");
  let manifest = home.join("release.json");
  let install_command = || {
    let mut command = manager(home);
    command
      .args(["pkg", "install", "--manifest"])
      .arg(&manifest)
      .arg("--asset")
      .arg(&archive)
      .arg("--allow-unapproved");
    command
  };
  let install = || {
    let preview = install_command().output().unwrap();
    let plan: Value = serde_json::from_slice(&preview.stdout)
      .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&preview.stderr)));
    assert!(!preview.status.success());
    assert_eq!(plan["download_bytes"], 0);
    install_command()
      .args(["--approve-plan", plan["approval"].as_str().unwrap()])
      .output()
      .unwrap()
  };
  let make_archive = |release: &mut Value| {
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
      fs::File::create(&archive).unwrap(),
      flate2::Compression::fast(),
    ));
    for name in ["checker.py", "descriptor.json", "package.toml"] {
      tar.append_path_with_name(bundle.join(name), name).unwrap();
    }
    for file in &files {
      let path = Path::new("python-runtime").join(file);
      tar.append_path_with_name(bundle.join(&path), path).unwrap();
    }
    tar.into_inner().unwrap().finish().unwrap();
    let contents = fs::read(&archive).unwrap();
    release["assets"][0]["size_bytes"] = json!(contents.len());
    release["assets"][0]["sha256"] = json!(digest(contents));
    fs::write(&manifest, release.to_string()).unwrap();
  };
  let stdlib_path = files
    .iter()
    .find(|path| path.starts_with("lib/python3") && path.ends_with(".zip"))
    .unwrap();
  let stdlib = bundle.join("python-runtime").join(stdlib_path);
  let original = fs::read(&stdlib).unwrap();
  fs::OpenOptions::new()
    .append(true)
    .open(&stdlib)
    .unwrap()
    .write_all(b"modified")
    .unwrap();
  make_archive(&mut release);
  assert!(!install().status.success());
  let inventory = success(
    manager(home)
      .args(["pkg", "list", "--json"])
      .output()
      .unwrap(),
  );
  assert_eq!(
    serde_json::from_slice::<Value>(&inventory).unwrap(),
    json!([])
  );
  fs::write(stdlib, original).unwrap();
  make_archive(&mut release);
  success(install());
  fs::remove_dir_all(bundle).unwrap();
  fs::remove_file(archive).unwrap();

  let reference = home.join("reference.txt");
  let draft = home.join("draft.toml");
  fs::write(&reference, APPROVED).unwrap();
  fs::write(
    &draft,
    format!(
      "{CONFIG_TEMPLATE}[host]\nreference = {}\n",
      json!(reference.to_str().unwrap())
    ),
  )
  .unwrap();
  let check = || {
    manager(home)
      .args(["pkg", "config", "check", PIN])
      .arg(&draft)
      .output()
      .unwrap()
  };
  let accepted: Value = serde_json::from_slice(&success(check())).unwrap();
  assert_eq!(
    accepted["package_check"]["message"],
    "Packaged Python accepted"
  );
  fs::write(reference, MODIFIED).unwrap();
  let failed = check();
  assert!(!failed.status.success());
  let rejected: Value = serde_json::from_slice(&failed.stdout).unwrap();
  assert_eq!(
    rejected["package_check"]["message"],
    "Packaged Python rejected"
  );
  assert_eq!(rejected["package_check"]["path"], "/host/reference");

  let installed = home
    .join("data/isos/state/packages/test/reference/1.0.0/python-runtime")
    .join(stdlib_path);
  fs::OpenOptions::new()
    .append(true)
    .open(installed)
    .unwrap()
    .write_all(b"tampered after install")
    .unwrap();
  let tampered = check();
  assert!(!tampered.status.success());
  assert!(!String::from_utf8_lossy(&tampered.stdout).contains("Packaged Python"));
}
