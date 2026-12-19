//! Digest-bound files for a Python checker runtime inside the package sandbox.

use super::{copy_asset, verify_asset};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
  collections::BTreeSet,
  fs,
  io::{self, Read, Write},
  os::unix::fs::OpenOptionsExt,
  path::Path,
  process::Command,
};

#[cfg(test)]
const INTERPRETER: &str = "bin/python3.12";
#[cfg(test)]
const STANDARD_LIBRARY: &str = "lib/python312.zip";
const LOADER: &str = "lib/loader.so";
const AUTHOR_MODULES: &str = "lib/checker.zip";
const PYTHON_MINORS: [&str; 5] = ["10", "11", "12", "13", "14"];
const MAX_FILES: usize = 128;
const MAX_RUNTIME_BYTES: u64 = 64 * 1_048_576;
const MAX_KIT_BYTES: u64 = MAX_RUNTIME_BYTES + 2 * 1_048_576;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PythonRuntime {
  pub root: String,
  pub files: Vec<RuntimeFile>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeFile {
  pub path: String,
  pub sha256: String,
}

impl PythonRuntime {
  /// Import a checksum-pinned runtime kit without running any archive contents.
  pub(crate) fn stage_kit(archive: &Path, sha256: &str, staging: &Path) -> Result<()> {
    ensure!(
      sha256.len() == 64 && sha256.bytes().all(|byte| byte.is_ascii_hexdigit()),
      "expected a 64-digit checker runtime kit SHA-256"
    );
    let archive = std::path::absolute(archive)?;
    let name = archive
      .file_name()
      .and_then(|name| name.to_str())
      .context("checker runtime kit filename must be UTF-8")?;
    let parent = archive
      .parent()
      .context("checker runtime kit has no parent")?;
    let snapshot = staging.join("kit.tar.gz");
    let (_, actual) = copy_asset(
      parent,
      name,
      false,
      MAX_KIT_BYTES,
      fs::File::create(&snapshot)?,
    )
    .context("read checker runtime kit")?;
    ensure!(
      actual.eq_ignore_ascii_case(sha256),
      "checker runtime kit SHA-256 mismatch"
    );

    let extracted = staging.join("extracted");
    fs::create_dir(&extracted)?;
    let mut reader =
      flate2::read::MultiGzDecoder::new(fs::File::open(snapshot)?).take(MAX_KIT_BYTES);
    super::super::unpack_tar(&mut reader, &extracted, Some(MAX_RUNTIME_BYTES), true)
      .context("extract checker runtime kit")?;
    // Drain the TAR padding to validate the gzip trailer and bound expanded headers.
    let mut padding = [0; 8192];
    loop {
      let count = reader
        .read(&mut padding)
        .context("finish checker runtime kit gzip stream")?;
      if count == 0 {
        break;
      }
      ensure!(
        padding[..count].iter().all(|byte| *byte == 0),
        "checker runtime kit has nonzero data after its TAR entries"
      );
    }
    ensure!(
      reader.limit() > 0,
      "checker runtime kit exceeds its expansion limit"
    );
    let mut roots = fs::read_dir(&extracted)?;
    let only = roots.next().transpose()?;
    ensure!(
      only.is_some_and(|entry| entry.file_name() == "runtime") && roots.next().is_none(),
      "checker runtime kit must contain only the runtime directory"
    );
    let runtime = Self::stage_source(&extracted, "runtime", staging, "verified")?;
    let interpreter = format!("bin/python3.{}", runtime.python_minor()?);
    for path in [interpreter.as_str(), LOADER] {
      verify_kit_architecture(&staging.join("verified").join(path))?;
    }
    Ok(())
  }

  /// Stage a package author's curated runtime using the same layout and bounds as Check.
  pub(crate) fn stage_source(
    source: &Path,
    relative: &str,
    staging: &Path,
    destination: &str,
  ) -> Result<Self> {
    ensure!(
      valid_root(relative),
      "invalid Python checker runtime source"
    );
    ensure!(
      valid_root(destination),
      "invalid Python checker archive runtime root"
    );
    let mut source_runtime = source.to_path_buf();
    for part in relative.split('/') {
      source_runtime.push(part);
      ensure!(
        fs::symlink_metadata(&source_runtime)?.file_type().is_dir(),
        "Python checker runtime source must be a regular directory"
      );
    }

    let mut directories = vec![String::new()];
    let mut paths = Vec::new();
    while let Some(directory) = directories.pop() {
      for entry in fs::read_dir(source_runtime.join(&directory))? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name
          .to_str()
          .context("Python checker runtime path is not UTF-8")?;
        let path = if directory.is_empty() {
          name.to_owned()
        } else {
          format!("{directory}/{name}")
        };
        let kind = entry.file_type()?;
        if kind.is_dir() {
          ensure!(
            matches!(path.as_str(), "bin" | "lib")
              || PYTHON_MINORS.iter().any(|minor| {
                path == format!("lib/python3.{minor}")
                  || path == format!("lib/python3.{minor}/lib-dynload")
              }),
            "unsupported Python checker runtime directory {path}"
          );
          directories.push(path);
        } else {
          ensure!(
            kind.is_file() && PYTHON_MINORS.iter().any(|minor| runtime_path(&path, minor)),
            "unsupported Python checker runtime file {path}"
          );
          ensure!(
            paths.len() < MAX_FILES,
            "Python checker runtime exceeds its file count limit"
          );
          paths.push(path);
        }
      }
    }
    paths.sort_unstable();

    let mut files = Vec::new();
    let mut remaining = MAX_RUNTIME_BYTES;
    for path in paths {
      let staged = staging.join(destination).join(&path);
      fs::create_dir_all(
        staged
          .parent()
          .context("Python runtime file has no parent")?,
      )?;
      let (size, sha256) = copy_asset(
        source,
        &format!("{relative}/{path}"),
        false,
        remaining,
        fs::File::create(staged)?,
      )
      .with_context(|| format!("stage Python checker runtime file {path}"))?;
      remaining -= size;
      files.push(RuntimeFile { path, sha256 });
    }
    let runtime = Self {
      root: destination.to_owned(),
      files,
    };
    runtime.validate()?;
    Ok(runtime)
  }

  pub(super) fn validate(&self) -> Result<()> {
    ensure!(
      valid_root(&self.root),
      "invalid Python checker runtime root"
    );
    ensure!(
      self.files.len() <= MAX_FILES,
      "Python checker runtime exceeds its file count limit"
    );
    let minor = self.python_minor()?;
    let mut paths = BTreeSet::new();
    for file in &self.files {
      ensure!(
        runtime_path(&file.path, minor) && paths.insert(file.path.as_str()),
        "invalid or duplicate Python checker runtime path"
      );
      ensure!(
        file.sha256.len() == 64 && file.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "invalid Python checker runtime digest"
      );
    }
    ensure!(
      paths.contains(format!("lib/python3{minor}.zip").as_str()),
      "Python checker runtime requires matching interpreter and standard-library ZIP"
    );
    Ok(())
  }

  /// The exact runtime minor version is bound by the declared interpreter path.
  pub(crate) fn python_minor(&self) -> Result<&'static str> {
    let mut versions = PYTHON_MINORS
      .into_iter()
      .filter(|minor| self.has(&format!("bin/python3.{minor}")));
    let minor = versions
      .next()
      .context("Python checker runtime requires CPython 3.10–3.14")?;
    ensure!(
      versions.next().is_none(),
      "Python checker runtime must have exactly one interpreter"
    );
    Ok(minor)
  }

  pub(super) fn verify(&self, package: &Path) -> Result<()> {
    self.transfer(package, None)
  }

  pub(super) fn mount(&self, package: &Path, staged: &Path, command: &mut Command) -> Result<()> {
    self.transfer(package, Some(staged))?;
    command
      .arg("--ro-bind")
      .arg(staged)
      .arg("/python")
      .args(["--setenv", "PYTHONHOME", "/python"]);
    if self.has(AUTHOR_MODULES) {
      command.args(["--setenv", "PYTHONPATH", "/python/lib/checker.zip"]);
    }
    Ok(())
  }

  pub(super) fn invoke(&self, command: &mut Command) -> Result<()> {
    let minor = self.python_minor()?;
    if self.has(LOADER) {
      command.args(["/python/lib/loader.so", "--library-path", "/python/lib"]);
    }
    command.arg(format!("/python/bin/python3.{minor}"));
    command.args(["-s", "-S", "-B", "-X", "utf8"]);
    if minor == "10" {
      // Python 3.10 predates -P. Remove the implicit current-directory entry
      // before executing the verified checker in its normal __main__ namespace.
      command.args(["-c", "import sys; sys.path.pop(0); __file__ = '/check'; sys.argv[:] = ['/check']; exec(compile(open(__file__, 'rb').read(), __file__, 'exec'))"]);
    } else {
      command.args(["-P", "/check"]);
    }
    Ok(())
  }

  fn has(&self, path: &str) -> bool {
    self.files.iter().any(|file| file.path == path)
  }

  fn transfer(&self, package: &Path, staged: Option<&Path>) -> Result<()> {
    self.validate()?;
    let mut remaining = MAX_RUNTIME_BYTES;
    for file in &self.files {
      let relative = format!("{}/{}", self.root, file.path);
      let mut destination: Box<dyn Write> = if let Some(directory) = staged {
        let path = directory.join(&file.path);
        fs::create_dir_all(path.parent().context("Python runtime file has no parent")?)?;
        let mode =
          if file.path == LOADER || file.path == format!("bin/python3.{}", self.python_minor()?) {
            0o500
          } else {
            0o400
          };
        Box::new(
          fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(path)?,
        )
      } else {
        Box::new(io::sink())
      };
      let size = verify_asset(
        package,
        &relative,
        false,
        &file.sha256,
        remaining,
        &mut destination,
      )
      .with_context(|| format!("verify Python checker runtime file {}", file.path))?;
      remaining -= size;
    }
    Ok(())
  }
}

