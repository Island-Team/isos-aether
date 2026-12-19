"""Metadata and exact-file loading for EI-owned Python package workers."""

from __future__ import annotations

import ast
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
  version = f"{sys.version_info.major}.{sys.version_info.minor}"
  return {
    "format": PYTHON_WORKER,
    "nodes": [exported],
    "python_version": version,
    "declared_python_versions": declared_python_versions(Path.cwd()),
    "syntax_python_versions": syntax_python_versions(path),
  }


def declared_python_versions(root: Path) -> list[str] | None:
  """Project a PEP 440 requirement onto whole supported CPython minor series."""
  manifest = root / "pyproject.toml"
  if not manifest.is_file():
    return None
  if sys.version_info >= (3, 11):
    import tomllib
  else:
    import tomli as tomllib
  from packaging.specifiers import SpecifierSet
  from packaging.version import InvalidVersion, Version

  with manifest.open("rb") as stream:
    requirement = tomllib.load(stream).get("project", {}).get("requires-python")
  if requirement is None:
    return None
  specifiers = SpecifierSet(requirement)
  if not specifiers.contains(".".join(map(str, sys.version_info[:3]))):
    raise ValueError("selected Python does not meet project.requires-python")
  supported = []
  for minor in range(10, 15):
    version = f"3.{minor}"
    if not all(specifiers.contains(f"{version}.{patch}") for patch in (0, 999999)):
      continue
    # A patch-specific exclusion within a series prevents advertising the
    # entire series. Patch bounds that divide the series are rejected above.
    excludes_patch = False
    for specifier in specifiers:
      if specifier.operator != "!=":
        continue
      try:
        excluded = Version(specifier.version.removesuffix(".*"))
      except InvalidVersion:
        continue
      if excluded.release[:2] == (3, minor):
        excludes_patch = True
        break
    if excludes_patch:
      continue
    supported.append(version)
  if not supported:
    raise ValueError("project.requires-python declares no complete supported Python minor series")
  return supported


def syntax_python_versions(module: Path) -> list[str]:
  """Reject grammar versions we can prove cannot parse this module."""
  source = module.read_bytes()
  supported = []
  for minor in range(10, 15):
    if minor <= sys.version_info.minor:
      try:
        ast.parse(source, feature_version=(3, minor))
      except SyntaxError:
        continue
    supported.append(f"3.{minor}")
  return supported
