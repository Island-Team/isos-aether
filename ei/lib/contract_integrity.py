"""Pin configured runtime JSON resources to the compiled global contract manifest.

No repository scripts or source-checkout paths are imported at runtime. Manifest
snapshots are cached, but each requested JSON document is parsed and fingerprinted
again, so replacing a file cannot reuse an earlier successful validation.
"""

from __future__ import annotations

import copy
import hashlib
import json
import math
import re
import threading
from collections import OrderedDict
from dataclasses import dataclass
from pathlib import Path, PurePosixPath
from typing import Any

from isos_foundation.transport._contract import CONTRACT_DIGEST

from ei.lib.resources import SharedResources

LOCK_NAME = "manifest.lock.json"
MAX_MANIFEST_BYTES = 8 * 1024 * 1024
MAX_CONTRACT_JSON_BYTES = 16 * 1024 * 1024
_DIGEST = re.compile(r"[0-9a-f]{64}\Z")


@dataclass
class _Pinned:
  resources: (
    SharedResources  # Retain identity while its id participates in a cache key.
  )
  manifest: dict[str, Any]
  artifacts: dict[str, str]


_CACHE: OrderedDict[tuple[int, Path, str], _Pinned] = OrderedDict()
_GUARD = threading.RLock()


def clear_cache() -> None:
  with _GUARD:
    _CACHE.clear()


def _pairs(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
  result: dict[str, Any] = {}
  for key, value in pairs:
    if key in result:
      raise ValueError(f"duplicate JSON key: {key!r}")
    result[key] = value
  return result


def _nonfinite(value: str) -> None:
  raise ValueError(f"non-finite JSON number: {value}")


def _float(value: str) -> float:
  number = float(value)
  if not math.isfinite(number):
    raise ValueError(f"non-finite JSON number: {value}")
  return number


def _parse(data: bytes) -> Any:
  return json.loads(
    data.decode("utf-8"),
    object_pairs_hook=_pairs,
    parse_constant=_nonfinite,
    parse_float=_float,
  )


def _fingerprint(value: Any) -> str:
  canonical = json.dumps(
    value, sort_keys=True, ensure_ascii=False, allow_nan=False, separators=(",", ":")
  )
  return hashlib.sha256(canonical.encode("utf-8")).hexdigest()


def _logical(relative: str | PurePosixPath) -> str:
  text = str(relative)
  path = PurePosixPath(text)
  if (
    not text
    or path.is_absolute()
    or "\\" in text
    or "\x00" in text
    or any(part in {"", ".", ".."} for part in text.split("/"))
  ):
    raise ValueError(f"invalid logical contract path: {text}")
  return path.as_posix()


def _sha(value: Any) -> bool:
  return isinstance(value, str) and _DIGEST.fullmatch(value) is not None


def _load_manifest(resources: SharedResources) -> _Pinned:
  try:
    path = resources.require(LOCK_NAME)
  except ValueError as exc:
    raise ValueError(
      f"shared contracts require {LOCK_NAME}; install the matching complete IsOS contract resources"
    ) from exc
  key = (id(resources), path, CONTRACT_DIGEST)
  with _GUARD:
    cached = _CACHE.get(key)
    if cached is not None:
      _CACHE.move_to_end(key)
      return cached
    with path.open("rb") as stream:
      data = stream.read(MAX_MANIFEST_BYTES + 1)
    if len(data) > MAX_MANIFEST_BYTES:
      raise ValueError("shared contract manifest exceeds byte budget")
    manifest = _parse(data)
    if (
      not isinstance(manifest, dict)
      or set(manifest) != {"format_version", "catalog_sha256", "artifacts", "schemas"}
      or type(manifest["format_version"]) is not int
      or manifest["format_version"] != 1
      or not _sha(manifest["catalog_sha256"])
      or not isinstance(manifest["artifacts"], list)
      or not isinstance(manifest["schemas"], list)
    ):
      raise ValueError("invalid shared contract manifest")
    if _fingerprint(manifest) != CONTRACT_DIGEST:
      raise ValueError(
        "shared contract manifest fingerprint differs from compiled contracts; install matching EI/EOS and contract resources"
      )
    artifacts = {"catalog.json": manifest["catalog_sha256"]}
    for entry in manifest["artifacts"]:
      if (
        not isinstance(entry, dict)
        or set(entry) != {"path", "catalog", "sha256"}
        or not isinstance(entry.get("path"), str)
        or not isinstance(entry.get("catalog"), str)
        or not entry["catalog"]
        or not _sha(entry.get("sha256"))
      ):
        raise ValueError("invalid shared contract artifact entry")
      relative = _logical(entry["path"])
      if relative in artifacts or relative == LOCK_NAME:
        raise ValueError(f"duplicate or recursive shared contract artifact: {relative}")
      artifacts[relative] = entry["sha256"]
    pinned = _Pinned(resources, manifest, artifacts)
    _CACHE[key] = pinned
    while len(_CACHE) > 8:
      _CACHE.popitem(last=False)
    return pinned


def load_json(resources: SharedResources, relative: str | PurePosixPath) -> Any:
  """Return strictly parsed JSON only after its current contents match compiled pins."""
  logical = _logical(relative)
  try:
    pinned = _load_manifest(resources)
    if logical == LOCK_NAME:
      return copy.deepcopy(pinned.manifest)
    expected = pinned.artifacts.get(logical)
    if expected is None:
      raise ValueError(f"shared contract is not listed in pinned manifest: {logical}")
    with resources.require(logical).open("rb") as stream:
      data = stream.read(MAX_CONTRACT_JSON_BYTES + 1)
    if len(data) > MAX_CONTRACT_JSON_BYTES:
      raise ValueError("shared contract JSON exceeds byte budget")
    value = _parse(data)
    if _fingerprint(value) != expected:
      raise ValueError(f"shared contract artifact fingerprint mismatch: {logical}")
    return value
  except (OSError, ValueError, TypeError, RecursionError) as exc:
    raise ValueError(f"cannot load pinned shared contract {logical}: {exc}") from exc
