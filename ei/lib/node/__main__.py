"""Inspect or explicitly export trusted node modules without starting runtimes."""

from __future__ import annotations

import argparse
import hashlib
import importlib
import json
import os
import re
import shutil
import tempfile
from collections.abc import Iterable
from pathlib import Path
from typing import Any, Protocol

from ei.lib.node.datatype import DataTypeRegistry, canonical_descriptors
from ei.lib.node.types import NodeDefinition

_EXPORT_FORMAT = "ei.sdk.export@v1"
_REPO = Path(__file__).resolve().parents[3]
_NAME = re.compile(r"[A-Za-z0-9_@.-]+\Z")


class _Exportable(Protocol):
  def definition(self) -> NodeDefinition: ...
  def catalog(self) -> dict[str, Any]: ...
  def export(self) -> dict[str, Any]: ...


def _json(value: Any) -> bytes:
  return (
    json.dumps(value, sort_keys=True, indent=2, ensure_ascii=False, allow_nan=False)
    + "\n"
  ).encode()


def _name(value: str) -> str:
  if not _NAME.fullmatch(value) or value in {".", ".."}:
    raise ValueError(f"unsupported export identifier: {value!r}")
  return value


def inspect_nodes(module: str, nodes: Iterable[_Exportable]) -> dict[str, Any]:
  """Produce metadata only; construction/start hooks are never called here."""
  ordered = sorted(nodes, key=lambda item: item.definition().id)
  ids = [item.definition().id for item in ordered]
  if len(set(ids)) != len(ids):
    raise ValueError("duplicate node identities in module")
  if not ordered:
    raise ValueError("selected module contains no SDK nodes")
  exported = [item.export() for item in ordered]
  DataTypeRegistry(
    (
      descriptor
      for item in exported
      for descriptor in item["data_types"]
      if descriptor["id"] not in item["canonical_contracts"]
    ),
    canonical=canonical_descriptors(),
    references=(
      descriptor
      for item in exported
      for descriptor in item["data_types"]
      if descriptor["id"] in item["canonical_contracts"]
    ),
  )
  return {
    "schema_version": 1,
    "module": module,
    "nodes": exported,
  }


def export_artifacts(module: str, nodes: Iterable[_Exportable]) -> dict[str, bytes]:
  """Build deterministic review artifacts; canonical contracts remain references."""
  ordered = sorted(nodes, key=lambda item: item.definition().id)
  document = inspect_nodes(module, ordered)
  files: dict[str, bytes] = {}
  entries = []
  for compiled, exported in zip(ordered, document["nodes"], strict=True):
    identifier = _name(compiled.definition().id)
    catalog = f"{identifier}.catalog.json"
    config = f"{identifier}.node.json"
    settings = f"{identifier}.settings.schema.json"
    files[catalog] = _json(exported["node_type"])
    files[config] = _json(exported)
    files[settings] = _json(exported["settings_schema"])
    canonical = sorted(set(exported["canonical_contracts"]))
    schemas = {}
    for descriptor in exported["data_types"]:
      type_id = descriptor["id"]
      if type_id in canonical:
        continue
      schema_name = f"type.{_name(type_id)}.schema.json"
      content = _json(descriptor["schema"])
      if schema_name in files and files[schema_name] != content:
        raise ValueError(f"conflicting schemas for {type_id}")
      files[schema_name] = content
      schemas[type_id] = schema_name
    entries.append(
      {
        "id": identifier,
        "catalog": catalog,
        "config": config,
        "settings_schema": settings,
        "schemas": schemas,
        "canonical_contracts": canonical,
      }
    )
  manifest = {
    "format": _EXPORT_FORMAT,
    "schema_version": 1,
    "module": module,
    "nodes": entries,
    "files": {
      name: hashlib.sha256(content).hexdigest()
      for name, content in sorted(files.items())
    },
  }
  files["manifest.json"] = _json(manifest)
  return files


def _checked_output(output: Path) -> Path:
  absolute = Path(os.path.abspath(output))
  for component in [absolute, *absolute.parents]:
    if component.is_symlink():
      raise ValueError("export output and its parents must not be symlinks")
  resolved = absolute.resolve()
  if resolved.is_relative_to((_REPO / "contract").resolve()):
    raise ValueError("SDK exports cannot write into root contract/")
  if resolved.exists() and not resolved.is_dir():
    raise ValueError("export output must be a directory")
  return resolved


def _existing_files(output: Path) -> dict[str, bytes]:
  existing: dict[str, bytes] = {}
  for entry in output.iterdir():
    if entry.is_symlink() or not entry.is_file():
      raise ValueError("export directory contains unmanaged entries")
    existing[entry.name] = entry.read_bytes()
  try:
    manifest = json.loads(existing["manifest.json"])
    if manifest["format"] != _EXPORT_FORMAT or manifest["schema_version"] != 1:
      raise ValueError("not an SDK export manifest")
    declared = manifest["files"]
    if not isinstance(declared, dict) or any(
      not _NAME.fullmatch(name) for name in declared
    ):
      raise ValueError("invalid export file inventory")
    if not set(existing) <= {*declared, "manifest.json"}:
      raise ValueError("export directory contains unmanaged files")
  except (KeyError, TypeError, json.JSONDecodeError) as exc:
    raise ValueError("existing directory is not an SDK-managed export") from exc
  return existing


