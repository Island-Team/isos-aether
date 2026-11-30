"""Owner-only atomic files and process locking for EI recovery state."""

from __future__ import annotations

import fcntl
import json
import os
import stat
import uuid
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path


class DurableStateError(RuntimeError):
  """Malformed or unavailable durable EI runtime state."""


def _directory(root: Path) -> None:
  root.mkdir(mode=0o700, parents=True, exist_ok=True)
  info = root.lstat()
  if not stat.S_ISDIR(info.st_mode) or info.st_uid != os.getuid():
    raise DurableStateError("EI runtime state directory is unsafe")
  if stat.S_IMODE(info.st_mode) & 0o077:
    raise DurableStateError("EI runtime state directory is not owner-only")


def _read(path: Path) -> dict[str, object] | None:
  try:
    info = path.lstat()
  except FileNotFoundError:
    return None
  if (
    not stat.S_ISREG(info.st_mode)
    or info.st_uid != os.getuid()
    or stat.S_IMODE(info.st_mode) != 0o600
  ):
    raise DurableStateError("EI runtime state file is unsafe")
  fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW)
  try:
    opened = os.fstat(fd)
    if (opened.st_dev, opened.st_ino) != (info.st_dev, info.st_ino):
      raise DurableStateError("EI runtime state file changed during read")
    raw = os.read(fd, 8193)
  finally:
    os.close(fd)
  if len(raw) > 8192:
    raise DurableStateError("EI runtime state file is oversized")
  try:
    value = json.loads(raw)
  except (UnicodeError, json.JSONDecodeError) as exc:
    raise DurableStateError("EI runtime state file is malformed") from exc
  if type(value) is not dict:
    raise DurableStateError("EI runtime state file is malformed")
  return value


def _write(path: Path, value: dict[str, object]) -> None:
  _directory(path.parent)
  raw = (json.dumps(value, sort_keys=True, separators=(",", ":")) + "\n").encode()
  if len(raw) > 8192:
    raise DurableStateError("EI runtime state file is oversized")
  temporary = path.with_name(f".{path.name}.{uuid.uuid4().hex}.tmp")
  fd = os.open(temporary, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
  try:
    with os.fdopen(fd, "wb") as handle:
      handle.write(raw)
      handle.flush()
      os.fsync(handle.fileno())
    os.replace(temporary, path)
    directory = os.open(path.parent, os.O_RDONLY | os.O_DIRECTORY)
    try:
      os.fsync(directory)
    finally:
      os.close(directory)
  finally:
    temporary.unlink(missing_ok=True)


@contextmanager
def runtime_lock(root: Path) -> Iterator[None]:
  """Exclude concurrent EI runtimes sharing operation state."""
  # Existing state roots also contain non-private component data. Keep the
  # owner-only lock in its own directory without changing their permissions.
  lock_root = root / "runtime"
  _directory(lock_root)
  path = lock_root / "runtime.lock"
  fd = os.open(path, os.O_RDWR | os.O_CREAT | os.O_NOFOLLOW, 0o600)
  try:
    info = os.fstat(fd)
    if (
      not stat.S_ISREG(info.st_mode)
      or info.st_uid != os.getuid()
      or stat.S_IMODE(info.st_mode) != 0o600
    ):
      raise DurableStateError("EI runtime lock is unsafe")
    try:
      fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError as exc:
      raise DurableStateError("EI runtime is active") from exc
    yield
  finally:
    os.close(fd)
