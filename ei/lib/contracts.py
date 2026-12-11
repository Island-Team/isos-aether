"""Read and validate root shared contracts without defining domain payload types.

Resources are pinned to the compiled manifest. Canonical payload descriptors may
resolve declared local schema references only; this reader performs no network I/O.
"""

from __future__ import annotations

import copy
import json
from collections.abc import Mapping
from dataclasses import dataclass
from functools import lru_cache
from pathlib import PurePosixPath
from typing import Any

from jsonschema import Draft202012Validator
from jsonschema.exceptions import SchemaError
from referencing import Registry, Resource
from referencing.exceptions import CannotDetermineSpecification

from ei.lib import contract_integrity as integrity
from ei.lib.layout import Layout
from ei.lib.resources import SharedResources, configured_resources

_resources: SharedResources | None = None


def configure(resources: SharedResources) -> None:
  """Select the collision-checked logical resource tree for this process."""
  global _resources
  _resources = resources
  integrity.clear_cache()
  schema_documents.cache_clear()
  schema_registry.cache_clear()


def resources() -> SharedResources:
  """Return configured resources, lazily loading the default product config."""
  global _resources
  if _resources is None:
    _resources = configured_resources(Layout.resolve())
  return _resources


def load_json(relative: str | PurePosixPath) -> dict[str, Any]:
  """Load one JSON object by its logical shared-resource path."""
  value = integrity.load_json(resources(), relative)
  if not isinstance(value, dict):
    raise TypeError(f"shared contract must contain a JSON object: {relative}")
  return value


@lru_cache(maxsize=1)
def schema_documents() -> tuple[dict[str, Any], ...]:
  """Load every JSON Schema contributed below contracts and primitives."""
  documents: list[dict[str, Any]] = []
  identifiers: dict[str, PurePosixPath] = {}
  for prefix in (
    PurePosixPath("schemas/actions"),
    PurePosixPath("schemas/body"),
    PurePosixPath("schemas/world"),
  ):
    for relative, _source in resources().under(prefix):
      if relative.suffix != ".json":
        continue
      document = load_json(relative)
      identifier = document.get("$id")
      if not isinstance(identifier, str) or not identifier:
        raise ValueError(f"shared JSON Schema has no $id: {relative}")
      previous = identifiers.get(identifier)
      if previous is not None:
        raise ValueError(
          f"duplicate shared JSON Schema $id {identifier!r}: {previous} and {relative}"
        )
      identifiers[identifier] = relative
      try:
        Draft202012Validator.check_schema(document)
      except SchemaError as exc:
        raise ValueError(
          f"invalid shared JSON Schema {relative}: {exc.message}"
        ) from exc
      documents.append(document)
  return tuple(documents)


@lru_cache(maxsize=1)
def schema_registry() -> Registry:
  """Build the reference registry for every configured JSON Schema $id."""
  try:
    return Registry().with_resources(
      (document["$id"], Resource.from_contents(document))
      for document in schema_documents()
    )
  except CannotDetermineSpecification as exc:
    raise ValueError(f"invalid configured JSON Schema: {exc}") from exc


MANIFEST = "foundation/schemas/node/payloads.json"
MAX_DEPTH = 64
GROUPS = frozenset(
  {"registry", "pool", "inference", "ei", "isolated", "model", "stage"}
)


def relative_path(base: str, reference: str) -> str:
  if (
    not reference
    or reference.startswith("/")
    or any(char in reference for char in ":\\#")
  ):
    raise ValueError(f"invalid local contract reference: {reference}")
  parts = list(PurePosixPath(base).parent.parts)
  for part in reference.split("/"):
    if part in {"", "."}:
      raise ValueError(f"noncanonical contract reference: {reference}")
    if part == "..":
      if not parts:
        raise ValueError("contract reference escapes root")
      parts.pop()
    else:
      parts.append(part)
  path = "/".join(parts)
  if not path.startswith("foundation/schemas/") or not path.endswith(".json"):
    raise ValueError(f"contract reference outside schema tree: {reference}")
  return path