fn verify_kit_architecture(path: &Path) -> Result<()> {
  let machine = match std::env::consts::ARCH {
    "x86_64" => 62,
    "aarch64" => 183,
    _ => anyhow::bail!("checker runtime kits require Linux x86_64 or aarch64"),
  };
  let mut header = [0; 20];
  fs::File::open(path)
    .and_then(|mut file| file.read_exact(&mut header))
    .with_context(|| format!("read checker runtime kit ELF header {}", path.display()))?;
  ensure!(
    header.starts_with(b"\x7fELF\x02\x01\x01")
      && u16::from_le_bytes([header[18], header[19]]) == machine,
    "checker runtime kit ELF architecture differs from {}: {}",
    std::env::consts::ARCH,
    path.display()
  );
  Ok(())
}

fn valid_root(root: &str) -> bool {
  root
    .split('/')
    .all(|part| !matches!(part, "" | "." | "..") && !part.chars().any(char::is_control))
}

fn runtime_path(path: &str, minor: &str) -> bool {
  matches!(path, LOADER | AUTHOR_MODULES)
    || path == format!("bin/python3.{minor}")
    || path == format!("lib/python3{minor}.zip")
    || path
      .strip_prefix(format!("lib/python3.{minor}/lib-dynload/").as_str())
      .is_some_and(shared_object)
    || path.strip_prefix("lib/").is_some_and(shared_object)
}

