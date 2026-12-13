"""Both owner runtimes consume the same strict transport golden corpus."""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

import pytest
from isos_foundation.transport import session
from isos_foundation.transport._contract import CONTRACT_DIGEST

ROOT = Path(__file__).resolve().parents[3]


@pytest.mark.parametrize(
  "filename,valid", [("valid.json", True), ("invalid.json", False)]
)
def test_shared_golden_messages(filename: str, valid: bool) -> None:
  cases = json.loads(
    (ROOT / "contract/foundation/transport/fixtures" / filename)
    .read_text()
    .replace("$CONTRACT_DIGEST", CONTRACT_DIGEST)
  )
  for case in cases:
    if valid:
      session.validate(case["schema"], case["message"])
    else:
      with pytest.raises(ValueError, match="transport"):
        session.validate(case["schema"], case["message"])


def test_generated_consumers_current() -> None:
  subprocess.run(
    [sys.executable, str(ROOT / "scripts/generate_transport_contracts.py"), "--check"],
    cwd=ROOT,
    check=True,
  )


def test_embedded_schemas_without_checkout(tmp_path: Path) -> None:
  # Exercise the package exactly as installed, without copying root contract resources.
  import shutil

  shutil.copytree(
    ROOT / "crates/island-foundation/python/isos_foundation",
    tmp_path / "isos_foundation",
    ignore=shutil.ignore_patterns("_native", "__pycache__"),
  )
  subprocess.run(
    [
      sys.executable,
      "-c",
      "from isos_foundation.transport.session import hello, validate; validate('hello', hello('ei','eos','run_1','a'*64))",
    ],
    cwd=tmp_path,
    env={**os.environ, "PYTHONPATH": str(tmp_path)},
    check=True,
  )


@pytest.mark.parametrize(
  "filename,valid", [("frame_valid.json", True), ("frame_invalid.json", False)]
)
def test_shared_frame_golden_corpus(filename: str, valid: bool) -> None:
  import socket

  from isos_foundation.transport import recv_frame

  cases = json.loads(
    (ROOT / "contract/foundation/transport/fixtures" / filename).read_text()
  )
  for case in cases:
    sender, receiver = socket.socketpair()
    try:
      sender.sendall(bytes.fromhex(case["wire_hex"]))
      sender.shutdown(socket.SHUT_WR)
      if valid:
        recv_frame(receiver).close()
      else:
        with pytest.raises((ValueError, EOFError, OSError)):
          recv_frame(receiver)
    finally:
      sender.close()
      receiver.close()


def _locked_root(root: Path, *, payload_version: int = 1) -> None:
  """A complete small catalogue proves the global identity covers non-transport data."""
  from scripts.check_contract_catalog import validate as classify
  from scripts.shared_contracts import build_lock

  root.mkdir(parents=True)
  (root / "payload.json").write_text(
    json.dumps(
      {
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": f"urn:test:payload:{payload_version}",
        "type": "integer",
        "maximum": payload_version,
      }
    )
  )
  (root / "transport.json").write_text('{"framing_version":1}')
  catalog = {"format_version": 1, "catalogs": []}
  for identifier, kind, path in [
    ("payload", "json-schema", "payload.json"),
    ("transport", "transport-contract", "transport.json"),
    ("lock", "contract-manifest", "manifest.lock.json"),
  ]:
    catalog["catalogs"].append(
      {
        "id": identifier,
        "kind": kind,
        "owner": "isos",
        "consumers": ["ei", "eos"],
        "domains": ["test"],
        "paths": [path],
        "purpose": "Test complete canonical roots.",
        "origin": "authored",
      }
    )
  (root / "catalog.json").write_text(json.dumps(catalog))
  lock = build_lock(root, classify(root), catalog["catalogs"])
  (root / "manifest.lock.json").write_text(json.dumps(lock))


def test_global_digest_requires_current_lock(tmp_path: Path) -> None:
  from scripts.generate_transport_contracts import manifest_digest

  root = tmp_path / "contract"
  with pytest.raises(ValueError, match="missing.*manifest.lock.json"):
    manifest_digest(root)
  _locked_root(root)
  manifest_digest(root)
  (root / "transport.json").write_text('{"framing_version":2}')
  with pytest.raises(ValueError, match="stale"):
    manifest_digest(root)


def test_payload_drift_changes_global_handshake_fingerprint(
  tmp_path: Path, monkeypatch
) -> None:
  from scripts.generate_transport_contracts import manifest_digest

  left, right = tmp_path / "left", tmp_path / "right"
  _locked_root(left, payload_version=1)
  _locked_root(right, payload_version=2)
  assert (left / "transport.json").read_bytes() == (
    right / "transport.json"
  ).read_bytes()
  before, after = manifest_digest(left), manifest_digest(right)
  assert before != after
  monkeypatch.setattr(session, "CONTRACT_DIGEST", before)
  message = session.hello("ei", "eos", "run_1", "a" * 64)
  session.validate("hello", message)
  message["contract_digest"] = after
  with pytest.raises(ValueError, match="digest mismatch"):
    session.validate("hello", message)
