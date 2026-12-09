"""Metadata and exact-file loading for EI-owned Python package workers."""

from __future__ import annotations

import importlib.util
import re
import sys
from pathlib import Path

from ei.lib.node.definition import CompiledNode, module_nodes
from ei.lib.node.worker import validate_worker_node

PYTHON_WORKER = "ei-python-worker-v1"
_MODULE = re.compile(r"[A-Za-z_][A-Za-z0-9_]{0,127}\Z")


def package_node(path: Path) -> CompiledNode:
  """Load one trusted package file without adding its directory to sys.path."""
  if path.suffix != ".py" or not _MODULE.fullmatch(path.stem):
    raise ValueError("Python worker entrypoint must be a Python module file")
  name = path.stem
  if name in sys.modules:
    raise ValueError(f"Python worker module name collides with loaded module {name}")
  spec = importlib.util.spec_from_file_location(name, path)
  if spec is None or spec.loader is None:
    raise ValueError("Python worker module cannot be loaded")
  module = importlib.util.module_from_spec(spec)
  sys.modules[name] = module
  try:
    # The verified source file owns the worker. Never substitute a cached .pyc.
    exec(compile(path.read_bytes(), str(path), "exec"), vars(module))  # noqa: S102
    nodes = module_nodes(module)
    if len(nodes) != 1:
      raise ValueError("Python package module must define exactly one SDK node")
    node = nodes[0]
    validate_worker_node(node)
    if node.catalog().get("capabilities") != ["publication_router_v1"]:
      raise ValueError("Python package worker requires direct EI-local ports")
    return node
  except BaseException:
    del sys.modules[name]
    raise


def package_inventory(path: Path) -> dict[str, object]:
  """Project a compatible SDK declaration onto the synchronous worker contract."""
  exported = package_node(path).export()
  catalog = exported["node_type"]
  catalog["capabilities"] = []
  catalog["settings"] = [
    field for field in catalog.pop("settings_fields") if field["name"] != "execution"
  ]
  catalog["implementation"]["lifecycle_adapter"] = PYTHON_WORKER
  canonical = set(exported["canonical_contracts"])
  exported["data_types"] = [
    item for item in exported["data_types"] if item["id"] not in canonical
  ]
  return {"format": PYTHON_WORKER, "nodes": [exported]}
