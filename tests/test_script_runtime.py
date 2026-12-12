"""Checks for script logging and owner-boundary test setup."""

import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

from scripts.jsonl_log import logging_options
from scripts.log_directory import selected_log_directory

ROOT = Path(__file__).resolve().parents[1]


class ScriptRuntimeTest(unittest.TestCase):
    def test_factory_defaults_are_regular_self_contained_source(self):
        factory = ROOT / "config"
        self.assertTrue((factory / "ei.toml").is_file())
        for item in factory.rglob("*"):
            self.assertFalse(item.is_symlink(), str(item))

    def test_cli_calls_shared_native_contract_for_source_and_installed_dependencies(
        self,
    ):
        for source in (False, True):
            with (
                self.subTest(source=source),
                tempfile.TemporaryDirectory() as temporary,
            ):
                root = Path(temporary)
                (root / "scripts").mkdir()
                (root / "config").mkdir()
                for name in ("log_directory.py", "jsonl_log.py"):
                    shutil.copy2(ROOT / "scripts" / name, root / "scripts" / name)
                config = root / "config/isos.toml"
                config.write_text(
                    '[logging]\nlevel="debug"\ndetail="verbose"\nflow_interval_ms=500\nmax_bytes=65536\nbackups=2\n'
                )
                self._stage_foundation_stub(root, source=source)
                calls = root / "native-calls.jsonl"
                output = root / "data/log/build.jsonl"
                env = {"NATIVE_CALLS": str(calls), "ISOS_CONFIG": str(config)}
                result = subprocess.run(
                    [
                        "python3",
                        str(root / "scripts/jsonl_log.py"),
                        str(output),
                        "info",
                        "isos.install@aether-v0.2.2",
                        "--stdin",
                    ],
                    input="first\n\nsecond\n",
                    capture_output=True,
                    text=True,
                    check=True,
                    env=env,
                )
                self.assertEqual(result.stdout, "first\n\nsecond\n")
                captured = [json.loads(line) for line in calls.read_text().splitlines()]
                self.assertEqual(len(captured), 2)
                self.assertEqual(
                    [call["event"]["message"] for call in captured], ["first", "second"]
                )
                self.assertEqual(captured[0]["directory"], str(output.parent))
                self.assertEqual(captured[0]["stem"], "build")
                self.assertEqual(
                    captured[0]["options"],
                    {
                        "policy": {
                            "level": "debug",
                            "detail": "verbose",
                            "flow_interval_ms": 500,
                        },
                        "max_bytes": 65536,
                        "backups": 2,
                    },
                )
                self.assertEqual(captured[0]["event"]["fields"], {"log_kind": "detail"})
                self.assertNotIn("timestamp", captured[0]["event"])
                self.assertFalse(output.parent.exists())

    @staticmethod
    def _stage_foundation_stub(
        root: Path, *, source: bool = False, unavailable: bool = False
    ) -> None:
        if source:
            (root / "Cargo.toml").touch()
        package = (
            root
            / ("crates/island-foundation/python" if source else "ei/pkg")
            / "isos_foundation"
        )
        package.mkdir(parents=True)
        (package / "__init__.py").write_text("")
        body = (
            '    raise RuntimeError("native dependency unavailable")\n'
            if unavailable
            else (
                "    import json, os\n"
                '    with open(os.environ["NATIVE_CALLS"], "a") as output: output.write(json.dumps({"directory":str(directory),"stem":stem,"event":event,"options":options}) + "\\n")\n'
            )
        )
        (package / "logging.py").write_text(
            "def append_event(directory, stem, event, **options):\n" + body
        )

    def test_missing_native_dependency_preserves_build_output_without_an_alternate_writer(
        self,
    ):
        for package_present in (False, True):
            with (
                self.subTest(package_present=package_present),
                tempfile.TemporaryDirectory() as temporary,
            ):
                root = Path(temporary)
                (root / "scripts").mkdir()
                for name in ("log_directory.py", "jsonl_log.py"):
                    shutil.copy2(ROOT / "scripts" / name, root / "scripts" / name)
                if package_present:
                    self._stage_foundation_stub(root, unavailable=True)
                output = root / "data/log/build.jsonl"
                result = subprocess.run(
                    [
                        "python3",
                        str(root / "scripts/jsonl_log.py"),
                        str(output),
                        "info",
                        "source",
                        "--stdin",
                    ],
                    input="first\nsecond\n",
                    capture_output=True,
                    text=True,
                    check=False,
                    env={},
                )
                self.assertEqual(result.returncode, 1)
                self.assertEqual(result.stdout, "first\nsecond\n")
                self.assertEqual(result.stderr.count("diagnostics unavailable:"), 1)
                self.assertFalse(output.parent.exists())

    def test_log_selection_uses_flat_or_manager_selected_launch_without_creating_a_session(
        self,
    ):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            self.assertEqual(selected_log_directory(root, {}), root / "data/log")
            self.assertFalse((root / "data").exists())
            selection = root / "data/isos/state/logging/default/selection.json"
            selection.parent.mkdir(parents=True)
            launch = root / "data/log/2026-11-29_191020-123"
            selection.write_text(
                json.dumps({"directory": str(launch), "launch_id": launch.name})
            )
            self.assertEqual(selected_log_directory(root, {}), launch)
            override = root / "explicit"
            self.assertEqual(
                selected_log_directory(root, {"ISOS_LOG_DIR": str(override)}), override
            )
            self.assertFalse(launch.exists())
            selection.write_text(json.dumps({"directory": str(root / "outside")}))
            with self.assertRaises(ValueError):
                selected_log_directory(root, {})

    def test_runtime_and_installer_selectors_remain_separate_for_directory_and_policy(
        self,
    ):
        from unittest.mock import patch

        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            runtime = root / "runtime.toml"
            installer = root / "installer.toml"
            runtime.write_text(
                '[deployment]\nname="runtime"\n[logging]\nlevel="warn"\n'
            )
            installer.write_text(
                '[deployment]\nname="installer"\n[logging]\nlevel="error"\n'
            )
            expected = {}
            for name in ("runtime", "installer"):
                directory = root / "data/log" / name
                receipt = root / "data/isos/state/logging" / name / "selection.json"
                receipt.parent.mkdir(parents=True)
                receipt.write_text(
                    json.dumps({"directory": str(directory), "launch_id": name})
                )
                expected[name] = directory
            env = {
                "ISOS_HOME": str(root),
                "ISOS_CONFIG": str(runtime),
                "ISOS_INSTALL_CONFIG": str(installer),
            }
            self.assertEqual(selected_log_directory(root, env), expected["runtime"])
            self.assertEqual(
                selected_log_directory(root, env, installer=True), expected["installer"]
            )
            with patch.dict(os.environ, env, clear=True):
                self.assertEqual(logging_options(root)["policy"]["level"], "warn")
                self.assertEqual(
                    logging_options(root, installer=True)["policy"]["level"], "error"
                )
            for arguments, name in (([], "runtime"), (["--installer"], "installer")):
                result = subprocess.run(
                    [
                        "python3",
                        str(ROOT / "scripts/log_directory.py"),
                        str(root),
                        *arguments,
                    ],
                    capture_output=True,
                    text=True,
                    check=True,
                    env=env,
                )
                self.assertEqual(result.stdout.strip(), str(expected[name]))

    def test_bootstrap_uses_flat_staging_only_for_launches_with_definitely_absent_manager(
        self,
    ):
        import socket
        from unittest.mock import patch

        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            selection = root / "data/isos/state/logging/default/selection.json"
            selection.parent.mkdir(parents=True)
            launch = root / "data/log/previous"
            selection.write_text(
                json.dumps({"directory": str(launch), "launch_id": "previous"})
            )
            self.assertEqual(
                selected_log_directory(root, {}, bootstrap_command="web"),
                root / "data/log",
            )
            self.assertEqual(
                selected_log_directory(root, {}, bootstrap_command=""),
                root / "data/log",
            )
            self.assertEqual(
                selected_log_directory(root, {}, bootstrap_command="status"), launch
            )
            self.assertEqual(selected_log_directory(root, {}), launch)
            self.assertFalse(launch.exists())
            socket_path = root / "data/isos/run/manager.sock"
            socket_path.parent.mkdir(parents=True)
            with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as manager:
                manager.bind(str(socket_path))
                manager.listen(1)
                self.assertEqual(
                    selected_log_directory(root, {}, bootstrap_command="run"), launch
                )
            # A stale socket path is also definite absence, without unlinking it.
            self.assertEqual(
                selected_log_directory(root, {}, bootstrap_command="run"),
                root / "data/log",
            )
            self.assertTrue(socket_path.exists())
            with patch("log_directory.socket.socket") as constructor:
                probe = constructor.return_value.__enter__.return_value
                probe.connect.side_effect = TimeoutError()
                self.assertEqual(
                    selected_log_directory(root, {}, bootstrap_command="serve"), launch
                )
                probe.settimeout.assert_called_once_with(0.1)

    def test_launcher_stages_startup_and_follows_changed_selection_for_stderr(self):
        for launch_args in ([], ["web"]):
            with self.subTest(launch_args=launch_args):
                self._verify_launch_diagnostics(launch_args)

    def _verify_launch_diagnostics(self, launch_args):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "scripts").mkdir()
            (root / "config").mkdir()
            (root / "config/isos.toml").write_text('[launch]\nmode="dev"\n')
            for name in ("log_directory.py", "jsonl_log.py"):
                shutil.copy2(ROOT / "scripts" / name, root / "scripts" / name)
            shutil.copy2(ROOT / "isos.sh", root / "isos.sh")
            self._stage_foundation_stub(root)
            calls = root / "native-calls.jsonl"
            selection = root / "data/isos/state/logging/other/selection.json"
            selection.parent.mkdir(parents=True)
            old = root / "data/log/previous"
            old.mkdir(parents=True)
            (old / "launcher.jsonl").write_text("old history\n")
            selection.write_text(
                json.dumps({"directory": str(old), "launch_id": "previous"})
            )
            new = root / "data/log/new-launch"
            binary = root / "target/debug/isos"
            binary.parent.mkdir(parents=True)
            binary.write_text(
                "#!/usr/bin/env python3\nimport json, os, pathlib, sys\n"
                'directory=pathlib.Path(os.environ["FAKE_NEW_LOG_DIR"])\n'
                "directory.mkdir(parents=True)\n"
                'pathlib.Path(os.environ["FAKE_SELECTION"]).write_text(json.dumps({"directory":str(directory),"launch_id":"new-launch"}))\n'
                'print("new manager diagnostic", file=sys.stderr, flush=True)\n'
            )
            binary.chmod(0o755)
            env = {
                key: value
                for key, value in os.environ.items()
                if key
                not in {
                    "ISOS_LOG_DIR",
                    "ISOS_INSTALL_CONFIG",
                    "ISOS_PROFILE",
                    "ISOS_DEPLOYMENT",
                }
            }
            env.update(
                {
                    "ISOS_HOME": str(root),
                    "ISOS_CONFIG": str(root / "config/isos.toml"),
                    "ISOS_MODE": "dev",
                    "FAKE_NEW_LOG_DIR": str(new),
                    "FAKE_SELECTION": str(selection),
                    "NATIVE_CALLS": str(calls),
                }
            )
            result = subprocess.run(
                [str(root / "isos.sh"), "--deployment", "other", *launch_args],
                text=True,
                capture_output=True,
                timeout=5,
                check=False,
                env=env,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            captured = [json.loads(line) for line in calls.read_text().splitlines()]
            staged = [
                call["event"]["message"]
                for call in captured
                if call["directory"] == str(root / "data/log")
            ]
            self.assertTrue(
                any(message.startswith("launcher_starting") for message in staged)
            )
            self.assertTrue(
                any(message.startswith("launcher_exec") for message in staged)
            )
            self.assertNotIn("new manager diagnostic", " ".join(staged))
            self.assertEqual((old / "launcher.jsonl").read_text(), "old history\n")
            self.assertTrue(
                any(
                    call["directory"] == str(new)
                    and "new manager diagnostic" in call["event"]["message"]
                    for call in captured
                )
            )

    def test_stop_help_version_and_profile_never_require_diagnostic_helpers(self):
        for arguments in (
            ["--deployment", "other", "stop"],
            ["--help"],
            ["--version"],
            ["--profile", "p", "status"],
        ):
            with (
                self.subTest(arguments=arguments),
                tempfile.TemporaryDirectory() as temporary,
            ):
                root = Path(temporary)
                (root / "scripts").mkdir()
                (root / "config").mkdir()
                (root / "config/isos.toml").write_text('[launch]\nmode="dev"\n')
                invalid = root / "invalid.toml"
                invalid.write_text("not valid [ TOML")
                receipt = root / "data/isos/state/logging/other/selection.json"
                receipt.parent.mkdir(parents=True)
                receipt.write_text("not valid json")
                for name in ("log_directory.py", "jsonl_log.py"):
                    (root / "scripts" / name).write_text(
                        f'from pathlib import Path\nPath({str(root / "diagnostics-called")!r}).write_text("called")\n'
                        'raise SystemExit("diagnostic helper must not run")\n'
                    )
                shutil.copy2(ROOT / "isos.sh", root / "isos.sh")
                binary = root / "target/debug/isos"
                binary.parent.mkdir(parents=True)
                binary.write_text(
                    '#!/bin/sh\nprintf "native command ran\\n"\nprintf "native warning\\n" >&2\nexit 7\n'
                )
                binary.chmod(0o755)
                env = {
                    **os.environ,
                    "ISOS_HOME": str(root),
                    "ISOS_CONFIG": str(invalid),
                    "ISOS_LOG_DIR": "unsafe-relative",
                    "ISOS_MODE": "dev",
                    "TMPDIR": str(root / "unavailable-tmp"),
                }
                result = subprocess.run(
                    [str(root / "isos.sh"), *arguments],
                    capture_output=True,
                    text=True,
                    env=env,
                    timeout=5,
                    check=False,
                )
                self.assertEqual(result.returncode, 7, result.stderr)
                self.assertIn("native command ran", result.stdout)
                self.assertEqual(result.stderr, "native warning\n")
                self.assertFalse((root / "data/log").exists())
                self.assertFalse((root / "diagnostics-called").exists())

    def test_product_stop_uses_default_prefix_if_install_configuration_is_invalid(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "scripts").mkdir()
            (root / "config").mkdir()
            (root / "config/isos.toml").write_text('[launch]\nmode="product"\n')
            invalid = root / "invalid.toml"
            invalid.write_text("not valid [ TOML")
            shutil.copy2(ROOT / "isos.sh", root / "isos.sh")
            shutil.copy2(
                ROOT / "scripts/install_config.py", root / "scripts/install_config.py"
            )
            binary = root / ".local/isos/bin/isos"
            binary.parent.mkdir(parents=True)
            binary.write_text(
                '#!/bin/sh\nprintf "native Stop ran\\n"\nprintf "Stop warning\\n" >&2\nexit 7\n'
            )
            binary.chmod(0o755)
            env = {
                key: value
                for key, value in os.environ.items()
                if key not in {"ISOS_INSTALL_ROOT", "ISOS_PROFILE"}
            }
            env.update(
                {
                    "HOME": str(root),
                    "ISOS_HOME": str(root),
                    "ISOS_CONFIG": str(invalid),
                    "ISOS_MODE": "product",
                    "TMPDIR": str(root / "unavailable-tmp"),
                }
            )
            result = subprocess.run(
                [str(root / "isos.sh"), "stop"],
                capture_output=True,
                text=True,
                env=env,
                timeout=5,
                check=False,
            )
            self.assertEqual(result.returncode, 7, result.stderr)
            self.assertEqual(result.stdout, "native Stop ran\n")
            self.assertEqual(result.stderr, "Stop warning\n")
            self.assertFalse((root / "data/log").exists())

    def test_failed_diagnostic_selection_and_writes_do_not_change_command_outcome(self):
        for failing in ("selector", "writer"):
            with (
                self.subTest(failing=failing),
                tempfile.TemporaryDirectory() as temporary,
            ):
                root = Path(temporary)
                (root / "scripts").mkdir()
                (root / "config").mkdir()
                (root / "config/isos.toml").write_text('[launch]\nmode="dev"\n')
                shutil.copy2(ROOT / "isos.sh", root / "isos.sh")
                (root / "scripts/log_directory.py").write_text(
                    "raise SystemExit(9)\n"
                    if failing == "selector"
                    else f"print({str(root / 'data/log')!r})\n"
                )
                (root / "scripts/jsonl_log.py").write_text("raise SystemExit(11)\n")
                binary = root / "target/debug/isos"
                binary.parent.mkdir(parents=True)
                binary.write_text(
                    '#!/bin/sh\nprintf "native command ran\\n"\nprintf "native error\\n" >&2\nexit 7\n'
                )
                binary.chmod(0o755)
                env = {
                    **os.environ,
                    "ISOS_HOME": str(root),
                    "ISOS_CONFIG": str(root / "config/isos.toml"),
                    "ISOS_MODE": "dev",
                }
                result = subprocess.run(
                    [str(root / "isos.sh"), "status"],
                    capture_output=True,
                    text=True,
                    env=env,
                    timeout=5,
                    check=False,
                )
                self.assertEqual(result.returncode, 7, result.stderr)
                self.assertIn("native command ran", result.stdout)
                self.assertEqual(result.stderr, "native error\n")

    def test_launcher_drains_stderr_before_returning_native_status(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "scripts").mkdir()
            shutil.copy2(ROOT / "isos.sh", root / "isos.sh")
            (root / "scripts/log_directory.py").write_text(
                f"print({str(root / 'logs')!r})\n"
            )
            (root / "scripts/jsonl_log.py").write_text(
                "from pathlib import Path\n"
                "import os, sys, time\n"
                "if '--stdin' in sys.argv:\n"
                "    content = sys.stdin.read()\n"
                "    root = Path(os.environ['ISOS_HOME'])\n"
                "    assert (root / 'stderr').read_text() == content\n"
                "    time.sleep(0.3)\n"
                "    (root / 'logged-stderr').write_text(content)\n"
            )
            for mode, relative in (
                ("dev", "target/debug/isos"),
                ("product", "installed/bin/isos"),
            ):
                with self.subTest(mode=mode):
                    binary = root / relative
                    binary.parent.mkdir(parents=True)
                    binary.write_text(
                        '#!/bin/sh\nprintf "command output\\n"\n'
                        'printf "first error line\\nfinal fragment" >&2\nexit 7\n'
                    )
                    binary.chmod(0o755)
                    stdout = root / "stdout"
                    stderr = root / "stderr"
                    with stdout.open("w") as output, stderr.open("w") as errors:
                        result = subprocess.run(
                            [str(root / "isos.sh"), "build"],
                            stdout=output,
                            stderr=errors,
                            text=True,
                            env={
                                **os.environ,
                                "ISOS_MODE": mode,
                                "ISOS_HOME": str(root),
                                "ISOS_INSTALL_ROOT": str(root / "installed"),
                                "CARGO_TARGET_DIR": str(root / "target"),
                            },
                            timeout=5,
                            check=False,
                        )
                    self.assertEqual(result.returncode, 7)
                    self.assertEqual(stdout.read_text(), "command output\n")
                    self.assertEqual(
                        stderr.read_text(), "first error line\nfinal fragment"
                    )
                    self.assertEqual(
                        (root / "logged-stderr").read_text(), stderr.read_text()
                    )
                    (root / "logged-stderr").unlink()

    def test_log_selection_rejects_symlink_receipts_and_latest_as_explicit_directory(
        self,
    ):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            target = root / "receipt.json"
            target.write_text(json.dumps({"directory": str(root / "data/log")}))
            selection = root / "data/isos/state/logging/default/selection.json"
            selection.parent.mkdir(parents=True)
            selection.symlink_to(target)
            with self.assertRaises(ValueError):
                selected_log_directory(root, {})
            latest = root / "latest"
            latest.symlink_to(root / "data/log")
            with self.assertRaises(ValueError):
                selected_log_directory(root, {"ISOS_LOG_DIR": str(latest)})

    def test_workspace_runner_builds_and_selects_owners(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "scripts").mkdir()
            (root / "fake-bin").mkdir()
            (root / "tests").mkdir()
            shutil.copy2(ROOT / "tests/test_rust_workspace.sh", root / "tests")
            log = root / "calls"
            for command in ("cargo", "rustc", "git"):
                fake = root / "fake-bin" / command
                fake.write_text(
                    '#!/bin/sh\nprintf "%s|%s|%s|%s\\n" "$0 $*" "$ISOS_AETHER_BIN_DIR" "$ISOS_EI_BIN_DIR" "$PWD" >> "$CALL_LOG"\n'
                )
                fake.chmod(0o755)
            result = subprocess.run(
                ["bash", str(root / "tests/test_rust_workspace.sh")],
                capture_output=True,
                text=True,
                check=False,
                env={
                    **os.environ,
                    "HOME": str(root / "home"),
                    "PATH": f"{root / 'fake-bin'}:{os.environ['PATH']}",
                    "CALL_LOG": str(log),
                    "CARGO_TARGET_DIR": "custom-target",
                },
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            calls = log.read_text()
            self.assertIn("cargo build --locked --workspace", calls)
            self.assertIn(
                f"cargo test --locked --workspace --all-targets -- --test-threads=1|{root}/custom-target/debug|{root}/ei/bin|{root}",
                calls,
            )


if __name__ == "__main__":
    unittest.main()
