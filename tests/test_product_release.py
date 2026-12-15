"""Unit checks for the unified product release gate."""

from __future__ import annotations

import importlib.util
import pathlib
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "product_release", ROOT / "scripts/verify_product_release.py"
)
assert SPEC and SPEC.loader
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)
CONTENT_GATE = MODULE.check_public_content


class ProductReleaseGateTest(unittest.TestCase):
    def setUp(self) -> None:
        self.content_check = patch.object(MODULE, "check_public_content").start()
        self.addCleanup(patch.stopall)
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = pathlib.Path(self.temp.name)
        (self.root / "ei").mkdir()
        (self.root / "ui").mkdir()
        (self.root / "Cargo.toml").write_text(
            '[workspace.package]\nversion = "0.2.1"\n'
        )
        (self.root / "ei/pyproject.toml").write_text('[project]\nversion = "0.2.1"\n')
        (self.root / "ui/package.json").write_text('{"version":"0.2.1"}')

    def test_matching_tag_and_versions_pass(self) -> None:
        with (
            patch.object(MODULE, "ROOT", self.root),
            patch.object(MODULE, "git", return_value="abc"),
        ):
            MODULE.verify("v0.2.1")

    def test_mismatched_versions_or_master_reject(self) -> None:
        with (
            patch.object(MODULE, "ROOT", self.root),
            patch.object(MODULE, "git", return_value="abc"),
            self.assertRaises(ValueError),
        ):
            MODULE.verify("v0.2.2")
        with (
            patch.object(MODULE, "ROOT", self.root),
            patch.object(MODULE, "git", side_effect=["abc", "abc", "def"]),
            self.assertRaises(ValueError),
        ):
            MODULE.verify("v0.2.1")

    def test_public_policy_rejection_blocks_an_aligned_release(self) -> None:
        self.content_check.side_effect = ValueError(
            "public snapshot policy rejected source"
        )
        with (
            patch.object(MODULE, "ROOT", self.root),
            patch.object(MODULE, "git", return_value="abc"),
            self.assertRaisesRegex(ValueError, "public snapshot policy"),
        ):
            MODULE.verify("v0.2.1")

    def test_content_gate_calls_manifest_symlink_and_policy_checks(self) -> None:
        with (
            patch.object(MODULE, "ROOT", self.root),
            patch.object(MODULE, "tracked_manifest", return_value={}) as manifest,
            patch.object(MODULE, "validate_public_symlinks") as symlinks,
            patch.object(MODULE, "git", return_value=""),
            patch.object(
                MODULE, "audit_public_tree", return_value=["roadmap.md: excluded_path"]
            ),
        ):
            with self.assertRaisesRegex(ValueError, "excluded_path"):
                CONTENT_GATE()
            manifest.assert_called_once_with(self.root)
            symlinks.assert_called_once_with(self.root, {})


class ProductConfigurationStagingTest(unittest.TestCase):
    def test_bundle_uses_only_canonical_defaults_and_notes(self) -> None:
        script = (ROOT / "install.sh").read_text()
        staging = script.split("# Stage shipped configuration only;", 1)[1].split(
            "# End shipped configuration staging.", 1
        )[0]
        staging = "# Stage shipped configuration only;" + staging
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory) / "source"
            stage = pathlib.Path(directory) / "stage"
            (root / "config").mkdir(parents=True)
            names = ("ei.toml", "prompt.md", "eos.toml", "isos.toml", "ui.toml")
            for name in names:
                shutil.copy2(ROOT / f"config/{name}", root / f"config/{name}")
            for name in ("ei.toml", "isos.toml", "ui.toml"):
                self.assertEqual(
                    tomllib.loads((root / f"config/{name}").read_text()), {}
                )
            self.assertIn("## Environment", (root / "config/prompt.md").read_text())
            marker = "PRIVATE_MACHINE_ONLY_73"
            self.assertEqual((ROOT / "config/mission.md").read_bytes(), b"")
            (root / "config/mission.md").write_text(f"# {marker}\n")
            private_paths = [
                "isos/custom/local.toml",
                "isos/isos.toml",
                "isos/install.toml",
                "isos/launch.toml",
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
                target = root / "config" / name
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text(f"# {marker}\n")
            (stage / "share/isos/config").mkdir(parents=True)
            subprocess.run(
                ["bash", "-eu", "-c", staging],
                env={"ROOT": str(root), "STAGE": str(stage)},
                check=True,
            )
            self.assertEqual(
                sorted(
                    path.name
                    for path in (stage / "share/isos/config").iterdir()
                    if path.is_file()
                ),
                sorted((*names, "mission.md")),
            )
            self.assertEqual((stage / "share/isos/config/mission.md").read_bytes(), b"")
            for name in names:
                self.assertEqual(
                    (stage / f"share/isos/config/{name}").read_bytes(),
                    (root / f"config/{name}").read_bytes(),
                )
            for obsolete in ("etc", "share/defaults"):
                self.assertEqual(
                    list((stage / "share/isos/ei" / obsolete).rglob("*.toml")), []
                )
            self.assertFalse((stage / "share/isos/ei/etc/ei/custom").exists())
            self.assertFalse((stage / "share/isos/config/auth.json").exists())
            self.assertFalse(
                (stage / "share/isos/config/package-sources.json").exists()
            )
            for path in stage.rglob("*"):
                self.assertFalse(path.is_symlink())
                if path.is_file():
                    self.assertNotIn(marker.encode(), path.read_bytes())


if __name__ == "__main__":
    unittest.main()
