"""SDK datatype identity, validation and immutable catalog composition.

Registry contributions are descriptors, not routes or runtime capabilities.
Canonical inventory comes from the configured shared contract resource tree.
"""

from __future__ import annotations

import copy
import json
from collections.abc import Iterable, Iterator, Mapping
from functools import lru_cache
from typing import Any

from ei.lib.node import _registration


def _verify(
  canonical: list[dict[str, Any]],
  contributions: list[dict[str, Any]],
  references: list[dict[str, Any]],
) -> None:
  request = {
    "schema_version": 1,
    "canonical": canonical,
    "contributions": contributions,
    "references": references,
  }
  _registration.validate(
    json.dumps(request, sort_keys=True, allow_nan=False, separators=(",", ":")).encode()
  )


@lru_cache(maxsize=256)
def _verify_descriptor(encoded: str, canonical: bool) -> None:
  value = json.loads(encoded)
  _verify([value] if canonical else [], [] if canonical else [value], [])


def validate_descriptor(
  descriptor: Mapping[str, Any], *, canonical: bool = False
) -> dict[str, Any]:
  """Validate and isolate one executable payload descriptor."""
  value = copy.deepcopy(dict(descriptor))
  _verify_descriptor(json.dumps(value, sort_keys=True, allow_nan=False), canonical)
  return value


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
    builtins = [copy.deepcopy(dict(item)) for item in canonical]
    contributed = [copy.deepcopy(dict(item)) for item in descriptors]
    selected = [copy.deepcopy(dict(item)) for item in references]
    _verify(builtins, contributed, selected)
    values = {item["id"]: item for item in [*builtins, *contributed]}
    self._values = dict(sorted(values.items()))
    self._canonical = frozenset(item["id"] for item in builtins)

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
