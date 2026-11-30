"""Runtime shared resources remain pinned after installation and file replacement."""

from __future__ import annotations

import json
from pathlib import Path, PurePosixPath
from typing import Any

import pytest
from ei.lib import contract_integrity as integrity
from ei.lib import contracts as source
from ei.lib.resources import SharedResources


def _fingerprint(value: Any) -> str:
  from scripts.shared_contracts import fingerprint

  return fingerprint(value)


def _snapshot(root: Path, monkeypatch) -> tuple[SharedResources, dict[str, Any]]:
  root.mkdir(parents=True, exist_ok=True)
  schema = {
    "$id": "urn:test:installed",
    "type": "object",
    "properties": {"value": {"type": "integer"}},
  }
  catalog = {"format_version": 1, "catalogs": []}
  manifest = {
    "format_version": 1,
    "catalog_sha256": _fingerprint(catalog),
    "artifacts": [
      {"path": "schema.json", "catalog": "test", "sha256": _fingerprint(schema)}
    ],
    "schemas": [],
  }
  for name, value in [
    ("schema.json", schema),
    ("catalog.json", catalog),
    ("manifest.lock.json", manifest),
  ]:
    (root / name).write_text(json.dumps(value), encoding="utf-8")
  monkeypatch.setattr(integrity, "CONTRACT_DIGEST", _fingerprint(manifest))
  resources = SharedResources(
    (root,),
    {
      PurePosixPath(name): root / name
      for name in ["schema.json", "catalog.json", "manifest.lock.json"]
    },
  )
  return resources, manifest


@pytest.fixture(autouse=True)
def clear_integrity_cache():
  integrity.clear_cache()
  yield
  integrity.clear_cache()


def test_each_load_checks_current_artifact_even_when_manifest_cached(
  tmp_path, monkeypatch
) -> None:
  resources, _ = _snapshot(tmp_path, monkeypatch)
  assert integrity.load_json(resources, "schema.json")["type"] == "object"
  (tmp_path / "schema.json").write_text('{"type":"string"}')
  with pytest.raises(ValueError, match="artifact fingerprint mismatch"):
    integrity.load_json(resources, "schema.json")


def test_different_manifest_rejected_before_loading_schema(
  tmp_path, monkeypatch
) -> None:
  resources, manifest = _snapshot(tmp_path, monkeypatch)
  manifest["catalog_sha256"] = "0" * 64
  (tmp_path / "manifest.lock.json").write_text(json.dumps(manifest))
  with pytest.raises(ValueError, match="manifest fingerprint differs"):
    integrity.load_json(resources, "schema.json")


def test_missing_manifest_and_unlisted_artifact_rejected(tmp_path, monkeypatch) -> None:
  resources, _ = _snapshot(tmp_path, monkeypatch)
  with pytest.raises(ValueError, match="not listed"):
    integrity.load_json(resources, "unlisted.json")
  resources.files.pop(PurePosixPath("manifest.lock.json"))
  with pytest.raises(ValueError, match="require.*manifest.lock.json"):
    integrity.load_json(resources, "schema.json")


@pytest.mark.parametrize(
  "text",
  [
    '{"type":"object","type":"string"}',
    '{"value":NaN}',
    '{"value":Infinity}',
    '{"value":1e9999}',
  ],
)
def test_strict_json_parser_rejects_ambiguous_or_nonfinite_values(
  tmp_path, monkeypatch, text
) -> None:
  resources, _ = _snapshot(tmp_path, monkeypatch)
  (tmp_path / "schema.json").write_text(text)
  with pytest.raises(ValueError, match="duplicate JSON key|non-finite JSON number"):
    integrity.load_json(resources, "schema.json")


def test_manifest_and_document_byte_budgets(tmp_path, monkeypatch) -> None:
  resources, _ = _snapshot(tmp_path, monkeypatch)
  monkeypatch.setattr(integrity, "MAX_MANIFEST_BYTES", 8)
  with pytest.raises(ValueError, match="manifest exceeds byte budget"):
    integrity.load_json(resources, "schema.json")
  monkeypatch.setattr(integrity, "MAX_MANIFEST_BYTES", 1024 * 1024)
  monkeypatch.setattr(integrity, "MAX_CONTRACT_JSON_BYTES", 8)
  with pytest.raises(ValueError, match="JSON exceeds byte budget"):
    integrity.load_json(resources, "schema.json")


def test_catalog_manifest_reads_and_installed_source_adapter(
  tmp_path, monkeypatch
) -> None:
  resources, manifest = _snapshot(tmp_path / "installed/share/contracts", monkeypatch)
  # The same adapter is used by an installed wheel; there is no repository-relative lookup.
  monkeypatch.setattr(source, "_resources", resources)
  assert source.load_json("schema.json")["$id"] == "urn:test:installed"
  assert source.load_json("catalog.json")["format_version"] == 1
  returned = source.load_json("manifest.lock.json")
  returned["artifacts"].clear()
  assert source.load_json("manifest.lock.json") == manifest


@pytest.mark.parametrize(
  "relative",
  [
    "../schema.json",
    "/schema.json",
    "a/../schema.json",
    "a//schema.json",
    "a\\schema.json",
  ],
)
def test_paths_are_logical_and_canonical(tmp_path, monkeypatch, relative) -> None:
  resources, _ = _snapshot(tmp_path, monkeypatch)
  with pytest.raises(ValueError, match="logical contract path"):
    integrity.load_json(resources, relative)
