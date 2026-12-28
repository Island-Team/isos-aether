"""Exercise checkout build routing with real UI fingerprints and stub compilers."""

import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

from scripts.ui_build_cache import INPUTS

ROOT = Path(__file__).resolve().parents[1]


class CheckoutBuildTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = root = Path(temporary.name) / "source checkout"
        for directory in ("scripts", "tools", "target/debug", "ui/src"):
            (root / directory).mkdir(parents=True)
        for name in ("isos", "isos.sh", "install_dev.sh", "scripts/ui_build_cache.py"):
            shutil.copy2(ROOT / name, root / name)
        for name in INPUTS:
            path = root / "ui" / name
            path.parent.mkdir(exist_ok=True)
            path.touch()
        for name in ("libisland_foundation.so", "libisland_node_sdk.so"):
            (root / "target/debug" / name).touch()
        for name in ("log_directory", "jsonl_log", "rust_build_cache"):
            (root / "scripts" / f"{name}.py").touch()
        (root / "scripts/system_platform.py").write_text(
            """print('{"python_executable": "/usr/bin/python3", "bubblewrap_compatible": false}')"""
        )

        def executable(name, body):
            path = root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("#!/bin/sh\nset -eu\n" + body + "\n")
            path.chmod(0o755)

        for name in ("cargo", "node", "uv", "protoc", "git"):
            executable("tools/" + name, "exit 0")
        executable("ei/.venv/bin/python", "exit 0")
        executable("target/debug/isos", 'echo "native $*"')
        executable(
            "tools/npm",
            """
case "$*" in
  ci*) mkdir -p node_modules ;;
  'run build:local')
    echo webpack
    mkdir -p dist/local
    cp src/theme.scss dist/local/index.html
    touch dist/local/manifest.json ;;
  'run build:tui') mkdir -p dist/tui && touch dist/tui/index.js ;;
esac
""",
        )
        self.source = root / "ui/src/theme.scss"
        self.source.write_text("first")
        self.bundle = root / "ui/dist/local/index.html"

    def launch(self, *args):
        return subprocess.run(
            [self.root / "isos", *args],
            cwd=self.root.parent,
            env={
                "PATH": f"{self.root}/tools:{os.environ['PATH']}",
                "HOME": str(self.root),
                "ISOS_MODE": "dev",
            },
            text=True,
            capture_output=True,
            check=True,
        ).stdout

    def test_cached_rebuild_and_plain_build(self):
        args = ("--profile", "lab", "build", "--all", "--deployment=demo")
        first = self.launch(*args)
        self.assertIn("webpack", first)
        self.assertEqual(first.count("native "), 1)
        self.assertIn("native --profile lab --deployment=demo build", first)
        self.assertNotIn("webpack", self.launch(*args))
        for tree in ("docs", "docs_cn"):
            page = self.root / tree / "start.mdx"
            page.parent.mkdir()
            page.write_text("# First use")
            self.assertIn("webpack", self.launch(*args))
            page.write_text("# Updated")
            self.assertIn("webpack", self.launch(*args))
        self.source.write_text("second")
        self.assertEqual(self.launch("build"), "native build\n")
        self.assertEqual(self.bundle.read_text(), "first")
        self.assertIn("webpack", self.launch(*args))
        self.assertEqual(self.bundle.read_text(), "second")
        self.bundle.write_text("damaged")
        self.assertIn("webpack", self.launch(*args))
        self.assertEqual(self.bundle.read_text(), "second")

    def test_read_only_and_unrelated_commands_do_not_build(self):
        self.assertIn("--all", self.launch("build", "--all", "--help"))
        for args in (("pkg", "build", "--all"), ("build", "--all", "--unknown")):
            self.assertIn("native " + " ".join(args), self.launch(*args))
        self.assertFalse(self.bundle.exists())

    def test_failed_ui_build_does_not_publish_cache_or_build_library(self):
        (self.root / "tools/npm").write_text(
            '#!/bin/sh\n[ "$*" != "run build:local" ] || exit 17\nmkdir -p node_modules\n'
        )
        with self.assertRaises(subprocess.CalledProcessError) as failure:
            self.launch("build", "--all")
        self.assertEqual(failure.exception.returncode, 17)
        self.assertNotIn("native ", failure.exception.stdout)
        self.assertFalse((self.root / "ui/dist/.dev-inputs.sha256").exists())
