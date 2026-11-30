"""Only process wiring and the operator adapter may import operator APIs."""

from __future__ import annotations

import ast
import importlib.util
from pathlib import Path

import ei.core
import ei.core.bridge.operator

CORE_ROOT = Path(ei.core.__file__).parent
OPERATOR_ROOT = CORE_ROOT / "bridge" / "operator"
COMPOSITION_ROOT = CORE_ROOT / "system" / "composition.py"
WIRING_ROOTS = {COMPOSITION_ROOT, CORE_ROOT / "system" / "launch.py"}
OPERATOR_MODULE = "ei.core.bridge.operator"


def _imported_modules(tree: ast.Module, package: str) -> set[str]:
  names: set[str] = set()
  for node in ast.walk(tree):
    if isinstance(node, ast.Import):
      names.update(alias.name for alias in node.names)
    elif isinstance(node, ast.ImportFrom):
      module = node.module or ""
      if node.level:
        module = importlib.util.resolve_name("." * node.level + module, package)
      names.add(module)
      names.update(f"{module}.{alias.name}" for alias in node.names)
  return names


def _imports_operator(names: set[str]) -> bool:
  return any(
    name == OPERATOR_MODULE or name.startswith(OPERATOR_MODULE + ".") for name in names
  )


def test_operator_api_is_the_bridge_adapter() -> None:
  assert (
    ei.core.bridge.operator.NorthboundServer.__module__
    == "ei.core.bridge.operator.northbound"
  )


def test_lower_core_never_imports_operator_api() -> None:
  offenders: list[str] = []
  for path in sorted(CORE_ROOT.rglob("*.py")):
    if path in WIRING_ROOTS or path.is_relative_to(OPERATOR_ROOT):
      continue
    package_parts = path.parent.relative_to(CORE_ROOT.parent).parts
    package = ".".join(("ei", *package_parts))
    tree = ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
    if _imports_operator(_imported_modules(tree, package)):
      offenders.append(str(path.relative_to(CORE_ROOT)))
  assert not offenders, f"lower core modules importing operator API: {offenders}"


def test_composition_root_wires_operator_api() -> None:
  tree = ast.parse(COMPOSITION_ROOT.read_text(encoding="utf-8"))
  assert _imports_operator(_imported_modules(tree, "ei.core.system"))


def test_import_scan_catches_parent_and_relative_operator_imports() -> None:
  for source in (
    "from ei.core.bridge import operator",
    "from . import operator",
    "from .operator import NorthboundServer",
  ):
    assert _imports_operator(_imported_modules(ast.parse(source), "ei.core.bridge"))