fn shared_object(name: &str) -> bool {
  name.len() <= 128
    && name
      .bytes()
      .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b'+'))
    && name.rsplit_once(".so").is_some_and(|(stem, suffix)| {
      !stem.is_empty() && (suffix.is_empty() || suffix.starts_with('.'))
    })
}

#[cfg(test)]
mod tests {
  use super::*;
  use sha2::{Digest, Sha256};

  #[test]
  fn rejects_incomplete_runtime_paths_and_duplicate_inventory() {
    let entry = |path: &str| RuntimeFile {
      path: path.to_owned(),
      sha256: "0".repeat(64),
    };
    let mut runtime = PythonRuntime {
      root: "checker/runtime".into(),
      files: vec![entry(INTERPRETER)],
    };
    assert!(runtime.validate().is_err());
    runtime.files.push(entry(STANDARD_LIBRARY));
    assert!(runtime.validate().is_ok());
    runtime.files.push(entry(INTERPRETER));
    assert!(runtime.validate().is_err());
    runtime.files.pop();
    for path in [
      "lib/../libfoo.so",
      "lib/python3.12/os.py",
      "bin/python3.13",
      "lib/libfoo.so/not",
    ] {
      runtime.files.push(entry(path));
      assert!(runtime.validate().is_err());
      runtime.files.pop();
    }
    runtime.root = "../runtime".into();
    assert!(runtime.validate().is_err());
  }

  #[test]
  fn accepts_each_supported_interpreter_with_its_matching_library() {
    for minor in PYTHON_MINORS {
      let entry = |path: String| RuntimeFile {
        path,
        sha256: "0".repeat(64),
      };
      let mut runtime = PythonRuntime {
        root: "runtime".into(),
        files: vec![
          entry(format!("bin/python3.{minor}")),
          entry(format!("lib/python3{minor}.zip")),
          entry(format!("lib/python3.{minor}/lib-dynload/example.so")),
        ],
      };
      assert_eq!(runtime.python_minor().unwrap(), minor);
      assert!(runtime.validate().is_ok());
      let mut command = Command::new("bwrap");
      runtime.invoke(&mut command).unwrap();
      assert!(
        command
          .get_args()
          .any(|arg| arg == format!("/python/bin/python3.{minor}").as_str())
      );
      runtime.files[1].path = "lib/python39.zip".into();
      assert!(runtime.validate().is_err());
    }
  }

