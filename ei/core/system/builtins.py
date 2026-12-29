"""Discover trusted shipped SDK declarations in deterministic order."""

from __future__ import annotations

import copy
import importlib
import pkgutil
import re
from collections.abc import Callable, Iterable, Mapping
from dataclasses import replace
from functools import lru_cache
from types import MappingProxyType, ModuleType
from typing import Any, cast

from ei.lib.node.datatype import DataTypeRegistry, canonical_descriptors
from ei.lib.node.types import Emit, Node, NodeContext, NodeDefinition


def collect(items: Iterable[NodeDefinition]) -> Mapping[str, NodeDefinition]:
  result: dict[str, NodeDefinition] = {}
  payloads = []
  checked_dependencies: set[str] = set()
  owner_operations: set[str] = set()
  for definition in items:
    if not isinstance(definition, NodeDefinition) or not re.fullmatch(
      r"ei\.[a-z0-9_]+\.[a-z0-9_]+\.[a-z0-9_]+@v0\.2", definition.id
    ):
      raise ValueError("invalid built-in node definition")
    if definition.id in result:
      raise ValueError(f"duplicate built-in node: {definition.id}")
    for operation, callback in definition.owner_handlers.items():
      if operation in owner_operations or not callable(callback):
        raise ValueError(f"invalid or duplicate built-in owner handler: {operation}")
      owner_operations.add(operation)
    catalog = definition.catalog()
    for dependency, (code, check) in definition.dependency_checks.items():
      if (
        dependency in checked_dependencies
        or f"owner_dependency_v1:{dependency}" not in catalog.get("capabilities", ())
        or not isinstance(code, str)
        or not code
        or not callable(check)
      ):
        raise ValueError(
          f"invalid or duplicate built-in dependency check: {dependency}"
        )
      checked_dependencies.add(dependency)
    layer, group = definition.placement
    if any(
      catalog.get(key) != value
      for key, value in (
        ("id", definition.id),
        ("core", "ei"),
        ("layer", layer),
        ("group", group),
      )
    ):
      raise ValueError(f"built-in catalog identity mismatch: {definition.id}")
    if definition.graph_error is None and not definition.runtime_factory:
      raise ValueError(f"missing built-in runtime factory: {definition.id}")
    if definition.runtime_factory is not None:
      module, separator, factory = definition.runtime_factory.partition(":")
      if not separator or module != "ei.lib.node.runtime" or factory != "factory":
        raise ValueError(f"invalid built-in runtime factory: {definition.id}")
    declared = {port["name"] for port in catalog["inputs"]}
    if not definition.input_names() <= declared:
      raise ValueError(f"unknown built-in graph input: {definition.id}")
    payloads.extend(definition.data_types)
    result[definition.id] = definition
  canonical = canonical_descriptors()
  identifiers = {value["id"] for value in canonical}
  DataTypeRegistry(
    (value for value in payloads if value["id"] not in identifiers),
    canonical=canonical,
    references=(value for value in payloads if value["id"] in identifiers),
  )
  return MappingProxyType(dict(sorted(result.items())))


def _public_modules(package: ModuleType) -> list[pkgutil.ModuleInfo]:
  return sorted(
    (
      entry
      for entry in pkgutil.iter_modules(package.__path__, package.__name__ + ".")
      if not entry.name.rsplit(".", 1)[-1].startswith("_")
    ),
    key=lambda entry: entry.name,
  )


@lru_cache(maxsize=1)
def definitions() -> Mapping[str, NodeDefinition]:
  from ei.lib.node import module_nodes

  packages = [importlib.import_module("ei.node")]
  # Descend through layers and groups. At node depth, the declaration can be
  # a file or a package initializer. Implementations inside it are private.
  for _ in range(2):
    packages = [
      importlib.import_module(entry.name)
      for package in packages
      for entry in _public_modules(package)
      if entry.ispkg
    ]
  descriptors = []
  for entry in (entry for group in packages for entry in _public_modules(group)):
    module = importlib.import_module(entry.name)
    for spec in module_nodes(module):
      identity = spec.id.removeprefix("ei.").split("@", 1)[0]
      if entry.name != f"ei.node.{identity}":
        raise ValueError(f"built-in node module must match its identity: {spec.id}")
      descriptors.append(spec.definition())
  return collect(descriptors)


def owner_handler(operation: str) -> tuple[str, Callable[..., Any]] | None:
  """Resolve an existing owner operation against trusted shipped declarations."""
  for definition in definitions().values():
    if operation in definition.owner_handlers:
      return definition.id, definition.owner_handlers[operation]
  return None


def create(
  definition: NodeDefinition,
  context: NodeContext,
  emit: Emit,
  *,
  autostart: bool = True,
) -> Node:
  if definition.graph_error is not None or definition.runtime_factory is None:
    raise ValueError(definition.graph_error or "builtin_runtime_unavailable")
  authored = context.instance.get("settings", {})
  settings = definition.validate_settings(authored)
  if settings.get("private_profile") is not None:
    # The runtime must validate original public inputs together with local
    # private values, rather than applying public projection defaults twice.
    settings = dict(authored)
  configured = replace(
    context,
    instance={**context.instance, "node_type": definition.id, "settings": settings},
  )
  module_name, name = definition.runtime_factory.split(":")
  try:
    factory = getattr(importlib.import_module(module_name), name)
    node = factory(configured, emit)
  except (ImportError, AttributeError) as error:
    raise ValueError("builtin_runtime_unavailable") from error
  if not all(
    callable(getattr(node, method, None)) for method in ("input", "ready", "stop")
  ):
    stop = getattr(node, "stop", None)
    if callable(stop):
      stop()
    raise TypeError("built-in factory returned an invalid lifecycle")
  from ei.lib.node.runtime import Runtime

  if isinstance(node, Runtime) and autostart:
    node.start()
  return cast(Node, node)


def claims() -> tuple[list[dict[str, Any]], list[dict[str, Any]]]:
  """Return isolated snapshots of exact routes and deduplicated shared schemas."""
  from ei.lib.contracts import descriptors

  routes = []
  canonical = canonical_descriptors()
  data_types = descriptors("ei") + descriptors("isolated")
  for definition in definitions().values():
    routes.extend(definition.routes)
    data_types.extend(definition.data_types)
  identifiers = {value["id"] for value in canonical}
  registry = DataTypeRegistry(
    (value for value in data_types if value["id"] not in identifiers),
    canonical=canonical,
    references=(value for value in data_types if value["id"] in identifiers),
  )
  selected = {value["id"] for value in data_types}
  return copy.deepcopy(routes), [registry[key] for key in registry if key in selected]
