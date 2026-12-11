"""Versioned ctypes bridge to the IsOS foundation; no runtime build or fallback."""

from __future__ import annotations

import ctypes
import json
from functools import lru_cache
from pathlib import Path
from typing import Any

ABI_VERSION = 1
MAX_REQUEST_BYTES = 65_536
MAX_REPLY_BYTES = 65_536


class FoundationError(RuntimeError):
  """A native operation rejected its arguments or could not complete."""


class ClockSnapshot(ctypes.Structure):
  _fields_ = [
    ("monotonic_ns", ctypes.c_uint64),
    ("unix_timestamp_ns", ctypes.c_int64),
    ("unix_available", ctypes.c_uint32),
    ("reserved", ctypes.c_uint32),
  ]


def library_candidates() -> tuple[Path, ...]:
  """Return package-owned and standard source-build locations in priority order."""
  package = Path(__file__).resolve().parent
  installed = package / "_native/libisos_foundation.so"
  crate = package.parents[1]
  if package.parent.name == "python" and (crate / "pyproject.toml").is_file():
    repository = crate.parents[1]
    return (
      installed,
      repository / "target/debug/libisland_foundation.so",
      repository / "target/release/libisland_foundation.so",
    )
  return (installed,)


def load_library(path: Path | str | None = None) -> ctypes.CDLL:
  """Load an explicitly selected library, or this distribution's native library."""
  candidates = (Path(path),) if path is not None else library_candidates()
  selected = next((candidate for candidate in candidates if candidate.is_file()), None)
  if selected is None:
    raise FoundationError(
      "IsOS native foundation is missing; run ./install_dev.sh in a source checkout "
      "or install the platform isos-foundation wheel"
    )
  try:
    library = ctypes.CDLL(str(selected))
    library.isos_foundation_abi_version.argtypes = []
    library.isos_foundation_abi_version.restype = ctypes.c_uint32
    if library.isos_foundation_abi_version() != ABI_VERSION:
      raise FoundationError(
        "unsupported IsOS foundation ABI; reinstall matching product artifacts"
      )
    library.isos_foundation_clock_read.argtypes = [ctypes.POINTER(ClockSnapshot)]
    library.isos_foundation_clock_read.restype = ctypes.c_int32
    library.isos_foundation_call.argtypes = [
      ctypes.c_void_p,
      ctypes.c_size_t,
      ctypes.c_void_p,
      ctypes.c_size_t,
      ctypes.POINTER(ctypes.c_size_t),
    ]
    library.isos_foundation_call.restype = ctypes.c_int32
    return library
  except (OSError, AttributeError) as error:
    raise FoundationError(
      "IsOS native foundation could not load; reinstall matching product artifacts"
    ) from error


@lru_cache(maxsize=1)
def native_library() -> ctypes.CDLL:
  return load_library()


def call(request: dict[str, Any]) -> Any:
  encoded = json.dumps(
    request, ensure_ascii=False, separators=(",", ":"), allow_nan=False
  ).encode()
  if len(encoded) > MAX_REQUEST_BYTES:
    raise ValueError("foundation request exceeds 65536 bytes")
  source = ctypes.create_string_buffer(encoded)
  output = ctypes.create_string_buffer(MAX_REPLY_BYTES)
  written = ctypes.c_size_t()
  status = native_library().isos_foundation_call(
    source, len(encoded), output, MAX_REPLY_BYTES, ctypes.byref(written)
  )
  if status != 0 or written.value > MAX_REPLY_BYTES:
    raise FoundationError(f"IsOS foundation ABI call failed ({status})")
  try:
    result = json.loads(output.raw[: written.value])
  except (ValueError, UnicodeDecodeError) as error:
    raise FoundationError("IsOS foundation returned an invalid reply") from error
  if not isinstance(result, dict) or type(result.get("ok")) is not bool:
    raise FoundationError("IsOS foundation returned an invalid envelope")
  if not result["ok"]:
    raise FoundationError(str(result.get("message", "foundation operation failed")))
  return result.get("value")