def _pointer(root: Any, fragment: str) -> Any:
  if not fragment:
    return root
  if not fragment.startswith("/"):
    raise ValueError("only JSON pointer schema fragments are supported")
  value = root
  try:
    for token in fragment[1:].split("/"):
      if any(
        char == "~" and (index + 1 == len(token) or token[index + 1] not in "01")
        for index, char in enumerate(token)
      ):
        raise ValueError("invalid JSON pointer escape")
      token = token.replace("~1", "/").replace("~0", "~")
      if isinstance(value, list) and (
        not token.isascii()
        or not token.isdigit()
        or (len(token) > 1 and token.startswith("0"))
      ):
        raise ValueError("invalid JSON pointer array index")
      value = value[int(token)] if isinstance(value, list) else value[token]
  except (KeyError, IndexError, TypeError, ValueError) as exc:
    raise ValueError(f"unresolved schema fragment: {fragment}") from exc
  return value


MAX_EXPANDED_NODES = 100_000
MAX_EXPANDED_BYTES = 4 * 1024 * 1024
_SCHEMA_VALUES = frozenset(
  {
    "additionalProperties",
    "unevaluatedProperties",
    "propertyNames",
    "contains",
    "if",
    "then",
    "else",
    "not",
    "items",
    "additionalItems",
    "unevaluatedItems",
    "contentSchema",
  }
)
_SCHEMA_MAPS = frozenset(
  {"properties", "patternProperties", "dependentSchemas", "$defs", "definitions"}
)
_SCHEMA_ARRAYS = frozenset({"allOf", "anyOf", "oneOf", "prefixItems"})


@dataclass
class _Budget:
  nodes: int = 0
  size: int = 0

  def charge(self, *, nodes: int = 0, size: int = 0) -> None:
    self.nodes += nodes
    self.size += size
    if self.nodes > MAX_EXPANDED_NODES or self.size > MAX_EXPANDED_BYTES:
      raise ValueError("payload schema expansion budget exceeded")


def _scalar(value: Any, budget: _Budget) -> Any:
  # Charge a lower bound before encoding a possibly large string, then charge
  # JSON escaping/UTF-8 overhead. No expanded DAG is serialized after allocation.
  baseline = len(value) if isinstance(value, str) else 0
  budget.charge(size=baseline)
  encoded = json.dumps(
    value, ensure_ascii=False, allow_nan=False, separators=(",", ":")
  ).encode()
  budget.charge(size=len(encoded) - baseline)
  return value


def _key(value: str, budget: _Budget) -> None:
  _scalar(value, budget)
  budget.charge(size=1)


def _copy_data(value: Any, budget: _Budget, depth: int) -> Any:
  if depth > MAX_DEPTH:
    raise ValueError("payload schema reference depth exceeded")
  budget.charge(nodes=1)
  if isinstance(value, dict):
    budget.charge(size=2 + max(0, len(value) - 1))
    result = {}
    for key, item in value.items():
      _key(key, budget)
      result[key] = _copy_data(item, budget, depth + 1)
    return result
  if isinstance(value, list):
    budget.charge(size=2 + max(0, len(value) - 1))
    return [_copy_data(item, budget, depth + 1) for item in value]
  return _scalar(value, budget)


