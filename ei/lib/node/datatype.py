"""SDK datatype identity, validation and immutable catalog composition.

Registry contributions are descriptors, not routes or runtime capabilities.
Canonical inventory comes from the configured shared contract resource tree.
"""

from __future__ import annotations

import copy
import json
import re
from collections.abc import Iterable, Iterator, Mapping
from functools import lru_cache
from typing import Any

from jsonschema import Draft202012Validator
from jsonschema.validators import validator_for
from referencing import Registry, Resource
from referencing.exceptions import Unresolvable
from referencing.jsonschema import DRAFT202012, UnknownDialect, specification_with

_NAME = re.compile(r"[A-Za-z0-9_-]+(?:\.[A-Za-z0-9_-]+)*\Z")
_VERSION = re.compile(r"[0-9]+\.[0-9]+\Z")
_CANONICAL_VERSION = re.compile(r"[0-9]+(?:\.[0-9]+)?\Z")
# Unicode White_Space, matching Rust str::trim (Python also strips U+001C..001F).
_WHITESPACE = " \t\n\v\f\r\x85\xa0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000"
_FIELDS = frozenset(
  {"id", "version", "purpose", "media_type", "codec", "schema", "max_payload_bytes"}
)


def _check_dialect(schema: Mapping[str, Any]) -> None:
  if "$schema" in schema:
    try:
      specification_with(schema["$schema"])
    except UnknownDialect as error:
      raise ValueError("unsupported datatype JSON Schema dialect") from error


@lru_cache(maxsize=256)
def _check_schema(encoded: str) -> None:
  schema = json.loads(encoded)
  _check_dialect(schema)
  validator = validator_for(schema, default=Draft202012Validator)
  validator.check_schema(schema)
  resource = Resource.from_contents(schema, default_specification=DRAFT202012)
  pending = [(resource, Registry().resolver_with_root(resource), validator)]
  seen: set[int] = set()
  while pending:
    current, resolver, inherited_validator = pending.pop()
    value = current.contents
    if id(value) in seen:
      continue
    seen.add(id(value))
    current_validator = inherited_validator
    if isinstance(value, dict):
      _check_dialect(value)
      current_validator = validator_for(value, default=inherited_validator)
      current_validator.check_schema(value)
      for keyword in ("$ref", "$dynamicRef", "$recursiveRef"):
        if keyword not in value or keyword not in current_validator.VALIDATORS:
          continue
        try:
          resolved = resolver.lookup(value[keyword])
        except Unresolvable as error:
          raise ValueError("unresolved datatype schema reference") from error
        if not isinstance(resolved.contents, (dict, bool)):
          raise TypeError("datatype reference target must be a JSON Schema")
        dialect = current_validator.META_SCHEMA.get(
          "$id", current_validator.META_SCHEMA.get("id")
        )
        if not isinstance(dialect, str):
          raise TypeError("datatype validator requires a known dialect identity")
        pending.append(
          (
            Resource.from_contents(
              resolved.contents,
              default_specification=specification_with(dialect),
            ),
            resolved.resolver,
            current_validator,
          )
        )
    pending.extend(
      (child, resolver.in_subresource(child), current_validator)
      for child in current.subresources()
    )


def validate_descriptor(
  descriptor: Mapping[str, Any], *, canonical: bool = False
) -> dict[str, Any]:
  """Validate and isolate one executable payload descriptor."""
  value = copy.deepcopy(dict(descriptor))
  if set(value) != _FIELDS:
    raise ValueError("datatype requires exactly its seven descriptor fields")
  identifier, version = value["id"], value["version"]
  if not isinstance(identifier, str) or not isinstance(version, str):
    raise TypeError("datatype identity and version must be strings")
  name, separator, suffix = identifier.rpartition("@")
  if not separator:
    name = identifier
  if (
    _NAME.fullmatch(name) is None
    or (_CANONICAL_VERSION if canonical else _VERSION).fullmatch(version) is None
    or (separator and suffix != f"v{version}")
    or (not separator and not canonical)
  ):
    raise ValueError("invalid datatype identity or version")
  if not canonical and "." not in name:
    raise ValueError("local datatype requires a dotted namespace")
  if any(
    not isinstance(value.get(field), str) or not value[field].strip(_WHITESPACE)
    for field in ("purpose", "codec", "media_type")
  ):
    raise ValueError("datatype requires purpose, codec and media type")
  bound = value.get("max_payload_bytes")
  if type(bound) is not int or not 0 < bound <= 2**64 - 1:
    raise ValueError("datatype requires a positive byte bound")
  if value["codec"] == "json_v1" and value["media_type"] != "application/json":
    raise ValueError("json_v1 datatype requires application/json")
  if not isinstance(value.get("schema"), dict):
    raise TypeError("datatype requires a JSON Schema")
  _check_schema(json.dumps(value["schema"], sort_keys=True, allow_nan=False))
  return value


def _same_descriptor(left: Mapping[str, Any], right: Mapping[str, Any]) -> bool:
  # Python considers True == 1; wire JSON types must remain distinct.
  return json.dumps(left, sort_keys=True, allow_nan=False) == json.dumps(
    right, sort_keys=True, allow_nan=False
  )


def canonical_descriptors() -> list[dict[str, Any]]:
  """Read runtime payloads; legacy schema-only stages have a separate contract."""
  from ei.lib.contracts import MANIFEST, load_json, resolve_catalog, source_paths

  manifest = load_json(MANIFEST)
  documents = {path: load_json(path) for path in source_paths(manifest)}
  return [
    entry["descriptor"]
    for entry in resolve_catalog(manifest, documents)
    if entry["group"] != "stage"
  ]


class DataTypeRegistry:
  """Compose exact descriptors once and expose only isolated ordered snapshots."""

  def __init__(
    self,
    descriptors: Iterable[Mapping[str, Any]] = (),
    *,
    canonical: Iterable[Mapping[str, Any]] = (),
    references: Iterable[Mapping[str, Any]] = (),
  ) -> None:
    values: dict[str, dict[str, Any]] = {}
    canonical_ids: set[str] = set()
    for descriptor in canonical:
      value = validate_descriptor(descriptor, canonical=True)
      identifier = value["id"]
      if identifier in values and not _same_descriptor(values[identifier], value):
        raise ValueError(f"conflicting datatype: {identifier}")
      values[identifier] = value
      canonical_ids.add(identifier)
    for descriptor in descriptors:
      identifier = descriptor.get("id")
      if identifier in canonical_ids:
        raise ValueError(f"canonical datatype requires a reference: {identifier}")
      value = validate_descriptor(descriptor)
      identifier = value["id"]
      if identifier in values and not _same_descriptor(values[identifier], value):
        raise ValueError(f"conflicting datatype: {identifier}")
      values[identifier] = value
    for descriptor in references:
      value = validate_descriptor(descriptor, canonical=True)
      identifier = value["id"]
      if identifier not in canonical_ids or not _same_descriptor(
        values[identifier], value
      ):
        raise ValueError(f"conflicting canonical datatype reference: {identifier}")
    self._values = dict(sorted(values.items()))
    self._canonical = frozenset(canonical_ids)

  def __iter__(self) -> Iterator[str]:
    return iter(self._values)

  def __len__(self) -> int:
    return len(self._values)

  def __getitem__(self, identifier: str) -> dict[str, Any]:
    return copy.deepcopy(self._values[identifier])

  def descriptors(self) -> list[dict[str, Any]]:
    return copy.deepcopy(list(self._values.values()))

  def is_canonical(self, identifier: str) -> bool:
    return identifier in self._canonical
