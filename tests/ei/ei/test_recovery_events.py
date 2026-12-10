"""Crash-durable operation identity and checkpoint boundaries."""

from __future__ import annotations

import os
from pathlib import Path

import pytest
from ei.core.bridge.operations.ledger import OperationLedger, PendingOperation
from ei.lib.durable_state import DurableStateError, runtime_lock

REVISION = "a" * 64


def test_operation_identity_is_durable_and_corruption_fails_closed(
  tmp_path: Path,
) -> None:
  ledger = OperationLedger(tmp_path)
  item = PendingOperation(
    "op-a", "robot-a", "base.velocity", "base-0", "mission-a", "eos-robot-a", REVISION
  )
  ledger.reserve(item)
  assert ledger.pending() == [item]
  assert OperationLedger(tmp_path).pending() == [item]
  ledger.settle("op-a", "succeeded")
  assert ledger.pending() == []
  with pytest.raises(DurableStateError, match="cannot be settled"):
    ledger.settle("op-a", "failed")
  with pytest.raises(DurableStateError, match="reserved"):
    ledger.reserve(item)
  bad = ledger.root / "bad.json"
  bad.write_text("{")
  with pytest.raises(DurableStateError):
    ledger.pending()


def test_operation_index_detects_missing_payload_and_directory(tmp_path: Path) -> None:
  ledger = OperationLedger(tmp_path)
  item = PendingOperation(
    "op-a", "robot-a", "base.velocity", "base-0", None, "eos-robot-a", REVISION
  )
  ledger.reserve(item)
  (ledger.root / "op-a.json").unlink()
  with pytest.raises(DurableStateError, match="index"):
    ledger.pending()
  (ledger.root / "op-a.index").unlink()
  with pytest.raises(DurableStateError, match="history"):
    ledger.pending()
  ledger.root.rmdir()
  with pytest.raises(DurableStateError, match="directory is missing"):
    OperationLedger(tmp_path)


def test_operation_history_detects_one_missing_id_among_other_operations(
  tmp_path: Path,
) -> None:
  ledger = OperationLedger(tmp_path)
  first = PendingOperation(
    "op-a", "robot-a", "base.velocity", "base-0", None, "eos-robot-a", REVISION
  )
  second = PendingOperation(
    "op-b", "robot-a", "base.velocity", "base-0", None, "eos-robot-a", REVISION
  )
  ledger.reserve(first)
  ledger.reserve(second)
  ledger.settle("op-b", "succeeded")
  (ledger.root / "op-a.index").unlink()
  (ledger.root / "op-a.json").unlink()
  with pytest.raises(DurableStateError, match="history and index set differ"):
    OperationLedger(tmp_path).pending()


def test_crash_after_operation_history_before_index_fails_closed(
  tmp_path: Path, monkeypatch
) -> None:
  ledger = OperationLedger(tmp_path)
  item = PendingOperation(
    "op-a", "robot-a", "base.velocity", "base-0", None, "eos-robot-a", REVISION
  )
  replace = os.replace

  def crash_on_index(source, target):
    if str(target).endswith("op-a.index"):
      raise OSError("simulated pre-index crash")
    return replace(source, target)

  monkeypatch.setattr(os, "replace", crash_on_index)
  with pytest.raises(OSError, match="pre-index crash"):
    ledger.reserve(item)
  with pytest.raises(DurableStateError, match="history and index set differ"):
    OperationLedger(tmp_path).pending()


def test_crash_between_operation_index_and_payload_fails_closed(
  tmp_path: Path, monkeypatch
) -> None:
  ledger = OperationLedger(tmp_path)
  item = PendingOperation(
    "op-a", "robot-a", "base.velocity", "base-0", None, "eos-robot-a", REVISION
  )
  replace = os.replace

  def crash_on_record(source, target):
    if str(target).endswith("op-a.json"):
      raise OSError("simulated pre-record crash")
    return replace(source, target)

  monkeypatch.setattr(os, "replace", crash_on_record)
  with pytest.raises(OSError, match="pre-record crash"):
    ledger.reserve(item)
  assert (ledger.root / "op-a.index").is_file()
  with pytest.raises(DurableStateError, match="set differ"):
    OperationLedger(tmp_path).pending()


def test_runtime_lock_excludes_second_owner(tmp_path: Path) -> None:
  with (
    runtime_lock(tmp_path),
    pytest.raises(DurableStateError, match="runtime is active"),
    runtime_lock(tmp_path),
  ):
    pass


def test_runtime_lock_accepts_existing_shared_component_root(tmp_path: Path) -> None:
  root = tmp_path / "state"
  root.mkdir(mode=0o775)
  with runtime_lock(root):
    assert (root / "runtime/runtime.lock").is_file()
    with (
      pytest.raises(DurableStateError, match="runtime is active"),
      runtime_lock(root),
    ):
      pass
  assert (root / "runtime").stat().st_mode & 0o777 == 0o700
