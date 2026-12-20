"""Development installs must rebuild when relocated EOS source changes."""

import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from scripts import rust_build_cache


class RustBuildCacheTests(unittest.TestCase):
    def test_eos_source_changes_invalidate_cached_workspace_build(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for name in (
                "Cargo.toml",
                "Cargo.lock",
                "config/isos.toml",
                "contract/version-support.toml",
                "scripts/generate_client_contracts.mjs",
                "ui/package-lock.json",
                "crates/eos-builtin-nodes/pool/vision/export.rs",
            ):
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("initial\n")
            with (
                patch.object(rust_build_cache, "ROOT", root),
                patch.object(
                    rust_build_cache.subprocess,
                    "check_output",
                    return_value=b"toolchain",
                ),
            ):
                initial = rust_build_cache.fingerprint("dev")
                node = root / "crates/eos-builtin-nodes/pool/vision/export.rs"
                node.write_text("changed node\n")
                self.assertNotEqual(initial, rust_build_cache.fingerprint("dev"))
                node.unlink()
                self.assertNotEqual(initial, rust_build_cache.fingerprint("dev"))

    def test_embedded_graph_changes_invalidate_cached_workspace_build(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for name in (
                "Cargo.toml",
                "Cargo.lock",
                "contract/version-support.toml",
                "scripts/generate_client_contracts.mjs",
                "ui/package-lock.json",
                "data/graph-pool/demo-mujoco.nodes.json",
                "data/graph-pool/web-ui-demo-mujoco.json",
            ):
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("initial")
            with (
                patch.object(rust_build_cache, "ROOT", root),
                patch.object(
                    rust_build_cache.subprocess,
                    "check_output",
                    return_value=b"toolchain",
                ),
            ):
                before = rust_build_cache.fingerprint("dev")
                (root / "data/graph-pool/local-draft.nodes.json").write_text("draft")
                self.assertEqual(before, rust_build_cache.fingerprint("dev"))
                (root / "data/graph-pool/web-ui-demo-mujoco.json").write_text("layout")
                self.assertNotEqual(before, rust_build_cache.fingerprint("dev"))

    def test_settings_notes_and_private_overrides_do_not_invalidate_runtime_defaults(
        self,
    ):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for name in (
                "Cargo.toml",
                "Cargo.lock",
                "config/isos.toml",
                "contract/version-support.toml",
                "scripts/generate_client_contracts.mjs",
                "ui/package-lock.json",
                "crates/isos-server/src/app/config.rs",
            ):
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("canonical")
            with (
                patch.object(rust_build_cache, "ROOT", root),
                patch.object(
                    rust_build_cache.subprocess,
                    "check_output",
                    return_value=b"toolchain",
                ),
            ):
                before = rust_build_cache.fingerprint("dev")
                for name in (
                    "config/isos/install.toml",
                    "config/isos/custom/local.toml",
                    "config/isosui.toml",
                ):
                    path = root / name
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_text("private override")
                self.assertEqual(before, rust_build_cache.fingerprint("dev"))
                (root / "config/isos.toml").write_text("# changed settings note\n")
                self.assertEqual(before, rust_build_cache.fingerprint("dev"))
                (root / "crates/isos-server/src/app/config.rs").write_text(
                    "changed runtime defaults"
                )
                self.assertNotEqual(before, rust_build_cache.fingerprint("dev"))

    def test_foundation_staging_does_not_invalidate_unchanged_source(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            files = [
                "Cargo.toml",
                "Cargo.lock",
                "config/isos.toml",
                "contract/version-support.toml",
                "scripts/generate_client_contracts.mjs",
                "ui/package-lock.json",
                "crates/island-foundation/python/isos_foundation/clock.py",
            ]
            for name in files:
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("source")
            with (
                patch.object(rust_build_cache, "ROOT", root),
                patch.object(
                    rust_build_cache.subprocess,
                    "check_output",
                    return_value=b"toolchain",
                ),
            ):
                initial = rust_build_cache.fingerprint("dev")
                for name in [
                    "python/isos_foundation/_native/libisos_foundation.so",
                    "dist/native.whl",
                    "build/output",
                    "python/isos_foundation.egg-info/PKG-INFO",
                ]:
                    path = root / "crates/island-foundation" / name
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_bytes(b"generated")
                self.assertEqual(initial, rust_build_cache.fingerprint("dev"))
                (root / files[-1]).write_text("changed Python clock facade")
                self.assertNotEqual(initial, rust_build_cache.fingerprint("dev"))


if __name__ == "__main__":
    unittest.main()
