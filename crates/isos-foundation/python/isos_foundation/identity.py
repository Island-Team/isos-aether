"""Native bounded hierarchical identities; domain authority stays with callers."""

from __future__ import annotations

import threading
from typing import TypedDict, cast

from ._binding import call


class ParsedId(TypedDict):
  id: str
  root: str
  indices: list[int]
  parent: str | None


def new_id() -> str:
  """Create a root using native OS entropy; failure never invents a fallback."""
  return cast(str, call({"op": "id_new"}))


def parse_id(value: str) -> ParsedId:
  """Validate canonical format without normalizing legacy identities."""
  return cast(ParsedId, call({"op": "id_parse", "id": value}))


def child_id(parent: str, index: int) -> str:
  """Derive an indexed child; one owner must allocate a parent's namespace."""
  return cast(str, call({"op": "id_child", "id": parent, "index": index}))


def parent_id(value: str) -> str | None:
  return cast(str | None, call({"op": "id_parent", "id": value}))


def root_id(value: str) -> str:
  return cast(str, call({"op": "id_root", "id": value}))


def is_ancestor_id(ancestor: str, other: str) -> bool:
  """Strict ancestry uses complete indices; identity equality is not ancestry."""
  return cast(bool, call({"op": "id_is_ancestor", "id": ancestor, "other": other}))


class IdAllocator:
  """Thread-safe single-owner allocator; delegate distinct children to processes.

  Never construct independent allocators for the same received parent. Index
  exhaustion and encoded/depth bounds reject rather than wrap or truncate.
  """

  def __init__(self, parent: str) -> None:
    child_id(parent, 1)
    self._parent = parent
    self._allocated = 0
    self._lock = threading.Lock()

  @classmethod
  def random(cls) -> IdAllocator:
    return cls(new_id())

  def next(self) -> str:
    with self._lock:
      # Advance before attempting construction, matching the native allocator's
      # no-reuse behavior when an encoded-length bound rejects an allocation.
      if self._allocated >= 4_294_967_295:
        return child_id(self._parent, 4_294_967_296)
      self._allocated += 1
      return child_id(self._parent, self._allocated)