def _expand(
  value: Any,
  path: str,
  root: Any,
  documents: Mapping[str, dict[str, Any]],
  preserve_local: bool,
  stack: tuple[str, ...] = (),
  depth: int = 0,
  budget: _Budget | None = None,
) -> Any:
  if budget is None:
    budget = _Budget()
  if depth > MAX_DEPTH:
    raise ValueError("payload schema reference depth exceeded")
  if not isinstance(value, (dict, bool)):
    raise TypeError("schema reference target must be an object or boolean")
  budget.charge(nodes=1)
  if isinstance(value, bool):
    return _scalar(value, budget)
  if "$dynamicRef" in value or "$recursiveRef" in value:
    raise ValueError("dynamic and recursive schema references are unsupported")
  if "$ref" in value:
    reference = value["$ref"]
    if not isinstance(reference, str):
      raise TypeError("schema reference must be a string")
    if preserve_local and reference.startswith("#"):
      target = _pointer(root, reference[1:])
      if not isinstance(target, (dict, bool)):
        raise TypeError("schema reference target must be an object or boolean")
    else:
      if len(value) != 1:
        raise ValueError("schema reference siblings are unsupported")
      file, _, fragment = reference.partition("#")
      target_path = relative_path(path, file) if file else path
      if file:
        if target_path not in documents:
          raise ValueError(f"undeclared payload schema source: {target_path}")
        target_root = documents[target_path]
      else:
        target_root = root
      target = _pointer(target_root, fragment)
      key = f"{target_path}#{fragment}"
      if key in stack:
        raise ValueError(f"cyclic payload schema reference: {key}")
      return _expand(
        target,
        target_path,
        target_root,
        documents,
        preserve_local,
        (*stack, key),
        depth + 1,
        budget,
      )
  keys = [
    key
    for key in value
    if key not in {"$id", "$schema"} and (preserve_local or key != "$defs")
  ]
  budget.charge(size=2 + max(0, len(keys) - 1))
  result = {}
  for key in keys:
    _key(key, budget)
    item = value[key]
    if key in _SCHEMA_VALUES:
      result[key] = _expand(
        item, path, root, documents, preserve_local, stack, depth + 1, budget
      )
    elif key in _SCHEMA_MAPS:
      if not isinstance(item, dict):
        raise TypeError("schema map must be an object")
      budget.charge(nodes=1, size=2 + max(0, len(item) - 1))
      mapped = {}
      for name, subschema in item.items():
        _key(name, budget)
        mapped[name] = _expand(
          subschema, path, root, documents, preserve_local, stack, depth + 1, budget
        )
      result[key] = mapped
    elif key in _SCHEMA_ARRAYS:
      if not isinstance(item, list):
        raise TypeError("schema alternatives must be an array")
      budget.charge(nodes=1, size=2 + max(0, len(item) - 1))
      result[key] = [
        _expand(
          subschema, path, root, documents, preserve_local, stack, depth + 1, budget
        )
        for subschema in item
      ]
    elif key == "dependencies" and isinstance(item, dict):
      budget.charge(nodes=1, size=2 + max(0, len(item) - 1))
      mapped = {}
      for name, dependency in item.items():
        _key(name, budget)
        mapped[name] = (
          _copy_data(dependency, budget, depth + 1)
          if isinstance(dependency, list)
          else _expand(
            dependency, path, root, documents, preserve_local, stack, depth + 1, budget
          )
        )
      result[key] = mapped
    else:
      result[key] = _copy_data(item, budget, depth + 1)
  return result


def source_paths(manifest: dict[str, Any]) -> list[str]:
  if not isinstance(manifest.get("sources"), list):
    raise TypeError("payload catalog sources must be an array")
  paths = []
  for source in manifest["sources"]:
    if not isinstance(source, str):
      raise TypeError("invalid source path")
    path = relative_path(MANIFEST, source)
    if path in paths:
      raise ValueError(f"duplicate payload schema source: {path}")
    paths.append(path)
  return paths