  #[test]
  fn verifies_runtime_contents_and_stages_only_declared_files() {
    let package = tempfile::tempdir().unwrap();
    let root = package.path().join("checker/runtime");
    fs::create_dir_all(root.join("bin")).unwrap();
    fs::create_dir_all(root.join("lib")).unwrap();
    let interpreter = b"interpreter fixture";
    let standard_library = b"library fixture";
    fs::write(root.join(INTERPRETER), interpreter).unwrap();
    fs::write(root.join(STANDARD_LIBRARY), standard_library).unwrap();
    fs::write(root.join("lib/private.bin"), b"not in inventory").unwrap();
    let runtime = PythonRuntime {
      root: "checker/runtime".into(),
      files: [
        (INTERPRETER, interpreter.as_slice()),
        (STANDARD_LIBRARY, standard_library.as_slice()),
      ]
      .into_iter()
      .map(|(path, bytes)| RuntimeFile {
        path: path.into(),
        sha256: hex::encode(Sha256::digest(bytes)),
      })
      .collect(),
    };
    runtime.verify(package.path()).unwrap();
    let stage = tempfile::tempdir().unwrap();
    let target = stage.path().join("python");
    runtime.transfer(package.path(), Some(&target)).unwrap();
    assert_eq!(fs::read(target.join(INTERPRETER)).unwrap(), interpreter);
    assert_eq!(
      fs::read(target.join(STANDARD_LIBRARY)).unwrap(),
      standard_library
    );
    assert!(!target.join("lib/private.bin").exists());
    fs::write(root.join(INTERPRETER), b"changed interpreter").unwrap();
    assert!(runtime.verify(package.path()).is_err());
  }

  #[test]
  fn authoring_seals_canonical_runtime_members_and_rejects_unexpected_entries() {
    let checkout = tempfile::tempdir().unwrap();
    let source = checkout.path().join("runtime");
    fs::create_dir_all(source.join("bin")).unwrap();
    fs::create_dir_all(source.join("lib")).unwrap();
    fs::write(source.join(INTERPRETER), b"interpreter fixture").unwrap();
    fs::write(source.join(STANDARD_LIBRARY), b"stdlib fixture").unwrap();
    let unexpected = source.join("lib/config.toml");
    fs::write(&unexpected, b"outside runtime layout").unwrap();
    let staging = tempfile::tempdir().unwrap();
    let stage = || {
      PythonRuntime::stage_source(
        checkout.path(),
        "runtime",
        staging.path(),
        "configuration/runtime",
      )
    };
    assert!(stage().is_err());
    fs::remove_file(unexpected).unwrap();
    let link = source.join("lib/alias.so");
    std::os::unix::fs::symlink(source.join(INTERPRETER), &link).unwrap();
    assert!(stage().is_err());
    fs::remove_file(link).unwrap();

    let nested = staging.path().join("private");
    fs::create_dir(&nested).unwrap();
    assert!(
      PythonRuntime::stage_source(checkout.path(), "runtime", &nested, "../unexpected").is_err()
    );
    assert!(!staging.path().join("unexpected").exists());
    let runtime = stage().unwrap();
    assert_eq!(runtime.root, "configuration/runtime");
    assert_eq!(runtime.files.len(), 2);
    assert_eq!(runtime.files[0].path, INTERPRETER);
    assert_eq!(runtime.files[1].path, STANDARD_LIBRARY);
    runtime.verify(staging.path()).unwrap();
  }

  #[test]
  fn enforces_runtime_inventory_and_byte_limits() {
    let files = [INTERPRETER.to_owned(), STANDARD_LIBRARY.to_owned()]
      .into_iter()
      .chain((0..MAX_FILES - 1).map(|index| format!("lib/module{index}.so")));
    let mut runtime = PythonRuntime {
      root: "runtime".into(),
      files: files
        .map(|path| RuntimeFile {
          path,
          sha256: "0".repeat(64),
        })
        .collect(),
    };
    assert!(runtime.validate().is_err());
    runtime.files.truncate(2);
    let temp = tempfile::tempdir().unwrap();
    let interpreter = temp.path().join("runtime").join(INTERPRETER);
    fs::create_dir_all(interpreter.parent().unwrap()).unwrap();
    fs::File::create(interpreter)
      .unwrap()
      .set_len(MAX_RUNTIME_BYTES + 1)
      .unwrap();
    let error = runtime.verify(temp.path()).unwrap_err();
    assert!(format!("{error:#}").contains("exceeds its size limit"));
  }
}
