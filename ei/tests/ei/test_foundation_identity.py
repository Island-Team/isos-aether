"""Rust/Python share canonical identity rules and keep allocation process-local."""

import json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import pytest
from isos_foundation import FoundationError
from isos_foundation._binding import call
from isos_foundation.identity import (
  IdAllocator,
  child_id,
  is_ancestor_id,
  new_id,
  parent_id,
  parse_id,
  root_id,
)

ROOT = "id1_0123456789abcdef0123456789abcdef"
FIXTURE = json.loads(
  (
    Path(__file__).resolve().parents[3]
    / "crates/isos-foundation/tests/fixtures/identity.json"
  ).read_text()
)


@pytest.mark.parametrize("case", FIXTURE["valid"], ids=lambda case: case["id"])
def test_valid_shared_identity_case(case: dict) -> None:
  assert parse_id(case["id"]) == {**case, "root": ROOT}
  assert parent_id(case["id"]) == case["parent"]
  assert root_id(case["id"]) == ROOT


@pytest.mark.parametrize("value", FIXTURE["invalid"])
def test_invalid_shared_identity_case(value: str) -> None:
  with pytest.raises(FoundationError):
    parse_id(value)


@pytest.mark.parametrize("index", [True, False, -1, 0, 1.0, "1", 4294967296])
def test_native_child_rejects_noncanonical_index(index: object) -> None:
  with pytest.raises(FoundationError):
    call({"op": "id_child", "id": ROOT, "index": index})


def test_child_ancestry_and_depth_are_component_aware() -> None:
  first = child_id(ROOT, 1)
  assert parent_id(first) == ROOT
  assert is_ancestor_id(ROOT, first)
  assert not is_ancestor_id(first, child_id(ROOT, 10))
  assert not is_ancestor_id(first, first)
  deep = ROOT + "_1_2_3_4"
  with pytest.raises(FoundationError):
    child_id(deep, 5)
  with pytest.raises(FoundationError):
    IdAllocator(deep)


def test_allocator_is_thread_safe_and_does_not_wrap() -> None:
  allocator = IdAllocator(ROOT)
  with ThreadPoolExecutor(max_workers=8) as pool:
    values = list(pool.map(lambda _: allocator.next(), range(128)))
  assert len(set(values)) == 128
  assert {parse_id(value)["indices"][0] for value in values} == set(range(1, 129))
  allocator._allocated = 4294967294
  assert allocator.next() == ROOT + "_4294967295"
  with pytest.raises(FoundationError):
    allocator.next()
  with pytest.raises(FoundationError):
    allocator.next()


def test_native_random_root_has_no_parent() -> None:
  value = new_id()
  assert parse_id(value)["indices"] == []
  assert parent_id(value) is None
  assert len(value) == 36


@pytest.mark.parametrize(
  "operation",
  [
    {"op": "id_new", "seed": "untrusted"},
    {"op": "id_parse", "id": ROOT, "index": 1},
    {"op": "id_child", "id": ROOT, "index": 1, "extra": True},
  ],
)
def test_native_identity_operations_reject_unknown_fields(operation: dict) -> None:
  with pytest.raises(FoundationError, match="unknown identity operation field"):
    call(operation)
