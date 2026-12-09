"""Read-only launch inventory independent of the EI lifecycle lock."""

from __future__ import annotations

import os
import threading
from pathlib import Path
from typing import Any


def _identity(pid: int) -> str | None:
  try:
    fields = (
      Path(f"/proc/{pid}/stat").read_text(errors="replace").rsplit(") ", 1)[1].split()
    )
    return fields[19] if fields[0] != "Z" else None
  except (OSError, IndexError):
    return None


class ProcessInventory:
  def __init__(self) -> None:
    self._lock = threading.Lock()
    self._entries: dict[str, dict[str, Any]] = {}
    self._launching = False
    self._current: str | None = None

  def begin(self, targets: list[tuple[str, str]]) -> None:
    with self._lock:
      self._launching = True
      self._current = None
      self._entries = {
        target: {"id": target, "kind": kind, "state": "queued", "pid": None}
        for target, kind in targets
      }

  def mark(self, target: str, state: str, pid: int | None = None) -> None:
    with self._lock:
      if entry := self._entries.get(target):
        entry["state"] = state
        if state == "starting":
          self._current = target
        elif self._current == target:
          self._current = None
        if pid is not None:
          entry["pid"] = pid
          entry["identity"] = _identity(pid)

  def finish(self, ok: bool) -> None:
    with self._lock:
      self._launching = False
      self._current = None
      if not ok:
        for entry in self._entries.values():
          if entry["state"] in {"queued", "starting"}:
            entry["state"] = "failed"

  def stopped(self) -> None:
    with self._lock:
      for entry in self._entries.values():
        entry.update(state="stopped", pid=None)

  def snapshot(self) -> dict[str, Any]:
    with self._lock:
      entries = [entry.copy() for entry in self._entries.values()]
      launching = self._launching
      current = self._current
    for entry in entries:
      identity = entry.pop("identity", None)
      pid = entry["pid"]
      if (
        pid is not None
        and entry["state"] in {"starting", "ready"}
        and (identity is None or _identity(pid) != identity)
      ):
        entry["state"] = "exited"
    return {
      "schema_version": 1,
      "core": "ei",
      "launching": launching,
      "current_process": current,
      "processes": [
        {"id": "setup", "kind": "process", "state": "ready", "pid": os.getpid()},
        *entries,
      ],
    }