def resolve_catalog(
  manifest: dict[str, Any], documents: Mapping[str, dict[str, Any]]
) -> list[dict[str, Any]]:
  """Validate global identities and materialize isolated descriptor snapshots."""
  if (
    type(manifest.get("format_version")) is not int
    or manifest.get("format_version") != 1
    or manifest.get("$id") != "egia.contracts.node.payload_catalog.v1"
  ):
    raise ValueError("unsupported node payload catalog identity or version")
  paths = source_paths(manifest)
  schema_ids = set()
  for path in paths:
    document = documents.get(path)
    if not isinstance(document, dict):
      raise TypeError(f"missing payload schema source: {path}")
    identifier = document.get("$id")
    if not isinstance(identifier, str) or not identifier:
      raise ValueError(f"payload schema has no identity: {path}")
    if identifier in schema_ids:
      raise ValueError(f"duplicate payload schema identity: {identifier}")
    schema_ids.add(identifier)
  if len(documents) != len(paths):
    raise ValueError("unexpected payload schema documents")
  if not isinstance(manifest.get("payloads"), list):
    raise TypeError("payload definitions must be an array")
  seen = set()
  result = []
  budget = _Budget()
  for entry in manifest["payloads"]:
    if not isinstance(entry, dict):
      raise TypeError("payload entry must be an object")
    group, owner = entry.get("group"), entry.get("owner")
    descriptor = entry.get("descriptor", {})
    if not isinstance(descriptor, dict):
      raise TypeError("payload descriptor must be an object")
    identifier = descriptor.get("id")
    if not isinstance(identifier, str) or "@v" not in identifier:
      raise ValueError("payload identity must be versioned")
    name, version = identifier.split("@v", 1)
    if (
      not name
      or any(
        not (char.isascii() and (char.islower() or char.isdigit() or char in "_."))
        for char in name
      )
      or version not in {"0.1", "0.2"}
      or owner not in {"isos", "ei", "eos"}
      or group not in GROUPS
    ):
      raise ValueError(f"invalid payload namespace or version: {identifier}")
    if (
      (group == "stage") != identifier.startswith("ei.stage.")
      or (group == "inference") != identifier.startswith("inference_")
      or (group in {"ei", "isolated", "model", "stage"} and owner != "ei")
      or (group in {"pool", "inference"} and owner != "eos")
    ):
      raise ValueError(f"payload namespace ownership mismatch: {identifier}")
    if identifier in seen:
      raise ValueError(f"duplicate or conflicting payload definition: {identifier}")
    seen.add(identifier)
    bound = descriptor.get("max_payload_bytes")
    if group != "stage" and (
      descriptor.get("version") != version
      or descriptor.get("codec") != "json_v1"
      or descriptor.get("media_type") != "application/json"
      or type(bound) is not int
      or bound <= 0
    ):
      raise ValueError(f"invalid payload descriptor: {identifier}")
    preserve = entry.get("preserve_local_refs")
    if not isinstance(preserve, bool):
      raise TypeError("reference mode missing")
    schema = descriptor.get("schema")
    if not isinstance(schema, dict):
      raise TypeError(f"payload schema must be an object: {identifier}")
    schema_ref = schema.get("$ref")
    if not isinstance(schema_ref, str):
      raise TypeError(f"payload schema reference missing: {identifier}")
    schema_path = relative_path(MANIFEST, schema_ref)
    if documents.get(schema_path, {}).get(
      "$id"
    ) != "egia.contracts.node." + identifier.replace("@v", ".v"):
      raise ValueError(f"payload schema identity mismatch: {identifier}")
    entry = copy.deepcopy(entry)
    entry["descriptor"]["schema"] = _expand(
      descriptor["schema"], MANIFEST, manifest, documents, preserve, budget=budget
    )
    result.append(entry)
  return result


def descriptors(group: str) -> list[dict[str, Any]]:
  """Load one consumer group from the configured collision-checked resource roots."""
  if group not in GROUPS:
    raise ValueError(f"unknown canonical payload group: {group}")
  manifest = load_json(MANIFEST)
  documents = {path: load_json(path) for path in source_paths(manifest)}
  return [
    entry["descriptor"]
    for entry in resolve_catalog(manifest, documents)
    if entry["group"] == group
  ]


def descriptor(identifier: str) -> dict[str, Any]:
  manifest = load_json(MANIFEST)
  documents = {path: load_json(path) for path in source_paths(manifest)}
  for entry in resolve_catalog(manifest, documents):
    if entry["descriptor"]["id"] == identifier:
      return entry["descriptor"]
  raise ValueError(f"unknown canonical payload identity: {identifier}")