def write_export(
  output: Path, files: dict[str, bytes], *, update: bool = False
) -> bool:
  """Return whether files changed; replace only a complete SDK-owned directory."""
  output = _checked_output(output)
  existing = _existing_files(output) if output.exists() else None
  if existing == files:
    return False
  if existing is not None and not update:
    raise ValueError("existing export differs; review it and pass --update to replace")
  output.parent.mkdir(parents=True, exist_ok=True)
  staged = Path(tempfile.mkdtemp(prefix=f".{output.name}.staged-", dir=output.parent))
  backup = None
  committed = False
  try:
    for name, content in files.items():
      if not _NAME.fullmatch(name):
        raise ValueError("invalid generated filename")
      (staged / name).write_bytes(content)
    if existing is not None:
      # Recheck after staging so a concurrent edit is not silently discarded.
      if _existing_files(output) != existing:
        raise ValueError("export changed while staging; retry after reviewing it")
      backup = Path(tempfile.mkdtemp(prefix=f".{output.name}.old-", dir=output.parent))
      backup.rmdir()
      os.replace(output, backup)
    try:
      os.replace(staged, output)
      committed = True
    except BaseException:
      if backup is not None:
        try:
          os.replace(backup, output)
        except OSError as rollback_error:
          raise OSError(
            f"export rollback failed; original artifacts retained at {backup}"
          ) from rollback_error
        backup = None
      raise
  finally:
    if staged.exists():
      shutil.rmtree(staged)
    # A failed rollback leaves the recoverable original backup on disk.
    if backup is not None and committed:
      shutil.rmtree(backup)
  return True


def main() -> None:
  parser = argparse.ArgumentParser(description=__doc__)
  commands = parser.add_subparsers(dest="operation", required=True)
  inspect = commands.add_parser(
    "inspect", help="print deterministic metadata without starting nodes"
  )
  inspect.add_argument("module", help="explicit trusted Python module to import")
  export = commands.add_parser("export", help="generate reviewable local artifacts")
  export.add_argument("module", help="explicit trusted Python module to import")
  export.add_argument("--output", type=Path, required=True)
  export.add_argument(
    "--update", action="store_true", help="replace a changed SDK-managed export"
  )
  worker = commands.add_parser(
    "worker", help="serve a direct synchronous node over external-node v1"
  )
  worker.add_argument("module", help="explicit trusted Python module to import")
  worker.add_argument("--node", required=True, help="exact decorated node type ID")
  package_inspect = commands.add_parser(
    "package-inspect", help="export one exact Python package worker file"
  )
  package_inspect.add_argument("path", type=Path)
  package_inspect.add_argument("--contracts", type=Path)
  package_worker = commands.add_parser(
    "package-worker", help="serve one exact Python package worker file"
  )
  package_worker.add_argument("path", type=Path)
  package_worker.add_argument("--node", required=True)
  package_worker.add_argument("--contracts", type=Path)
  args = parser.parse_args()
  try:
    if args.operation == "package-inspect":
      from ei.lib.node.package import package_inventory
      from ei.lib.node.package_types import package_types

      with package_types(args.contracts):
        print(_json(package_inventory(args.path)).decode(), end="")
      return
    if args.operation == "package-worker":
      from ei.lib.node.package import package_node
      from ei.lib.node.package_types import package_types
      from ei.lib.node.worker import serve

      with package_types(args.contracts):
        compiled = package_node(args.path)
        if compiled.id != args.node:
          raise ValueError("Python package worker node identity changed")
        serve(compiled)
      return

    from ei.lib.node import module_nodes

    # Importing selected Python is code execution, not a sandbox. The SDK does
    # not search arbitrary source files or instantiate discovered runtimes.
    selected = importlib.import_module(args.module)
    nodes = module_nodes(selected)
    if args.operation == "worker":
      from ei.lib.node.worker import serve

      selected_nodes = [item for item in nodes if item.id == args.node]
      if len(selected_nodes) != 1:
        raise ValueError("selected module does not define the requested node type")
      serve(selected_nodes[0])
    elif args.operation == "inspect":
      print(_json(inspect_nodes(selected.__name__, nodes)).decode(), end="")
    else:
      files = export_artifacts(selected.__name__, nodes)
      changed = write_export(args.output, files, update=args.update)
      print(
        json.dumps(
          {
            "changed": changed,
            "output": str(args.output.resolve()),
            "files": len(files),
          },
          sort_keys=True,
        )
      )
  except (ImportError, ValueError, OSError) as exc:
    parser.exit(2, f"ei.lib.node: {exc}\n")


if __name__ == "__main__":
  main()
