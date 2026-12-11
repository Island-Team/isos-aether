"""Call the shared SDK validator with bounded, serialized declaration data."""

from __future__ import annotations

import ctypes
import json
from functools import lru_cache
from pathlib import Path

import isos_foundation


@lru_cache(maxsize=1)
def _library() -> ctypes.CDLL:
  module = Path(isos_foundation.__file__).resolve().parent
  candidates = [module / "_native/libisland_node_sdk.so"]
  if (
    module.parent.name == "python" and (module.parents[1] / "pyproject.toml").is_file()
  ):
    repository = module.parents[3]
    candidates.extend(
      repository / "target" / profile / "libisland_node_sdk.so"
      for profile in ("debug", "release")
    )
  library = next((candidate for candidate in candidates if candidate.is_file()), None)
  if library is None:
    raise RuntimeError("shared node registry is missing from the prepared EI build")
  handle = ctypes.CDLL(str(library))
  function = handle.island_node_sdk_registration_v1
  function.argtypes = (
    ctypes.c_char_p,
    ctypes.c_size_t,
    ctypes.c_void_p,
    ctypes.c_size_t,
    ctypes.POINTER(ctypes.c_size_t),
  )
  function.restype = ctypes.c_int32
  return handle


def validate(request: bytes) -> None:
  output = ctypes.create_string_buffer(4096)
  length = ctypes.c_size_t()
  result = _library().island_node_sdk_registration_v1(
    request, len(request), output, len(output), ctypes.byref(length)
  )
  if result != 0 or length.value > len(output):
    raise ValueError("shared datatype registration request exceeded the ABI bounds")
  reply = json.loads(output.raw[: length.value])
  if reply.get("ok") is not True:
    raise ValueError(reply["message"])
