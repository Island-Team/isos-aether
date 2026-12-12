"""Check planning and failure evidence without invoking build tools."""

from __future__ import annotations

import json
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from scripts import check


class CheckTests(unittest.TestCase):
    def test_failure_stops_plan_and_preserves_output_and_status(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "evidence"

            def fail(command, **kwargs):
                kwargs["stdout"].write("boundary rejected\n")
                return subprocess.CompletedProcess(command, 4)

            with patch.object(check.subprocess, "run", side_effect=fail) as child:
                code = check.run(
                    [(check.ROOT, ["first"]), (check.ROOT, ["second"])], output
                )
            self.assertEqual(code, 4)
            self.assertEqual(child.call_count, 1)
            self.assertEqual((output / "01.log").read_text(), "boundary rejected\n")
            self.assertEqual(
                json.loads((output / "commands.json").read_text())[0]["returncode"], 4
            )

    def test_missing_tool_is_recorded(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "evidence"
            with patch.object(
                check.subprocess, "run", side_effect=FileNotFoundError("missing tool")
            ):
                self.assertEqual(check.run([(check.ROOT, ["missing"])], output), 127)
            self.assertIn("missing tool", (output / "01.log").read_text())

    def test_existing_evidence_cannot_be_overwritten(self):
        with (
            tempfile.TemporaryDirectory() as directory,
            self.assertRaises(FileExistsError),
        ):
            check.run([], Path(directory))

    def test_list_does_not_create_evidence_or_execute(self):
        with patch.object(check, "run") as run:
            self.assertEqual(check.main(["--scope", "docs", "--list"]), 0)
        run.assert_not_called()

    def test_success_runs_in_selected_directory_with_source_import_roots(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            command = [
                check.sys.executable,
                "-c",
                "import os; print(os.getcwd()); print(os.environ['PYTHONPATH'])",
            ]
            self.assertEqual(check.run([(root, command)], root / "evidence"), 0)
            lines = (root / "evidence/01.log").read_text().splitlines()
            self.assertEqual(lines[0], str(root))
            self.assertIn(
                str(check.ROOT / "ei/package"), lines[1].split(check.os.pathsep)
            )

    def test_all_and_format_preview_never_runs_tools(self):
        with (
            patch.object(check, "plan", return_value=[]) as build,
            patch.object(check, "run") as run,
        ):
            self.assertEqual(
                check.main(["--scope", "docs", "--scope", "all", "--format", "--list"]),
                0,
            )
        self.assertEqual(build.call_args.args[0], list(check.SCOPES))
        run.assert_not_called()

    def test_interpreter_keeps_virtual_environment_symlink(self):
        with (
            patch.dict(
                check.os.environ, {"EI_PYTHON": str(check.ROOT / "ei/.venv/bin/python")}
            ),
            patch.object(check, "plan", return_value=[]) as build,
        ):
            self.assertEqual(check.main(["--scope", "ei", "--list"]), 0)
        self.assertEqual(
            build.call_args.args[2], str(check.ROOT / "ei/.venv/bin/python")
        )

    def test_combined_scopes_deduplicate_ui_and_keep_rust_owner_setup(self):
        steps = check.plan(["ui", "rust"], ["camera-control"], "/prepared/python")
        self.assertEqual(sum(command == ["npm", "test"] for _, command in steps), 1)
        self.assertIn((check.ROOT, ["bash", "tests/test_rust_workspace.sh"]), steps)
        self.assertIn((check.ROOT / "ui", ["npm", "run", "build"]), steps)

        self.assertIn(
            (
                check.ROOT,
                [
                    "/prepared/python",
                    "-m",
                    "unittest",
                    "discover",
                    "-s",
                    "tests",
                    "-p",
                    "test_robot_graph.py",
                ],
            ),
            steps,
        )
        self.assertIn(
            (
                check.ROOT,
                [
                    "cargo",
                    "test",
                    "-p",
                    "eos-owner",
                    "--lib",
                    "explicit_route_executes_carrier_service_and_stop_fences_it",
                ],
            ),
            steps,
        )


if __name__ == "__main__":
    unittest.main()
