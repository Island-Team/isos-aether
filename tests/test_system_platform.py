import hashlib
import json
import os
import shutil
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch

from scripts import system_platform

ROOT = Path(__file__).resolve().parents[1]


class SystemPlatformTest(unittest.TestCase):
    def test_supported_matrix_and_macos_placeholder(self):
        with patch.object(system_platform.platform, "system", return_value="Linux"), \
             patch.object(system_platform.platform, "machine", return_value="aarch64"), \
             patch.object(system_platform.platform, "freedesktop_os_release") as release, \
             patch.object(system_platform.subprocess, "check_output") as python:
            for year in range(22, 27):
                for month in ("04", "10"):
                    for minor in range(10, 15):
                        version = f"{year}.{month}"
                        release.return_value = {"ID": "ubuntu", "VERSION_ID": version}
                        python.return_value = json.dumps(["cpython", 3, minor])
                        result = system_platform.detect(sys.executable)
                        self.assertTrue(result["supported"])
                        self.assertEqual(result["distribution_version"], version)
                        self.assertEqual(result["python_version"], f"3.{minor}")
            python.return_value = json.dumps(["cpython", 3, 9])
            with self.assertRaises(ValueError):
                system_platform.detect(sys.executable)
        with patch.object(system_platform.platform, "system", return_value="Darwin"), \
             patch.object(system_platform.platform, "mac_ver", return_value=("26.0", (), "")), \
             patch.object(system_platform.platform, "machine", return_value="arm64"):
            result = system_platform.detect(sys.executable)
        self.assertFalse(result["supported"])
        self.assertEqual(result["os"], "macos")
        self.assertEqual(result["architecture"], "aarch64")

    def test_dev_build_warns_and_reuses_saved_interpreter(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            shutil.copy(ROOT / "install_dev.sh", root / "install_dev.sh")
            tools = root / "tools"
            tools.mkdir()
            for name, script in {
                "cargo": "#!/bin/sh\necho reached-build >&2\nexit 37\n",
                "uv": "#!/bin/sh\nexit 0\n",
                "protoc": "#!/bin/sh\nexit 0\n",
            }.items():
                path = tools / name
                path.write_text(script)
                path.chmod(0o755)
            profile = root / "data/isos/system-platform.json"
            profile.parent.mkdir(parents=True)
            profile.write_text(json.dumps({"python_executable": "/saved/python3.12"}))
            helper = root / "scripts/system_platform.py"
            helper.parent.mkdir()
            helper.write_text(
                "import json, sys\n"
                "assert '--warn-bubblewrap' in sys.argv\n"
                "print('sandbox unavailable', file=sys.stderr)\n"
                "print(json.dumps({'python_executable': sys.argv[2], 'bubblewrap_compatible': False}))\n"
                "print(sys.argv[2], file=sys.stderr)\n"
            )
            environment = {
                **os.environ,
                "PATH": f"{tools}:{os.environ['PATH']}",
            }
            environment.pop("EI_PYTHON", None)
            environment.pop("EI_PYTHON_VERSION", None)
            for args, expected in [
                ([], "/saved/python3.12"),
                (["--python-path", "/explicit/python3.14"], "/explicit/python3.14"),
            ]:
                result = subprocess.run(
                    ["bash", str(root / "install_dev.sh"), "--python", *args],
                    cwd=root,
                    env=environment,
                    capture_output=True,
                    text=True,
                )
                self.assertEqual(result.returncode, 37, result.stderr)
                self.assertIn(expected, result.stderr)
                self.assertIn("sandbox unavailable", result.stderr)
                self.assertIn("reached-build", result.stderr)

    def test_bundle_matches_selected_python_and_persists_profile(self):
        profile = system_platform.detect(sys.executable)
        if not profile["supported"]:
            self.skipTest("requires a supported Ubuntu build host")
        with tempfile.TemporaryDirectory() as directory:
            temporary = Path(directory)
            source = temporary / "bundle"
            source.mkdir()
            (source / "VERSION").write_text("1.0.0\n")
            install = ROOT / "install.sh"
            files = {
                "bin/isos": install.read_text().split("<<'LAUNCHER'\n", 1)[1].split("\nLAUNCHER", 1)[0],
                "libexec/isos": '#!/bin/sh\nprintf "%s\\n" "$EI_PYTHON" "$ISOS_SYSTEM_PLATFORM_PROFILE"\n',
                "libexec/aether-profile": "",
                "libexec/aether-runtime": "",
                "libexec/aether-server": "",
                "libexec/libaether_runtime.so": "",
                "share/isos/ui/web/index.html": "",
                "share/isos/ui/tui/index.js": "",
                "share/isos/config/isos.toml": "",
                "share/isos/ei/bin/ei": "",
            }
            for name, content in files.items():
                path = source / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(content + "\n")
                path.chmod(0o755)

            def archive(minor):
                manifest = {
                    "schema_version": "1",
                    "product_version": "1.0.0",
                    "os": "linux",
                    "architecture": profile["architecture"],
                    "distribution": "ubuntu",
                    "distribution_version": profile["distribution_version"],
                    "python_version": minor,
                }
                (source / "RELEASE.json").write_text(json.dumps(manifest))
                checksum = source / "MANIFEST.sha256"
                checksum.unlink(missing_ok=True)
                checksum.write_text("".join(
                    f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.relative_to(source)}\n"
                    for path in sorted(source.rglob("*")) if path.is_file()
                ))
                destination = temporary / "bundle.tar.gz"
                with tarfile.open(destination, "w:gz") as output:
                    for path in sorted(source.iterdir()):
                        output.add(path, arcname=path.name)
                return destination

            mismatch = "3.14" if profile["python_version"] != "3.14" else "3.10"
            prefix = temporary / "installed"
            command = ["bash", str(install), "--prefix", str(prefix),
                       "--python-path", sys.executable, "--bundle"]
            failed = subprocess.run([*command, str(archive(mismatch))], cwd=temporary,
                                    text=True, capture_output=True)
            self.assertNotEqual(failed.returncode, 0)
            self.assertIn(f"bundle requires CPython {mismatch}", failed.stderr)
            self.assertFalse((prefix / "current").exists())
            installed = subprocess.run([*command, str(archive(profile["python_version"]))],
                                       cwd=temporary, text=True, capture_output=True)
            self.assertEqual(installed.returncode, 0, installed.stderr)
            saved = prefix / "current/SYSTEM-PLATFORM.json"
            self.assertEqual(json.loads(saved.read_text())["python_executable"],
                             profile["python_executable"])
            launched = subprocess.check_output(
                [str(prefix / "bin/isos"), "--version"], cwd=temporary, text=True,
                env={"PATH": "/usr/bin:/bin", "EI_PYTHON": "/wrong/python"},
            ).splitlines()
            self.assertEqual(launched, [profile["python_executable"], str(saved.resolve())])


if __name__ == "__main__":
    unittest.main()
