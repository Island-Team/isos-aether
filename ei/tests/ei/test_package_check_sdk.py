"""Conformance checks for the dependency-free Python checker helper."""

from __future__ import annotations

import io
import json
import subprocess
import sys
import zipfile
from pathlib import Path

import pytest
from ei.lib.node import package_check
from ei.lib.node.package_check import ProtocolError, Reply, Request, serve


def _draft() -> dict[str, object]:
  return {
    "protocol": "isos.package-check@v1",
    "package": {"id": "vendor/camera", "version": "1.0.0"},
    "scope": "draft",
    "services": [],
    "config": {"width": 1000, "frames": [{"camera/path~": None}]},
  }


def test_checker_sdk_accepts_and_rejects_with_the_same_result_framing() -> None:
  source = io.BytesIO(json.dumps(_draft()).encode())
  output = io.BytesIO()

  def check(request: Request) -> Reply:
    assert request.scope == "draft"
    assert request.package.id == "vendor/camera"
    assert request.package.version == "1.0.0"
    assert request.package.uuid is None
    assert request.inputs is None
    assert request.services == ()
    assert request.config["width"] == 1000
    return Reply("error", "Unsupported width", "/frames/0/camera~1path~0")

  serve(source, output, check)
  assert json.loads(output.getvalue()) == {
    "status": "error",
    "message": "Unsupported width",
    "path": "/frames/0/camera~1path~0",
  }

  source.seek(0)
  accepted = io.BytesIO()
  serve(source, accepted, lambda _: Reply("ok", "Accepted"))
  assert json.loads(accepted.getvalue()) == {"status": "ok", "message": "Accepted"}


def test_checker_sdk_decodes_the_exact_v2_identity_and_input() -> None:
  request = _draft() | {
    "protocol": "isos.package-check@v2",
    "package": {
      "id": "vendor/camera",
      "version": "1.0.0",
      "uuid": "16ecf74b-ff53-4eb3-a849-1f49b2ead970",
    },
    "scope": "selection",
    "services": ["camera"],
    "inputs": {"reference": {"path": "/inputs/reference", "sha256": "a" * 64}},
  }

  def check(decoded: Request) -> Reply:
    assert decoded.package.uuid == "16ecf74b-ff53-4eb3-a849-1f49b2ead970"
    assert decoded.services == ("camera",)
    assert decoded.inputs is not None
    assert decoded.inputs["reference"] == package_check.InputFile(
      "/inputs/reference", "a" * 64
    )
    return Reply("ok", "Reference accepted")

  output = io.BytesIO()
  serve(io.BytesIO(json.dumps(request).encode()), output, check)
  assert json.loads(output.getvalue())["status"] == "ok"


@pytest.mark.parametrize(
  "overrides",
  [
    {"services": ["unexpected-in-draft"]},
    {"package": {"id": "vendor/camera", "version": "1.0.0", "uuid": None}},
    {"config": []},
    {"inputs": {}},
    {"protocol": "isos.package-check@v2"},
    {"protocol": "isos.package-check@v2", "inputs": None},
    {
      "protocol": "isos.package-check@v2",
      "inputs": {"file": {"path": "/etc/passwd", "sha256": "a" * 64}},
    },
    {
      "protocol": "isos.package-check@v2",
      "inputs": {"file": {"path": "/inputs/file", "sha256": "A" * 64}},
    },
    {
      "protocol": "isos.package-check@v2",
      "inputs": {},
      "package": {
        "id": "vendor/camera",
        "version": "1.0.0",
        "uuid": "16ecf74b-ff53-4eb3-c849-1f49b2ead970",
      },
    },
  ],
)
def test_checker_sdk_rejects_invalid_fields_before_calling_author_code(
  overrides: dict[str, object],
) -> None:
  source = io.BytesIO(json.dumps(_draft() | overrides).encode())
  output = io.BytesIO()

  def unexpected(_: Request) -> Reply:
    pytest.fail("invalid request reached author code")

  with pytest.raises(ProtocolError):
    serve(source, output, unexpected)
  assert output.getvalue() == b""


@pytest.mark.parametrize(
  "payload",
  [
    b" " * (package_check.MAX_REQUEST + 1),
    b"{}{}",
    b'{"same":1,"same":2}',
    b'{"number":NaN}',
    b'{"number":1e309}',
  ],
)
def test_checker_sdk_requires_one_finite_bounded_json_object(payload: bytes) -> None:
  output = io.BytesIO()
  with pytest.raises(ProtocolError):
    serve(
      io.BytesIO(payload),
      output,
      lambda _: pytest.fail("invalid request reached author code"),
    )
  assert output.getvalue() == b""


@pytest.mark.parametrize(
  "reply",
  [
    Reply("ok", ""),
    Reply("ok", "界" * 683),
    Reply("ok", "newline\n"),
    Reply("ok", "control\u0085"),
    Reply("error", "Missing field", "/missing"),
    Reply("error", "Invalid index", "/frames/00"),
    Reply("error", "Invalid index", "/frames/+0"),
  ],
)
def test_checker_sdk_checks_result_before_writing_stdout(reply: Reply) -> None:
  output = io.BytesIO()
  with pytest.raises(ProtocolError):
    serve(io.BytesIO(json.dumps(_draft()).encode()), output, lambda _: reply)
  assert output.getvalue() == b""


def test_checker_sdk_validates_against_the_submitted_configuration() -> None:
  def mutate(request: Request) -> Reply:
    request.config["added"] = "locally computed"
    return Reply("error", "Invalid", "/added")

  output = io.BytesIO()
  with pytest.raises(ProtocolError):
    serve(io.BytesIO(json.dumps(_draft()).encode()), output, mutate)
  assert output.getvalue() == b""


def test_checker_sdk_runs_from_a_zip_without_ei(tmp_path: Path) -> None:
  archive = tmp_path / "checker.zip"
  with zipfile.ZipFile(archive, "w") as zip_:
    zip_.write(Path(package_check.__file__), "isos_package_check.py")
  script = """\
import sys
sys.path.insert(0, sys.argv[1])
from isos_package_check import Reply, serve_stdio
serve_stdio(lambda request: Reply("ok", request.package.id))
assert "ei" not in sys.modules
"""
  result = subprocess.run(
    [sys.executable, "-I", "-S", "-B", "-c", script, str(archive)],
    input=json.dumps(_draft()).encode(),
    capture_output=True,
    check=True,
  )
  assert json.loads(result.stdout) == {"status": "ok", "message": "vendor/camera"}
