"""Built-in modules communicate through the SDK and explicit Core APIs."""

import ast
from importlib import import_module
from importlib.util import resolve_name
from pathlib import Path

import ei.lib.node
import ei.node
from ei.core.system.builtins import definitions

NODE_ROOT = Path(ei.node.__file__).parent


def imports(tree: ast.Module, package: str):
  loader_names = {"__import__", "importlib.import_module"}
  for item in ast.walk(tree):
    if isinstance(item, ast.Import):
      for alias in item.names:
        if alias.name == "importlib":
          loader_names.add(f"{alias.asname or alias.name}.import_module")
        yield alias.name
    if isinstance(item, ast.ImportFrom):
      module = resolve_name("." * item.level + (item.module or ""), package)
      for alias in item.names:
        if module == "importlib" and alias.name == "import_module":
          loader_names.add(alias.asname or alias.name)
        yield f"{module}.{alias.name}"
  for call in ast.walk(tree):
    if (
      isinstance(call, ast.Call)
      and call.args
      and ast.unparse(call.func) in loader_names
    ):
      name = call.args[0]
      if isinstance(name, ast.Constant) and isinstance(name.value, str):
        yield resolve_name(name.value, package)


def test_node_implementations_only_use_public_boundaries():
  modules = {}
  owners = {
    "ei.node." + identifier.removeprefix("ei.").split("@")[0]
    for identifier in definitions()
  }
  for path in NODE_ROOT.rglob("*.py"):
    parts = path.relative_to(NODE_ROOT.parent.parent).with_suffix("").parts
    package = ".".join(parts[:-1])
    module = package if parts[-1] == "__init__" else ".".join(parts)
    tree = ast.parse(path.read_text(), filename=str(path))
    modules[module] = set(imports(tree, package))

  errors = []
  for caller, dependencies in modules.items():
    for dependency in dependencies:
      if (
        dependency.startswith("ei.lib.node.")
        and dependency.removeprefix("ei.lib.node.") not in ei.lib.node.__all__
      ):
        errors.append((caller, dependency))
      if dependency == "ei.core" or dependency.startswith("ei.core."):
        parts = dependency.split(".")
        if (
          len(parts) != 5
          or parts[3] != "api"
          or parts[4] not in import_module(".".join(parts[:-1])).__all__
        ):
          errors.append((caller, dependency))
      for owner in owners:
        if (dependency == owner or dependency.startswith(owner + ".")) and not (
          caller == owner or caller.startswith(owner + ".")
        ):
          errors.append((caller, dependency))
  assert owners
  assert not errors, errors


def test_import_scan_resolves_relative_and_dynamic_peer_implementations():
  module = ast.parse("""
from . import peer
from importlib import import_module as load
load("ei.node.layer.group.peer.helper")
""")
  assert set(imports(module, "ei.node.layer.group")) >= {
    "ei.node.layer.group.peer",
    "ei.node.layer.group.peer.helper",
  }
