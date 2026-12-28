"""Public snapshot policy tests use isolated Git indexes and synthetic secrets."""

import contextlib
import io
import json
import os
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from scripts.public_snapshot_policy import (
    audit_public_tree,
    policy_excludes,
    write_report,
)


class PublicSnapshotPolicyTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        subprocess.run(["git", "init", "-q", str(self.root)], check=True)

    def track(self, relative, text):
        path = self.root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        subprocess.run(
            ["git", "-C", str(self.root), "add", "-f", "--", relative], check=True
        )
        return path

    def test_allows_public_simulator_upstream_examples_and_agent_guide(self):
        self.track(
            "README.md",
            "[Product](https://github.com/Island-Team/isos-aether)\n"
            "[Demo](https://github.com/Island-Team/isos-mujoco-sim.git)\n"
            "[Upstream](https://github.com/ggml-org/llama.cpp)\n"
            "[Example](https://github.com/vendor/example)\n",
        )
        self.track("AGENTS.md", "Follow the repository conventions.\n")
        self.track(".env.example", "TOKEN=REPLACE_ME\n")
        self.track(
            "docs/conventions.mdx",
            "Mark future work **Target design — not implemented**.\n"
            "```md\n**Target design — not implemented:** example only\n```\n",
        )
        self.assertEqual(audit_public_tree(self.root), [])

    def test_excludes_roadmaps_secrets_editor_state_and_private_integrations(self):
        paths = [
            "release.md",
            "release_cn.md",
            ".venv/bin/activate",
            "type.md",
            "docs/specs/roadmap.mdx",
            "docs_cn/specs/roadmap_cn.mdx",
            ".vscode/settings.json",
            "data/state.json",
            "data/graph-pool/private.toml",
            "data/graph-pool/nested/demo.nodes.json",
            "data/graph-pool/.env.local.nodes.json",
            "data/isos/config/graph-pool/demo.nodes.json",
            ".worktrees/feature/README.md",
            ".zcode/state.json",
            ".env",
            "config/.env.production",
            "config/auth.json",
            "config/package-sources.json",
            "secrets.toml",
            "device.pem",
            "device.key",
            "scripts/ros2_adapter/driver.py",
            "share/eos/skills/native/robot.skill",
            "etc/eos/eos.example.toml",
            "ei/etc/ei/custom/device.toml",
            "config/deployments/local.json",
            "config/isos/custom.toml",
            "config/isos/custom/device.json",
            "config/isos/install.toml",
            "config/isos/isos.toml",
            "config/isosui.toml",
            "config/ei/ei.toml",
            "config/ei/island.toml",
            "config/ei/models.toml",
            "config/ei/modes.toml",
            "config/ei/prompts.toml",
            "config/ei/prompt.md",
            "config/ei/missions.toml",
            "config/ei/profiles/live.toml",
            "config/ei/profiles/fleet.toml",
            "config/ei/profiles/custom.toml",
            "config/ei/custom/device.toml",
        ]
        for relative in paths:
            with self.subTest(relative=relative):
                self.assertTrue(policy_excludes(relative))
                self.track(relative, "synthetic-sensitive-body")
        errors = audit_public_tree(self.root)
        self.assertEqual(len(errors), len(paths))
        self.assertTrue(all(error.endswith(": excluded_path") for error in errors))
        self.assertNotIn("synthetic-sensitive-body", "\n".join(errors))
        for portable in (
            "config/ei.toml",
            "config/prompt.md",
            "config/eos.toml",
            "config/isos.toml",
            "config/ui.toml",
            "contract/version-support.toml",
            "data/graph-pool/demo.nodes.json",
            "data/graph-pool/web-ui-demo.json",
            "data/graph-pool/README.md",
            "data/graph-pool/README_cn.md",
        ):
            self.assertFalse(policy_excludes(portable), portable)
        self.assertFalse(policy_excludes("docs/api.mdx"))
        self.assertFalse(policy_excludes("docs_cn/api_cn.mdx"))
        self.assertFalse(policy_excludes("scripts/verify_product_release.py"))
        self.assertFalse(policy_excludes("AGENTS.md"))
        self.assertFalse(policy_excludes("docs/roadmapping.mdx"))
        self.assertFalse(policy_excludes("docs/release.mdx"))
        self.assertFalse(policy_excludes("docs_cn/release_cn.mdx"))
        self.assertTrue(policy_excludes("scripts/ros2_adapter/"))

    def test_rejects_private_defaults_in_any_text_and_other_team_repositories(self):
        private = "Island-Team/" + "isos-" + "p"
        self.track("config/install.toml", 'repository = "' + private + '"\n')
        self.track("src/default.rs", 'const REPO: &str = "' + private + '";\n')
        self.track(
            "docs/integration.mdx",
            "[Private integration](https://github.com/Island-Team/robot-tools)\n",
        )
        errors = audit_public_tree(self.root)
        self.assertIn('"config/install.toml": private_repository_literal', errors)
        self.assertIn('"src/default.rs": private_repository_literal', errors)
        self.assertIn('"docs/integration.mdx": external_team_repository', errors)
        self.assertFalse(any(private in error for error in errors))

    def test_policy_and_own_tests_only_exempt_literal_check(self):
        private = "Island-Team/" + "isos-" + "p"
        self.track("scripts/public_snapshot_policy.py", "# " + private + "\n")
        self.track("tests/test_public_snapshot_policy.py", "# " + private + "\n")
        self.track("scripts/other.py", "# " + private + "\n")
        self.assertEqual(
            audit_public_tree(self.root),
            ['"scripts/other.py": private_repository_literal'],
        )

    def test_rejects_inline_reference_and_encoded_roadmap_destinations(self):
        self.track("README.md", "[Plan](docs/roadmap.mdx#next)\n")
        self.track("docs/map.mdx", "[doc:plan]: <core/roadmap_cn.md>\n")
        self.track(
            "docs/remote.mdx", "[Plan](https://example.org/roadmap%2Emd?raw=1)\n"
        )
        errors = audit_public_tree(self.root)
        self.assertEqual(len(errors), 3)
        self.assertTrue(all(error.endswith(": roadmap_link") for error in errors))

    def test_rejects_roadmap_autolinks_and_html_links(self):
        self.track("docs/auto.mdx", "<https://example.org/roadmap.md>\n")
        self.track("docs/html.mdx", '<a href="core/roadmap_cn.md">Plan</a>\n')
        self.assertEqual(
            audit_public_tree(self.root),
            [
                '"docs/auto.mdx": roadmap_link',
                '"docs/html.mdx": roadmap_link',
            ],
        )

    def test_rejects_authored_target_notes_in_both_languages(self):
        self.track(
            "docs/design.mdx",
            "**Target design — not implemented in full:** private research\n",
        )
        self.track("docs_cn/design_cn.mdx", "**目标设计——尚未完整实现：** 私有研究\n")
        errors = audit_public_tree(self.root)
        self.assertEqual(len(errors), 2)
        self.assertTrue(
            all(error.endswith(": private_target_design") for error in errors)
        )

    def test_ignores_untracked_text_and_reads_modified_tracked_bytes(self):
        path = self.track("config.toml", "repository = 'public'\n")
        (self.root / ".env").write_text("untracked-secret")
        self.assertEqual(audit_public_tree(self.root), [])
        path.write_text("Island-Team/" + "isos-" + "p")
        self.assertEqual(
            audit_public_tree(self.root), ['"config.toml": private_repository_literal']
        )

    def test_does_not_follow_replaced_files_or_parent_symlinks(self):
        path = self.track("settings/config.toml", "public\n")
        with tempfile.TemporaryDirectory() as outside:
            outside_root = Path(outside)
            (outside_root / "config.toml").write_text("sensitive-outside")
            path.unlink()
            path.parent.rmdir()
            path.parent.symlink_to(outside_root, target_is_directory=True)
            self.assertEqual(
                audit_public_tree(self.root),
                ['"settings/config.toml": unreadable_tracked_path'],
            )

    def test_cli_report_contains_codes_and_paths_without_source_text(self):
        self.track(".env", "DO_NOT_PRINT_THIS_SECRET")
        script = (
            Path(__file__).resolve().parents[1] / "scripts/public_snapshot_policy.py"
        )
        output_directory = tempfile.TemporaryDirectory()
        self.addCleanup(output_directory.cleanup)
        output = Path(output_directory.name) / "report.json"
        result = subprocess.run(
            [sys.executable, str(script), str(self.root), "--output", str(output)],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(result.returncode, 1)
        report = json.loads(output.read_text())
        self.assertEqual(report, {"passed": False, "errors": ['".env": excluded_path']})
        self.assertNotIn(
            "DO_NOT_PRINT_THIS_SECRET",
            result.stdout + result.stderr + output.read_text(),
        )

    def test_cli_rejects_output_inside_root_without_overwriting_tracked_bytes(self):
        tracked = self.track("README.md", "reviewed public content\n")
        script = (
            Path(__file__).resolve().parents[1] / "scripts/public_snapshot_policy.py"
        )
        with tempfile.TemporaryDirectory() as directory:
            alias = Path(directory) / "linked-root"
            alias.symlink_to(self.root, target_is_directory=True)
            for output in (
                tracked,
                alias / "README.md",
                self.root / "new" / "report.json",
            ):
                with self.subTest(output=output):
                    result = subprocess.run(
                        [
                            sys.executable,
                            str(script),
                            str(self.root),
                            "--output",
                            str(output),
                        ],
                        capture_output=True,
                        text=True,
                        check=False,
                    )
                    self.assertEqual(result.returncode, 2)
                    self.assertIn(
                        "--output must be outside the audited root", result.stderr
                    )
                    self.assertEqual(tracked.read_text(), "reviewed public content\n")
                    self.assertFalse((self.root / "new").exists())
                    self.assertNotIn(
                        "reviewed public content", result.stdout + result.stderr
                    )

    def test_cli_report_detaches_an_external_hardlink_without_mutating_source(self):
        tracked = self.track("README.md", "reviewed public content\n")
        script = (
            Path(__file__).resolve().parents[1] / "scripts/public_snapshot_policy.py"
        )
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "report.json"
            os.link(tracked, output)
            result = subprocess.run(
                [sys.executable, str(script), str(self.root), "--output", str(output)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(tracked.read_text(), "reviewed public content\n")
            self.assertEqual(
                json.loads(output.read_text()), {"passed": True, "errors": []}
            )
            self.assertFalse(os.path.samefile(tracked, output))
            self.assertEqual(stat.S_IMODE(output.stat().st_mode), 0o600)
            self.assertEqual(list(Path(directory).iterdir()), [output])

    def test_failed_report_replacement_preserves_destination_and_cleans_tempfile(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "report.json"
            output.write_text("previous receipt\n")
            with (
                patch(
                    "scripts.public_snapshot_policy.os.replace",
                    side_effect=OSError("synthetic"),
                ),
                self.assertRaises(OSError),
            ):
                write_report(output, {"passed": True})
            self.assertEqual(output.read_text(), "previous receipt\n")
            self.assertEqual(list(Path(directory).iterdir()), [output])

    def test_registry_roadmap_destinations_reject_in_either_language(self):
        for language, destination in (
            ("en", "docs/specs/roadmap.mdx"),
            ("zh", "docs_cn/specs/roadmap_cn.mdx"),
        ):
            with self.subTest(language=language):
                en = destination if language == "en" else "README.md"
                zh = destination if language == "zh" else "README_cn.md"
                self.track(
                    "docs/topics.toml",
                    f'version = 1\n[pages.project]\nen = "{en}"\nzh = "{zh}"\n',
                )
                self.assertEqual(
                    audit_public_tree(self.root),
                    ['"docs/topics.toml": roadmap_registry_destination'],
                )

    def test_registry_toml_and_types_reject_without_displaying_contents(self):
        cases = [
            ("pages = [synthetic-secret", "invalid_topic_registry_toml"),
            ("version = 1\npages = []\n", "invalid_topic_registry_type"),
            ('version = "synthetic-secret"\n[pages]\n', "invalid_topic_registry_type"),
            (
                'version = 1\n[pages.project]\nen = 3\nzh = "README_cn.md"\n',
                "invalid_topic_registry_type",
            ),
            (
                'version = 1\n[pages.project]\nen = "README.md"\nzh = "README_cn.md"\nparent = []\n',
                "invalid_topic_registry_type",
            ),
            (
                'version = 1\n[pages]\n[topics.example]\npage = []\nanchor = "example"\n',
                "invalid_topic_registry_type",
            ),
        ]
        for text, code in cases:
            with self.subTest(code=code, text=text):
                self.track("docs/topics.toml", text)
                errors = audit_public_tree(self.root)
                self.assertEqual(errors, [f'"docs/topics.toml": {code}'])
                self.assertNotIn("synthetic-secret", "\n".join(errors))
        path = self.track("docs/topics.toml", "placeholder")
        path.write_bytes(b"\xff")
        self.assertEqual(
            audit_public_tree(self.root),
            ['"docs/topics.toml": invalid_topic_registry_toml'],
        )

    def test_valid_public_registry_passes(self):
        self.track(
            "docs/topics.toml",
            'version = 1\n[pages.project]\nen = "README.md"\nzh = "README_cn.md"\n[topics.example]\npage = "project"\nanchor = "example"\n',
        )
        self.assertEqual(audit_public_tree(self.root), [])

    def test_non_repository_error_does_not_expose_git_diagnostics(self):
        with (
            tempfile.TemporaryDirectory() as directory,
            contextlib.redirect_stdout(io.StringIO()) as stdout,
        ):
            self.assertEqual(
                audit_public_tree(Path(directory)), [".: git_inventory_failed"]
            )
        self.assertEqual(stdout.getvalue(), "")


if __name__ == "__main__":
    unittest.main()
