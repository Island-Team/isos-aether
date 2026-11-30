"""Deterministic SDK artifact generation and explicit publication boundaries."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
from typing import Any

import pytest
from ei.lib.clock import SystemClock
from ei.lib.contracts import descriptor
from ei.lib.http import HttpCall
from ei.lib.node import services
from ei.lib.node.__main__ import export_artifacts, inspect_nodes, write_export
from ei.lib.node.types import NodeDefinition
from ei.lib.observability.logging import get_logger


class ExampleCompiled:
  """Compiler result stand-in; runtime construction is deliberately unavailable."""

  def __init__(self, identifier: str = "ei.cognition.example.first@v0.2") -> None:
    self.id = identifier

  def definition(self) -> NodeDefinition:
    return NodeDefinition(self.id, lambda *args: self.catalog(), None, "example")

  def catalog(self) -> dict[str, Any]:
    return {
      "id": self.id,
      "inputs": [],
      "outputs": [],
      "description": "Generated fixture",
    }

  def export(self) -> dict[str, Any]:
    return {
      "schema_version": 1,
      "node_type": self.catalog(),
      "settings_schema": {
        "type": "object",
        "properties": {"enabled": {"type": "boolean", "default": True}},
      },
      "data_types": [
        descriptor("text_message@v0.1"),
        {
          "id": "vendor.counter@v0.2",
          "version": "0.2",
          "purpose": "Counter fixture",
          "codec": "json_v1",
          "media_type": "application/json",
          "max_payload_bytes": 65536,
          "schema": {"type": "object", "properties": {"count": {"type": "integer"}}},
        },
      ],
      "canonical_contracts": ["text_message@v0.1"],
      "runtime": {"inputs": {}, "timers": []},
    }


def test_export_is_deterministic_and_reuses_canonical_contracts(tmp_path: Path):
  first = ExampleCompiled()
  second = ExampleCompiled("ei.cognition.example.second@v0.2")
  files = export_artifacts("selected.module", [second, first])
  assert files == export_artifacts("selected.module", [first, second])
  manifest = json.loads(files["manifest.json"])
  assert [node["id"] for node in manifest["nodes"]] == [first.id, second.id]
  assert "type.text_message@v0.1.schema.json" not in files
  assert "type.vendor.counter@v0.2.schema.json" in files
  assert all(
    node["canonical_contracts"] == ["text_message@v0.1"] for node in manifest["nodes"]
  )
  for name, expected_digest in manifest["files"].items():
    assert hashlib.sha256(files[name]).hexdigest() == expected_digest
  output = tmp_path / "export"
  assert write_export(output, files)
  timestamps = {path.name: path.stat().st_mtime_ns for path in output.iterdir()}
  assert write_export(output, files) is False
  assert timestamps == {path.name: path.stat().st_mtime_ns for path in output.iterdir()}


def test_changed_export_requires_explicit_update_and_keeps_old_files_on_rejection(
  tmp_path: Path,
):
  output = tmp_path / "export"
  files = export_artifacts("selected.module", [ExampleCompiled()])
  write_export(output, files)
  edited = output / "type.vendor.counter@v0.2.schema.json"
  edited.write_text('{"type":"null"}\n')
  before = {path.name: path.read_bytes() for path in output.iterdir()}
  with pytest.raises(ValueError, match="--update"):
    write_export(output, files)
  assert before == {path.name: path.read_bytes() for path in output.iterdir()}
  assert write_export(output, files, update=True)
  assert {path.name: path.read_bytes() for path in output.iterdir()} == files


def test_export_never_overwrites_unmanaged_paths_or_canonical_root(
  tmp_path: Path, monkeypatch
):
  files = export_artifacts("selected.module", [ExampleCompiled()])
  unrelated = tmp_path / "unrelated"
  unrelated.mkdir()
  (unrelated / "notes.txt").write_text("keep")
  with pytest.raises(ValueError, match="SDK-managed"):
    write_export(unrelated, files, update=True)
  assert (unrelated / "notes.txt").read_text() == "keep"
  real = tmp_path / "real"
  real.mkdir()
  link = tmp_path / "symlink"
  link.symlink_to(real, target_is_directory=True)
  with pytest.raises(ValueError, match="symlinks"):
    write_export(link / "output", files)
  from ei.lib.node import __main__ as command

  monkeypatch.setattr(command, "_REPO", tmp_path)
  with pytest.raises(ValueError, match="root contract"):
    write_export(tmp_path / "contract" / "generated", files)
  assert not (tmp_path / "contract").exists()


def test_inspection_rejects_duplicate_or_absent_nodes_without_starting_runtime():
  first = ExampleCompiled()
  assert inspect_nodes("selected.module", [first])["nodes"] == [first.export()]
  with pytest.raises(ValueError, match="duplicate"):
    inspect_nodes("selected.module", [first, first])
  with pytest.raises(ValueError, match="no SDK nodes"):
    inspect_nodes("selected.module", [])


def test_sdk_services_are_the_existing_implementations():
  assert services.HttpCall is HttpCall
  assert services.SystemClock is SystemClock
  assert services.get_logger is get_logger


def test_update_repairs_missing_managed_schema_and_rolls_back_failed_swap(
  tmp_path: Path, monkeypatch
):
  from ei.lib.node import __main__ as command

  output = tmp_path / "export"
  files = export_artifacts("selected.module", [ExampleCompiled()])
  write_export(output, files)
  (output / "type.vendor.counter@v0.2.schema.json").unlink()
  with pytest.raises(ValueError, match="--update"):
    write_export(output, files)
  assert write_export(output, files, update=True)
  before = {path.name: path.read_bytes() for path in output.iterdir()}
  changed = export_artifacts("changed.module", [ExampleCompiled()])
  original_replace = command.os.replace

  def fail_staged(source, target):
    if ".staged-" in Path(source).name:
      raise OSError("simulated swap failure")
    return original_replace(source, target)

  monkeypatch.setattr(command.os, "replace", fail_staged)
  with pytest.raises(OSError, match="simulated swap failure"):
    write_export(output, changed, update=True)
  assert {path.name: path.read_bytes() for path in output.iterdir()} == before


def test_failed_export_rollback_preserves_original_backup(tmp_path: Path, monkeypatch):
  from ei.lib.node import __main__ as command

  output = tmp_path / "export"
  original = export_artifacts("selected.module", [ExampleCompiled()])
  write_export(output, original)
  changed = export_artifacts("changed.module", [ExampleCompiled()])
  original_replace = command.os.replace

  def fail_install_and_rollback(source, target):
    if Path(target) == output:
      raise OSError("simulated filesystem failure")
    return original_replace(source, target)

  monkeypatch.setattr(command.os, "replace", fail_install_and_rollback)
  with pytest.raises(OSError, match="original artifacts retained"):
    write_export(output, changed, update=True)
  backups = list(tmp_path.glob(".export.old-*"))
  assert len(backups) == 1
  assert {path.name: path.read_bytes() for path in backups[0].iterdir()} == original


def test_export_rejects_the_actual_repository_contract_directory():
  output = Path(__file__).resolve().parents[3] / "contract" / "sdk-test-export"
  assert not output.exists()
  with pytest.raises(ValueError, match="root contract"):
    write_export(output, export_artifacts("selected.module", [ExampleCompiled()]))
  assert not output.exists()
