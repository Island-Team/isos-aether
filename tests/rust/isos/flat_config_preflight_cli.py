"""Verify flat graph Apply with real source owner adapters.

Build the Rust workspace and prepare EI first. Set ISOS_BIN and
ISOS_AETHER_BIN_DIR when using another build output directory.
"""

import hashlib
import json
import os
import subprocess
import tempfile
import tomllib
import unittest
from pathlib import Path

WORKSPACE = Path(__file__).resolve().parents[3]
ISOS = Path(os.environ.get("ISOS_BIN", WORKSPACE / "target/debug/isos"))
EOS_BIN_DIR = Path(os.environ.get("ISOS_AETHER_BIN_DIR", WORKSPACE / "target/debug"))


class FlatConfigPreflight(unittest.TestCase):
    """Apply qualification using the real source owner adapters."""

    def test_current_flat_defaults_apply_without_capturing_other_owners(self):
        with tempfile.TemporaryDirectory(prefix="isos-flat-preflight-") as temporary:
            root = Path(temporary)
            home = root / "home"
            component = root / "component"
            component.mkdir()
            (component / "ei.toml").write_text("# private optional overrides\n")
            (component / "ui.toml").write_text("not valid TOML {{")
            (component / "isos.toml").write_text("not valid TOML {{")
            (component / "auth.json").write_text("PRIVATE_NOT_EI_INPUT")
            (component / "graph-pool").mkdir()
            (component / "graph-pool/demo.nodes.json").write_text("unrelated")
            environment = dict(os.environ)
            for name in ("ISOS_CONFIG", "ISOSUI_CONFIG", "ISOS_MODE", "ISOS_PROFILE"):
                environment.pop(name, None)
            environment.update(
                {
                    "ISOS_HOME": str(home),
                    "ISOS_AETHER_BIN_DIR": str(EOS_BIN_DIR),
                    "ISOS_EI_BIN_DIR": str(WORKSPACE / "ei/bin"),
                    "ISOS_EI_DEFAULTS_DIR": str(component),
                    "ISOS_EI_FACTORY_DEFAULTS_DIR": str(WORKSPACE / "config"),
                    "ISLAND_PREFIX": str(WORKSPACE / "ei"),
                    "EI_PYTHON": str(WORKSPACE / "ei/.venv/bin/python"),
                }
            )

            def run(*args):
                result = subprocess.run(
                    [str(ISOS), *map(str, args)],
                    env=environment,
                    capture_output=True,
                    text=True,
                    timeout=120,
                    check=False,
                )
                self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
                return result

            run("config", "init", "--template", "mock")
            graph = home / "config/graph-pool/demo.nodes.json"
            self.assertEqual(json.loads(graph.read_text())["version"], "0.2.2")
            revision = hashlib.sha256(graph.read_bytes()).hexdigest()
            run("build")
            run("apply", "demo", "--file", graph, "--revision", revision)
            generated = home / "data/isos/state/generated/default"
            selection = json.loads((generated / "selection.json").read_text())
            generation = selection["entries"][revision]["generation"]
            leaf = generated / "v2" / revision / generation
            manifest = json.loads((leaf / "manifest.json").read_text())
            captured = {item["path"] for item in manifest["defaults"]}
            self.assertTrue({"ei.toml", "prompt.md", "eos.toml"} <= captured)
            self.assertFalse({"ui.toml", "isos.toml", "auth.json"} & captured)
            self.assertFalse((leaf / "ei/auth.json").exists())
            self.assertFalse((leaf / "ei/graph-pool").exists())
            self.assertTrue((leaf / "ei/prompt.md").is_file())
            owner_config = tomllib.loads((leaf / "ei/ei.toml").read_text())
            self.assertEqual(owner_config["default"], "isos")
            self.assertIn("gateway", owner_config["modes"]["isos"])
            self.assertFalse((leaf / "ei/modes.toml").exists())
            self.assertFalse((leaf / "ei/profiles").exists())
            (component / "ui.toml").write_text("different unrelated malformed TOML {{{")
            run("apply", "demo", "--file", graph, "--revision", revision)
            repeated = json.loads((generated / "selection.json").read_text())
            self.assertEqual(repeated["entries"][revision]["generation"], generation)


if __name__ == "__main__":
    unittest.main(verbosity=2)
