"""The source bootstrap treats dotenv values as literal fallback data."""

from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

from scripts.load_env import shell_exports

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts/load_env.py"


def test_shell_roundtrip_preserves_literals_and_process_values(tmp_path):
    marker = tmp_path / "must-not-run"
    dotenv = tmp_path / ".env"
    literal = f"$(touch {marker}); `touch {marker}`; 'quoted' $HOME \\n"
    dotenv.write_text(
        f'ISOS_DOTENV_LITERAL="{literal}"\n'
        "ISOS_DOTENV_EXISTING=file-value\n"
        "ISOS_DOTENV_EMPTY=file-value\n"
        "NOT-A-SHELL-NAME=ignored\n"
        "日本語=ignored\n"
    )
    environment = {
        **os.environ,
        "ISOS_DOTENV_EXISTING": "process-value",
        "ISOS_DOTENV_EMPTY": "",
    }
    environment.pop("ISOS_DOTENV_LITERAL", None)
    reply = subprocess.run(
        [sys.executable, str(SCRIPT), str(dotenv)],
        text=True,
        capture_output=True,
        check=True,
        env=environment,
    )
    assert reply.stderr == ""
    assert "ISOS_DOTENV_EXISTING" not in reply.stdout
    assert "ISOS_DOTENV_EMPTY" not in reply.stdout
    evaluated = subprocess.run(
        [
            "bash",
            "-c",
            (
                'eval "$1"; printf "%s\\0%s\\0%s\\0" "$ISOS_DOTENV_LITERAL" '
                '"$ISOS_DOTENV_EXISTING" "$ISOS_DOTENV_EMPTY"'
            ),
            "dotenv-test",
            reply.stdout,
        ],
        capture_output=True,
        check=True,
        env=environment,
    )
    assert evaluated.stdout.split(b"\0") == [
        literal.encode(),
        b"process-value",
        b"",
        b"",
    ]
    assert not marker.exists()


def test_shell_exports_preserves_newlines_from_shared_loader(tmp_path, monkeypatch):
    monkeypatch.setenv("ISOS_DOTENV_LINES", "first\nsecond 'quoted'\n")
    monkeypatch.setattr("load_env.load_env_file", lambda path: ["ISOS_DOTENV_LINES"])
    exports = shell_exports(tmp_path / ".env")
    result = subprocess.run(
        ["bash", "-c", 'eval "$1"; printf "%s" "$ISOS_DOTENV_LINES"', "test", exports],
        check=True,
        capture_output=True,
    )
    assert result.stdout == b"first\nsecond 'quoted'\n"


def test_missing_file_is_optional_and_invalid_source_reports_no_values(tmp_path):
    absent = subprocess.run(
        [sys.executable, str(SCRIPT), str(tmp_path / "absent")],
        capture_output=True,
        check=True,
    )
    assert absent.stdout == absent.stderr == b""
    for path in [tmp_path, tmp_path / "invalid.env"]:
        if path != tmp_path:
            path.write_bytes(b"SECRET=must-not-be-printed\xff")
        failed = subprocess.run(
            [sys.executable, str(SCRIPT), str(path)], capture_output=True, check=False
        )
        assert failed.returncode == 1
        assert failed.stdout == b""
        assert failed.stderr == b"could not load the selected .env file\n"
