"""Stubbed integration checks for the root product installer."""

from __future__ import annotations

import hashlib
import json
import os
import pathlib
import shutil
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]


class ProductInstallerTest(unittest.TestCase):
  def setUp(self) -> None:
    self.temp = tempfile.TemporaryDirectory()
    self.addCleanup(self.temp.cleanup)
    self.root = pathlib.Path(self.temp.name)
    self.checkout = self.root / "test checkout"
    self.prefix = self.root / "prefix"
    self.checkout.mkdir()
    shutil.copy2(ROOT / "install.sh", self.checkout / "install.sh")
    shutil.copy2(ROOT / "isos.sh", self.checkout / "isos.sh")
    # The all-component dev build invokes only the local source rebuild.
    launcher = self.checkout / "isos"
    launcher.write_text(
      '#!/bin/sh\n[ "$ISOS_MODE:$*" = "dev:pkg rebuild-sources" ]\n'
    )
    launcher.chmod(0o755)
    (self.checkout / "scripts").mkdir()
    for name in (
      "jsonl_log.py",
      "install_config.py",
      "load_env.py",
      "log_directory.py",
      "authoring_sdk_inventory.py",
    ):
      shutil.copy2(ROOT / "scripts" / name, self.checkout / "scripts" / name)
    # The installer validates the separate EOS contract build before staging.
    # This fixture supplies stub build outputs for the packaging boundary.
    (self.checkout / "scripts/generate_client_contracts.mjs").write_text(
      "// Client projection is covered by the real schema build tests.\n"
    )
    (self.checkout / "scripts/contract_manifest.py").write_text("pass\n")
    (self.checkout / "scripts/stage_install_contracts.py").write_text(
      "from pathlib import Path\n"
      "from shutil import copytree\n"
      "import sys\n"
      "args = sys.argv\n"
      "source = Path(args[args.index('--source') + 1])\n"
      "output = Path(args[args.index('--output') + 1])\n"
      "copytree(source, output)\n"
      "copytree(Path(args[args.index('--generated-schemas') + 1]), output / 'schemas')\n"
    )
    (self.checkout / "scripts/stage_rust_authoring_sdk.py").write_text(
      "from pathlib import Path\n"
      "import sys\n"
      "output = Path(sys.argv[sys.argv.index('--output') + 1])\n"
      "output.mkdir()\n"
      "(output / 'Cargo.toml').write_text('SDK source fixture')\n"
    )
    for relative in (
      "crates/eos-node-interface/include/isos_node_v1.hpp",
      "crates/eos-node-interface/include/isos_node_json.hpp",
      "contract/node/isos_node_v1.h",
    ):
      header = self.checkout / relative
      header.parent.mkdir(parents=True, exist_ok=True)
      shutil.copy2(ROOT / relative, header)
    (self.checkout / "ei/lib").mkdir(parents=True)
    shutil.copy2(ROOT / "ei/lib/dotenv.py", self.checkout / "ei/lib/dotenv.py")
    (self.checkout / "scripts/ui_build_cache.py").write_text(
      "import sys\nraise SystemExit(1 if sys.argv[2] == 'check' else 0)\n"
    )
    for name in ("rust_build_cache.py", "ei_build_cache.py"):
      (self.checkout / "scripts" / name).write_text(
        "import sys\nraise SystemExit(1 if sys.argv[-1] == 'check' else 0)\n"
      )
    for name in ("Cargo.toml", "LICENSE"):
      shutil.copy2(ROOT / name, self.checkout / name)
    for item in (
      "ui/package.json",
      "ui/package-lock.json",
      "ui/dist/local/index.html",
      "ui/dist/tui/index.js",
      "ei/pyproject.toml",
    ):
      file = self.checkout / item
      file.parent.mkdir(parents=True, exist_ok=True)
      file.write_text("stub")
    schemas = self.checkout / "data/generated/contracts/installer/schemas"
    schemas.mkdir(parents=True)
    (schemas / "north-http.openapi.json").write_text("{}\n")
    (self.checkout / "contract/proto").mkdir(parents=True)
    (self.checkout / "contract/proto/gateway.proto").write_text("stub")
    shutil.copy2(
      ROOT / "contract/catalog.json", self.checkout / "contract/catalog.json"
    )
    shutil.copy2(
      ROOT / "contract/version-support.toml",
      self.checkout / "contract/version-support.toml",
    )
    for directory in (
      "ei/bin",
      "ei/package",
      "ei/dist",
      "crates/isos-server",
      "crates/island-foundation/dist",
    ):
      (self.checkout / directory).mkdir(parents=True)
    (self.checkout / "config").mkdir()
    for name in ("ei.toml", "prompt.md", "eos.toml", "isos.toml", "ui.toml"):
      shutil.copy2(ROOT / f"config/{name}", self.checkout / f"config/{name}")
    (self.checkout / "config/isos").mkdir()
    ei = self.checkout / "ei/bin/ei"
    ei.write_text("#!/bin/sh\nexit 0\n")
    ei.chmod(0o755)
    (self.checkout / "config/isos/launch.toml").write_text(
      '[launch]\nmode = "dev"\n'
    )
    (self.checkout / "ei/dist/ei-0.2.2-py3-none-linux_x86_64.whl").write_bytes(
      b"stub"
    )
    (
      self.checkout
      / "crates/island-foundation/dist/isos_foundation-0.2.2-py3-none-linux_x86_64.whl"
    ).write_bytes(b"stub")
    fake_bin = self.root / "fake-bin"
    fake_bin.mkdir()
    uv = fake_bin / "uv"
    (self.checkout / "ei/uv.lock").write_text("reviewed lock fixture\n")
    uv.write_text(
      """#!/bin/bash
set -eu
printf '%s\n' "$*" >> "$TEST_UV_CALLS"
if [[ "$1" == export ]]; then
  [[ "${TEST_UV_EXPORT_FAIL:-0}" != 1 ]] || exit 13
  while (($#)); do
    if [[ "$1" == --output-file ]]; then
      printf 'fixture-runtime==1.2.3 --hash=sha256:%064d\n' 0 > "$2"
      exit
    fi
    shift
  done
  exit 2
fi
if [[ "$*" == *" --requirements "* ]]; then
  while (($#)); do
    if [[ "$1" == --requirements ]]; then
      grep -q '^fixture-runtime==1.2.3 --hash=sha256:' "$2"
      exit
    fi
    shift
  done
fi
"""
    )
    uv.chmod(0o755)
    self.env = {**os.environ, "PATH": f"{fake_bin}:{os.environ.get('PATH', '')}"}
    for name in list(self.env):
      if name.startswith(("ISOS_", "ISOSUI_", "EI_")) or name in {
        "ISLAND_MODE",
        "CARGO_TARGET_DIR",
      }:
        self.env.pop(name)
    home = self.root / "home"
    home.mkdir()
    self.env["HOME"] = str(home)
    self.env.pop("CARGO_HOME", None)
    cargo = home / ".cargo/bin/cargo"
    cargo.parent.mkdir(parents=True)
    cargo.write_text("#!/bin/sh\nexit 0\n")
    cargo.chmod(0o755)
    self.env["TEST_UV_CALLS"] = str(self.root / "uv-calls")
    binary = self.checkout / "target/release/isos"
    binary.parent.mkdir(parents=True)
    binary.write_text(
      """#!/bin/sh
set -eu
case "$1" in
  --version) echo 'isos 0.2.2' ;;
  build-official-bindings)
    [ "$2" = --output ]
    mkdir -p "$3/types/text_message"
    printf 'canonical type fixture' > "$3/types/text_message/descriptor.json"
    ;;
  *) env | grep ^ISOS ;;
esac
"""
    )
    binary.chmod(0o755)
    for name in ("aether-profile", "aether-runtime", "aether-server"):
      program = binary.parent / name
      program.write_text("#!/bin/sh\nexit 0\n")
      program.chmod(0o755)
    (binary.parent / "libaether_runtime.so").write_bytes(b"stub")
    foundation = self.checkout / "target/debug/libisland_foundation.so"
    foundation.parent.mkdir(parents=True, exist_ok=True)
    foundation.write_bytes(b"native-foundation")
    foundation.with_name("libisland_node_sdk.so").write_bytes(b"native-registry")

  def run_install(self, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
      [
        "bash",
        str(self.checkout / "install.sh"),
        "--prefix",
        str(self.prefix),
        *args,
      ],
      text=True,
      capture_output=True,
      check=False,
      env=self.env,
    )

  def test_source_install_and_bundle_roundtrip(self) -> None:
    # Shipped settings launch directly; legacy private files never enter the bundle.
    (self.checkout / "config/isosui.toml").write_text(
      "# source local UI settings\n"
    )
    archive = self.root / "release.tar.gz"
    result = self.run_install("--no-build", "--bundle-output", str(archive))
    self.assertEqual(result.returncode, 0, result.stderr)
    self.assertTrue((self.prefix / "current/MANIFEST.sha256").is_file())
    export, dependencies, wheels = (self.root / "uv-calls").read_text().splitlines()
    self.assertIn("--locked", export)
    self.assertIn("--no-emit-package isos-foundation", export)
    self.assertIn("--require-hashes --requirements", dependencies)
    self.assertIn("--no-deps", wheels)
    self.assertNotIn("fixture-runtime", wheels)
    self.assertFalse(
      (self.prefix / "current/.ei-runtime-requirements.txt").exists()
    )
    for name in ("aether-profile", "aether-runtime", "aether-server"):
      self.assertTrue((self.prefix / "current/libexec" / name).is_file())
    self.assertTrue(
      (self.prefix / "current/libexec/libaether_runtime.so").is_file()
    )
    env_reply = subprocess.run(
      [str(self.prefix / "bin/isos"), "--dump-env"],
      cwd=self.root,
      text=True,
      capture_output=True,
      check=True,
      env=self.env,
    )
    self.assertIn("ISOS_AETHER_BIN_DIR=", env_reply.stdout)
    self.assertIn("ISOS_MODE=product", env_reply.stdout)
    self.assertIn("ISOSUI_TUI_ENTRY=", env_reply.stdout)
    self.assertNotIn("ISOS_CONFIG=", env_reply.stdout)
    self.assertNotIn("ISOSUI_CONFIG=", env_reply.stdout)
    workspace_reply = subprocess.run(
      [str(self.prefix / "bin/isos"), "--dump-env"],
      cwd=self.checkout,
      text=True,
      capture_output=True,
      check=True,
      env=self.env,
    )
    self.assertIn(f"ISOS_SOURCE_ROOT={self.checkout}", workspace_reply.stdout)
    self.assertNotIn("ISOS_CONFIG=", workspace_reply.stdout)
    self.assertNotIn("ISOSUI_CONFIG=", workspace_reply.stdout)
    self.assertNotIn("ISOS_AETHER_BIN_DIR=", workspace_reply.stdout)
    script_reply = subprocess.run(
      [str(self.checkout / "isos.sh"), "--dump-env"],
      cwd=self.root,
      text=True,
      capture_output=True,
      check=True,
      env={
        **self.env,
        "ISOS_INSTALL_ROOT": str(self.prefix),
        "ISOS_MODE": "product",
      },
    )
    self.assertIn(f"ISOS_SOURCE_ROOT={self.checkout}", script_reply.stdout)
    self.assertNotIn("ISOS_CONFIG=", script_reply.stdout)
    script_override = subprocess.run(
      [str(self.checkout / "isos.sh"), "--dump-env"],
      cwd=self.root,
      text=True,
      capture_output=True,
      check=True,
      env={
        **self.env,
        "ISOS_INSTALL_ROOT": str(self.prefix),
        "ISOS_HOME": str(self.root / "custom-home"),
        "ISOS_MODE": "product",
      },
    )
    self.assertIn(f"ISOS_HOME={self.root / 'custom-home'}", script_override.stdout)
    self.assertNotIn("ISOS_CONFIG=", script_override.stdout)
    self.assertNotIn("ISOSUI_CONFIG=", script_override.stdout)
    override = self.root / "custom-isos.toml"
    override.write_text("# custom\n")
    configured_reply = subprocess.run(
      [str(self.prefix / "bin/isos"), "--dump-env"],
      cwd=self.checkout,
      text=True,
      capture_output=True,
      check=True,
      env={**self.env, "ISOS_CONFIG": str(override)},
    )
    self.assertIn(f"ISOS_SOURCE_ROOT={self.checkout}", configured_reply.stdout)
    self.assertIn(f"ISOS_CONFIG={override}", configured_reply.stdout)
    explicit_reply = subprocess.run(
      [str(self.prefix / "bin/isos"), "--dump-env"],
      cwd=self.checkout,
      text=True,
      capture_output=True,
      check=True,
      env={**self.env, "ISOS_HOME": str(self.root / "explicit-home")},
    )
    self.assertIn(f"ISOS_HOME={self.root / 'explicit-home'}", explicit_reply.stdout)
    self.assertIn("ISOS_AETHER_BIN_DIR=", explicit_reply.stdout)
    self.assertTrue(
      (self.prefix / "current/share/isos/contract/proto/gateway.proto").is_file()
    )
    self.assertTrue(
      (
        self.prefix
        / "current/share/isos/contract/schemas/north-http.openapi.json"
      ).is_file()
    )
    self.assertEqual(
      (self.prefix / "current/share/isos/contract/catalog.json").read_bytes(),
      (ROOT / "contract/catalog.json").read_bytes(),
    )
    self.assertEqual(
      (self.prefix / "current/share/isos/LICENSE").read_bytes(),
      (ROOT / "LICENSE").read_bytes(),
    )
    installed_config_dir = self.prefix / "current/share/isos/config"
    self.assertEqual(
      sorted(
        path.name for path in installed_config_dir.iterdir() if path.is_file()
      ),
      ["ei.toml", "eos.toml", "isos.toml", "mission.md", "prompt.md", "ui.toml"],
    )
    self.assertEqual((installed_config_dir / "mission.md").read_bytes(), b"")
    for name in ("ei.toml", "prompt.md", "eos.toml", "isos.toml", "ui.toml"):
      installed = installed_config_dir / name
      self.assertFalse(installed.is_symlink())
      self.assertEqual(
        installed.read_bytes(), (self.checkout / f"config/{name}").read_bytes()
      )
    self.assertTrue(archive.is_file())
    release = json.loads((self.prefix / "current/RELEASE.json").read_text())
    self.assertEqual(release["product_version"], "0.2.2")
    self.assertEqual(release["schema_version"], "1")
    sdk = self.prefix / "current/share/isos/sdk"
    inventory = (sdk / "SDK.json").read_bytes()
    self.assertEqual(
      hashlib.sha256(inventory).hexdigest(), release["authoring_sdk_sha256"]
    )
    sdk_files = json.loads(inventory)["files"]
    for relative in (
      "rust/Cargo.toml",
      "include/isos_node_json.hpp",
      "types/text_message/descriptor.json",
    ):
      self.assertEqual(
        hashlib.sha256((sdk / relative).read_bytes()).hexdigest(),
        sdk_files[relative],
      )
    checksum = subprocess.run(
      ["sha256sum", "-c", archive.name + ".sha256"],
      cwd=self.root,
      text=True,
      capture_output=True,
      check=False,
    )
    self.assertEqual(checksum.returncode, 0, checksum.stderr)
    second = self.root / "second"
    result = self.run_install("--prefix", str(second), "--bundle", str(archive))
    self.assertEqual(result.returncode, 0, result.stderr)
    self.assertEqual(
      (second / "bin/isos").resolve().read_text().splitlines()[-1],
      'exec "$RELEASE_ROOT/libexec/isos" "$@"',
    )

  def test_clean_checkout_launchers_select_flat_component_configuration(self) -> None:
    self.assertEqual(self.run_install("--no-build").returncode, 0)
    self.assertTrue((self.checkout / "config/isos.toml").is_file())
    for relative in ("config/isosui.toml", "config/isos/install.toml"):
      self.assertFalse((self.checkout / relative).exists())
    for program, cwd in [
      (self.prefix / "bin/isos", self.checkout),
      (self.checkout / "isos.sh", self.root),
    ]:
      with self.subTest(program=str(program)):
        reply = subprocess.run(
          [str(program), "--dump-env"],
          cwd=cwd,
          text=True,
          capture_output=True,
          env={
            **self.env,
            "ISOS_MODE": "product",
            "ISOS_INSTALL_ROOT": str(self.prefix),
          },
          check=True,
        )
        self.assertIn(f"ISOS_SOURCE_ROOT={self.checkout}", reply.stdout)
        values = dict(
          line.split("=", 1)
          for line in reply.stdout.splitlines()
          if "=" in line
        )
        self.assertNotIn("ISOS_CONFIG", values)
        self.assertNotIn("ISOSUI_CONFIG", values)

  def test_launchers_inherit_shared_selector_unless_ui_selector_is_explicit(
    self,
  ) -> None:
    result = self.run_install("--no-build")
    self.assertEqual(result.returncode, 0, result.stderr)
    binary = self.checkout / "target/debug/isos"
    binary.write_text("#!/bin/sh\nenv | grep ^ISOS\n")
    binary.chmod(0o755)
    shared = self.root / "shared.toml"
    ui_override = self.root / "ui-only.toml"
    shared.write_text("# selected combined configuration\n")
    ui_override.write_text("# explicit client configuration\n")
    launches = (
      (self.checkout / "isos.sh", self.root, "dev"),
      (self.checkout / "isos.sh", self.root, "product"),
      (self.prefix / "bin/isos", self.checkout, "product"),
      (self.prefix / "bin/isos", self.root, "product"),
    )
    for program, cwd, mode in launches:
      for ui in (None, ui_override):
        with self.subTest(
          program=str(program), cwd=str(cwd), mode=mode, ui=bool(ui)
        ):
          env = {
            **self.env,
            "ISOS_MODE": mode,
            "ISOS_CONFIG": str(shared),
            "ISOS_INSTALL_ROOT": str(self.prefix),
          }
          if ui is not None:
            env["ISOSUI_CONFIG"] = str(ui)
          reply = subprocess.run(
            [str(program), "--dump-env"],
            cwd=cwd,
            env=env,
            text=True,
            capture_output=True,
            check=True,
          )
          values = dict(
            line.split("=", 1)
            for line in reply.stdout.splitlines()
            if "=" in line
          )
          self.assertEqual(values["ISOS_CONFIG"], str(shared))
          self.assertEqual(
            values.get("ISOSUI_CONFIG"), str(ui) if ui is not None else None
          )

  def test_source_launchers_load_checkout_dotenv_with_process_precedence(
    self,
  ) -> None:
    result = self.run_install("--no-build")
    self.assertEqual(result.returncode, 0, result.stderr)
    binary = self.checkout / "target/debug/isos"
    binary.write_text("#!/bin/sh\nenv | grep ^ISOS\n")
    binary.chmod(0o755)
    (self.checkout / ".env").write_text(
      'ISOS_MODE=dev\nISOS_HTTP_PORT=17001\nISOS_ENV_NOTE="a value with spaces"\n'
    )
    (self.root / ".env").write_text("ISOS_HTTP_PORT=19001\n")
    for mode in ("dev", "product"):
      for exported in (None, "18001", ""):
        with self.subTest(mode=mode, exported=exported):
          env = {
            **self.env,
            "ISOS_MODE": mode,
            "ISOS_INSTALL_ROOT": str(self.prefix),
          }
          if exported is not None:
            env["ISOS_HTTP_PORT"] = exported
          reply = subprocess.run(
            [str(self.checkout / "isos.sh"), "--dump-env"],
            cwd=self.root,
            env=env,
            text=True,
            capture_output=True,
            check=True,
          )
          values = dict(
            line.split("=", 1)
            for line in reply.stdout.splitlines()
            if "=" in line
          )
          self.assertEqual(
            values["ISOS_HTTP_PORT"],
            "17001" if exported is None else exported,
          )
          self.assertEqual(values["ISOS_ENV_NOTE"], "a value with spaces")
          self.assertEqual(values["ISOS_MODE"], mode)

    installed = subprocess.run(
      [str(self.prefix / "bin/isos"), "--dump-env"],
      cwd=self.root,
      env=self.env,
      text=True,
      capture_output=True,
      check=True,
    )
    self.assertNotIn("ISOS_HTTP_PORT=", installed.stdout)
    self.assertNotIn("ISOS_ENV_NOTE=", installed.stdout)

  def test_source_installer_loads_checkout_dotenv_prefix_with_process_precedence(
    self,
  ) -> None:
    configured = self.root / "dotenv-prefix"
    exported = self.root / "exported-prefix"
    (self.checkout / ".env").write_text(f'ISOS_INSTALL_ROOT="{configured}"\n')
    (self.root / ".env").write_text(
      f'ISOS_INSTALL_ROOT="{self.root / "wrong-prefix"}"\n'
    )
    for override, expected in ((None, configured), (exported, exported)):
      with self.subTest(exported=bool(override)):
        env = dict(self.env)
        if override is not None:
          env["ISOS_INSTALL_ROOT"] = str(override)
        result = subprocess.run(
          ["bash", str(self.checkout / "install.sh"), "--no-build"],
          cwd=self.root,
          env=env,
          text=True,
          capture_output=True,
          check=False,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue((expected / "current/MANIFEST.sha256").is_file())
    self.assertFalse((self.root / "wrong-prefix").exists())

  def test_source_install_defaults_prefix_in_isolated_home(self) -> None:
    result = subprocess.run(
      ["bash", str(self.checkout / "install.sh"), "--no-build"],
      env=self.env,
      text=True,
      capture_output=True,
      check=False,
    )
    self.assertEqual(result.returncode, 0, result.stderr)
    self.assertTrue(
      (
        pathlib.Path(self.env["HOME"]) / ".local/isos/current/MANIFEST.sha256"
      ).is_file()
    )

  def test_install_prefix_uses_shared_configuration_and_specific_selector(
    self,
  ) -> None:
    shared = self.root / "shared.toml"
    specific = self.root / "specific.toml"
    shared_prefix = self.root / "shared-prefix"
    specific_prefix = self.root / "specific-prefix"
    shared.write_text(f'[install]\nprefix="{shared_prefix}"\n')
    specific.write_text(f'[install]\nprefix="{specific_prefix}"\n')
    for extra, expected in (
      ({"ISOS_CONFIG": str(shared)}, shared_prefix),
      (
        {"ISOS_CONFIG": str(shared), "ISOS_INSTALL_CONFIG": str(specific)},
        specific_prefix,
      ),
    ):
      with self.subTest(selectors=sorted(extra)):
        reply = subprocess.run(
          [
            "python3",
            str(self.checkout / "scripts/install_config.py"),
            str(self.checkout),
          ],
          env={**self.env, **extra},
          text=True,
          capture_output=True,
          check=True,
        )
        self.assertEqual(reply.stdout.strip(), str(expected))

    invalid = self.root / "unknown-section.toml"
    invalid.write_text('[instal]\nprefix="/unused"\n')
    for selector in ("ISOS_CONFIG", "ISOS_INSTALL_CONFIG"):
      with self.subTest(invalid_selector=selector):
        reply = subprocess.run(
          [
            "python3",
            str(self.checkout / "scripts/install_config.py"),
            str(self.checkout),
          ],
          env={**self.env, selector: str(invalid)},
          text=True,
          capture_output=True,
          check=False,
        )
        self.assertNotEqual(reply.returncode, 0)
        self.assertIn(
          "unknown IsOS configuration section: instal", reply.stderr
        )

  def test_explicit_missing_install_configuration_rejects_even_with_prefix(
    self,
  ) -> None:
    for prefix_args in ([], ["--prefix", str(self.prefix)]):
      with self.subTest(prefix=bool(prefix_args)):
        result = subprocess.run(
          [
            "bash",
            str(self.checkout / "install.sh"),
            "--no-build",
            *prefix_args,
          ],
          env={
            **self.env,
            "ISOS_INSTALL_CONFIG": str(self.root / "missing.toml"),
          },
          text=True,
          capture_output=True,
          check=False,
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("ISOS_INSTALL_CONFIG", result.stderr)
        self.assertFalse((self.prefix / "current").exists())

  def test_source_bundle_does_not_copy_any_active_private_configuration(self) -> None:
    marker = "PRIVATE_MACHINE_ONLY_73"
    (self.checkout / ".env").write_text(f"PRIVATE_TOKEN={marker}\n")
    private_paths = [
      "isos/custom/local.toml",
      "isos/isos.toml",
      "isosui.toml",
      "ei/island.toml",
      "ei/prompt.md",
      "auth.json",
      "package-sources.json",
      *[f"ei/{name}.toml" for name in ("ei", "models", "modes", "prompts")],
      *[f"ei/profiles/{name}.toml" for name in ("live", "fleet", "private")],
      "ei/custom/private.toml",
    ]
    for name in private_paths:
      target = self.checkout / "config" / name
      target.parent.mkdir(parents=True, exist_ok=True)
      target.write_text(f"# {marker}\n")
    local_install = self.checkout / "config/isos/install.toml"
    local_install.write_text(
      f'# {marker}\n[install]\nprefix = "{self.root / "private-prefix"}"\nrelease_repository = "private/internal-releases"\nchannel = "prerelease"\n'
    )
    archive = self.root / "private-guard.tar.gz"
    result = self.run_install("--no-build", "--bundle-output", str(archive))
    self.assertEqual(result.returncode, 0, result.stderr)
    release = self.prefix / "current"
    names = ("ei.toml", "prompt.md", "eos.toml", "isos.toml", "ui.toml")
    self.assertEqual(
      sorted(
        path.name
        for path in (release / "share/isos/config").iterdir()
        if path.is_file()
      ),
      sorted(names),
    )
    for name in names:
      self.assertEqual(
        (release / f"share/isos/config/{name}").read_bytes(),
        (self.checkout / f"config/{name}").read_bytes(),
      )
    for obsolete in ("etc", "share/defaults"):
      self.assertEqual(
        list((release / "share/isos/ei" / obsolete).rglob("*.toml")), []
      )
    for path in release.rglob("*"):
      self.assertFalse(path.is_symlink())
      if path.is_file():
        self.assertNotIn(marker.encode(), path.read_bytes())
    self.assertFalse((release / "share/isos/ei/etc/ei/custom").exists())
    self.assertFalse((release / "share/isos/config/launch.toml").exists())

  def test_checkout_launcher_reads_launch_mode_from_data_root(self) -> None:
    previous = self.checkout / "config/isos.toml"
    previous.write_text(previous.read_text() + '\n[launch]\nmode = "product"\n')
    marker = self.checkout / "data/isos/dev-build-ready"
    marker.parent.mkdir(parents=True, exist_ok=True)
    marker.touch()
    binary = self.checkout / "target/debug/isos"
    binary.parent.mkdir(parents=True, exist_ok=True)
    binary.write_text("#!/bin/sh\nenv | grep ^ISOS\n")
    binary.chmod(0o755)

    def launch() -> str:
      return subprocess.run(
        [str(self.checkout / "isos.sh"), "--dump-env"],
        cwd=self.root,
        text=True,
        capture_output=True,
        check=True,
        env=self.env,
      ).stdout

    self.assertIn("ISOS_MODE=dev", launch())
    marker.unlink()
    settings = self.checkout / "data/isos/config/isos.toml"
    settings.parent.mkdir(parents=True)
    settings.write_text('[launch]\nmode = "dev"\n')
    self.assertIn("ISOS_MODE=dev", launch())

  def test_checkout_mode_precedence_with_optional_dotenv(self) -> None:
    result = self.run_install("--no-build")
    self.assertEqual(result.returncode, 0, result.stderr)
    state = self.checkout / "data/isos/dev-build-ready"
    state.parent.mkdir(parents=True, exist_ok=True)
    state.touch()
    dotenv = self.checkout / ".env"
    selected = self.root / "launch.toml"
    selected.write_text('[launch]\nmode = "product"\n')
    binary = self.checkout / "target/debug/isos"
    binary.write_text("#!/bin/sh\nenv | grep ^ISOS\n")
    binary.chmod(0o755)
    cases = (
      ({}, None, "dev"),
      ({"ISOS_CONFIG": str(selected)}, None, "product"),
      ({}, f"ISOS_CONFIG={selected}\n", "product"),
      ({"ISOS_CONFIG": str(selected)}, "ISOS_MODE=dev\n", "dev"),
      ({"ISOS_MODE": "product"}, "ISOS_MODE=dev\n", "product"),
    )
    for overrides, contents, expected in cases:
      with self.subTest(overrides=overrides, contents=contents):
        if contents is None:
          dotenv.unlink(missing_ok=True)
        else:
          dotenv.write_text(contents)
        reply = subprocess.run(
          [str(self.checkout / "isos.sh"), "--dump-env"],
          cwd=self.root,
          env={
            **self.env,
            "ISOS_INSTALL_ROOT": str(self.prefix),
            **overrides,
          },
          text=True,
          capture_output=True,
          check=True,
        )
        self.assertIn(f"ISOS_MODE={expected}\n", reply.stdout)

  def test_dev_build_does_not_execute_package_refresh(self) -> None:
    shutil.copy2(ROOT / "install_dev.sh", self.checkout / "install_dev.sh")
    other_env = (
      '# Preserve this note\nLOCAL_FEATURE="unchanged value"\nISOS_MODE=product\n'
    )
    (self.checkout / ".env").write_text(other_env)
    (self.checkout / "config/isos/launch.toml").unlink()
    custom = self.checkout / "custom-target/debug/isos"
    custom.parent.mkdir(parents=True)
    (custom.parent / "libisland_foundation.so").write_bytes(b"native-foundation")
    (custom.parent / "libisland_node_sdk.so").write_bytes(b"native-registry")
    called = self.root / "refresh-called"
    custom.write_text(f"#!/bin/sh\nprintf '%s\\n' \"$*\" > '{called}'\n")
    custom.chmod(0o755)
    for name in ("rust_build_cache.py", "ui_build_cache.py"):
      (self.checkout / "scripts" / name).write_text("raise SystemExit(0)\n")
    fake_bin = self.root / "fake-bin"
    cargo_called = self.root / "dev-cargo-cwd"
    cargo = fake_bin / "cargo"
    cargo.write_text(f"#!/bin/sh\npwd > '{cargo_called}'\n")
    cargo.chmod(0o755)
    npm = fake_bin / "npm"
    npm.write_text("#!/bin/sh\nmkdir -p node_modules\n")
    npm.chmod(0o755)
    ei_python = self.checkout / "ei/.venv/bin/python"
    ei_python.parent.mkdir(parents=True)
    ei_python.write_text("#!/bin/sh\nexit 0\n")
    ei_python.chmod(0o755)
    # Force the Cargo build path while keeping the test independent of toolchains.
    (self.checkout / "scripts/rust_build_cache.py").write_text(
      "import sys\nraise SystemExit(1 if sys.argv[2] == 'check' else 0)\n"
    )
    result = subprocess.run(
      ["bash", str(self.checkout / "install_dev.sh")],
      cwd=self.root,
      text=True,
      capture_output=True,
      check=False,
      env={**self.env, "CARGO_TARGET_DIR": "custom-target"},
    )
    self.assertEqual(result.returncode, 0, result.stderr)
    self.assertFalse(called.exists())
    self.assertEqual(cargo_called.read_text().strip(), str(self.checkout))
    local_env = (self.checkout / ".env").read_text()
    self.assertEqual(local_env, other_env)
    self.assertTrue((self.checkout / "data/isos/dev-build-ready").is_file())
    self.assertFalse((self.checkout / "config/isos/launch.toml").exists())

  def test_dev_build_component_selection(self) -> None:
    shutil.copy2(ROOT / "install_dev.sh", self.checkout / "install_dev.sh")
    trace = self.root / "dev-commands"
    fake_bin = self.root / "fake-bin"
    ei_python = self.checkout / "ei/.venv/bin/python"
    ei_python.parent.mkdir(parents=True)
    npm_typescript = self.checkout / "ui/node_modules/typescript/package.json"
    npm_typescript.parent.mkdir(parents=True)
    npm_typescript.touch()
    target = self.checkout / "target/debug"
    for name in ("libisland_foundation.so", "libisland_node_sdk.so"):
      (target / name).write_bytes(b"native library")
    for name in ("cargo", "node", "npm", "uv", "protoc", "python"):
      executable = ei_python if name == "python" else fake_bin / name
      executable.write_text(
        f'#!/bin/sh\nprintf \'%s\\n\' "{name} $*" >> "$TEST_DEV_TRACE"\n'
      )
      executable.chmod(0o755)

    cases = (
      (
        ("--ui",),
        ("npm ci --engine-strict", "npm run build:local", "npm run build:tui"),
        ("cargo build", "uv sync"),
      ),
      (
        ("--rust",),
        ("cargo build --locked --workspace",),
        ("npm run", "uv sync"),
      ),
      (
        ("--python",),
        (
          "cargo build --locked -p island-foundation -p island-node-sdk",
          "uv sync",
        ),
        ("node ", "npm "),
      ),
      (
        ("--build-only",),
        (
          "cargo build --locked --workspace",
          "npm run build:local",
          "generate_eos_proto.py",
        ),
        ("npm ci", "uv sync"),
      ),
    )
    for flags, expected, excluded in cases:
      with self.subTest(flags=flags):
        trace.unlink(missing_ok=True)
        result = subprocess.run(
          ["bash", str(self.checkout / "install_dev.sh"), *flags],
          cwd=self.root,
          env={**self.env, "TEST_DEV_TRACE": str(trace)},
          check=False,
          text=True,
          capture_output=True,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        commands = trace.read_text()
        for command in expected:
          self.assertIn(command, commands)
        for command in excluded:
          self.assertNotIn(command, commands)
        self.assertEqual(
          (self.checkout / "data/isos/dev-build-ready").is_file(),
          flags == ("--build-only",),
        )

  def test_build_finds_cargo_in_home_when_path_omits_it(self) -> None:
    home = self.root / "home"
    cargo = home / ".cargo/bin/cargo"
    cargo.parent.mkdir(parents=True, exist_ok=True)
    called = self.root / "cargo-called"
    cargo.write_text(f"#!/bin/sh\nprintf '%s\\n' \"$*\" > '{called}'\n")
    cargo.chmod(0o755)
    npm = self.root / "fake-bin/npm"
    npm.write_text("#!/bin/sh\nmkdir -p node_modules\nexit 0\n")
    npm.chmod(0o755)
    recipe = self.checkout / "scripts/ei/platform/dispatch.sh"
    recipe.parent.mkdir(parents=True)
    recipe.write_text("#!/bin/sh\nexit 0\n")
    recipe.chmod(0o755)
    self.env["HOME"] = str(home)
    self.env.pop("CARGO_HOME", None)
    self.env["PATH"] = f"{self.root}/fake-bin:/usr/bin:/bin"
    self.assertNotIn(
      "cargo",
      subprocess.run(
        ["/usr/bin/env", "sh", "-c", "command -v cargo"],
        env=self.env,
        text=True,
        capture_output=True,
        check=False,
      ).stdout,
    )
    result = self.run_install()
    self.assertEqual(result.returncode, 0, result.stderr)
    self.assertIn("build --locked --release --workspace", called.read_text())

  def test_missing_eos_binary_does_not_switch_current(self) -> None:
    self.assertEqual(self.run_install("--no-build").returncode, 0)
    before = (self.prefix / "current").resolve()
    (self.checkout / "target/release/aether-profile").unlink()
    result = self.run_install("--no-build")
    self.assertNotEqual(result.returncode, 0)
    self.assertEqual((self.prefix / "current").resolve(), before)

  def test_missing_eos_demo_library_does_not_switch_current(self) -> None:
    self.assertEqual(self.run_install("--no-build").returncode, 0)
    before = (self.prefix / "current").resolve()
    (self.checkout / "target/release/libaether_runtime.so").unlink()
    result = self.run_install("--no-build")
    self.assertNotEqual(result.returncode, 0)
    self.assertIn("EOS demo node library", result.stderr)
    self.assertEqual((self.prefix / "current").resolve(), before)

  def test_factory_default_symlink_is_rejected_before_switch(self) -> None:
    self.assertEqual(self.run_install("--no-build").returncode, 0)
    before = (self.prefix / "current").resolve()
    factory = self.checkout / "config/ei.toml"
    outside = self.root / "outside.toml"
    outside.write_text("[modes]\n")
    for target in (outside, factory.parent / "eos.toml"):
      with self.subTest(target=target.name):
        factory.unlink()
        factory.symlink_to(target)
        result = self.run_install("--no-build")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("canonical configuration must", result.stderr)
        self.assertIn("regular file", result.stderr)
        self.assertEqual((self.prefix / "current").resolve(), before)

  def test_lock_export_failure_keeps_current_bundle(self) -> None:
    self.assertEqual(self.run_install("--no-build").returncode, 0)
    current = (self.prefix / "current").readlink()
    self.env["TEST_UV_EXPORT_FAIL"] = "1"
    result = self.run_install("--no-build")
    self.assertEqual(result.returncode, 13, result.stderr)
    self.assertEqual((self.prefix / "current").readlink(), current)
    self.assertTrue((self.prefix / "current/MANIFEST.sha256").is_file())

  def test_bad_bundle_does_not_switch_current(self) -> None:
    self.assertEqual(self.run_install("--no-build").returncode, 0)
    before = (self.prefix / "current").resolve()
    bad = self.root / "bad.tar.gz"
    bad.write_bytes(b"corrupt")
    result = self.run_install("--bundle", str(bad))
    self.assertNotEqual(result.returncode, 0)
    self.assertEqual((self.prefix / "current").resolve(), before)


if __name__ == "__main__":
  unittest.main()
