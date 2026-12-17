"""Run one untrusted Mission cell in a fresh, fenced CPython process."""

from __future__ import annotations

import ctypes
import errno
import hashlib
import json
import math
import os
import resource
import subprocess
import sys
import sysconfig
import tempfile
import threading
import time
from pathlib import Path
from typing import Any, BinaryIO, TypedDict

MAX_INPUT_BYTES = 262_144
MAX_RESULT_BYTES = 65_536
DEFAULT_TIMEOUT_SECONDS = 5.0

_PYTHON = Path(sys.executable).resolve()
_BINDING = Path(sys.prefix) / "isos-mission-python.json"
_BWRAP = Path("/usr/bin/bwrap")
_STDLIB = Path(sysconfig.get_path("stdlib")).resolve()
_VERSION = f"{sys.version_info.major}.{sys.version_info.minor}"
_CELL_PYTHON = Path(f"/usr/bin/python{_VERSION}")
_CELL_LIB = Path(f"/usr/lib/python{_VERSION}")
_READY = b"EI-PYTHON-CELL/1\n"
_ARCHITECTURES = {
  "x86_64": ("x86_64-linux-gnu", "/lib64/ld-linux-x86-64.so.2"),
  "aarch64": ("aarch64-linux-gnu", "/lib/ld-linux-aarch64.so.1"),
}
# Pure Python modules and the worker's resource-limit extension. In particular,
# do not mount site packages, the full interpreter tree, or host configuration.
_MODULES = (
  "__future__.py",
  "_collections_abc.py",
  "abc.py",
  "bisect.py",
  "codecs.py",
  "collections",
  "contextlib.py",
  "copyreg.py",
  "datetime.py",
  "encodings",
  "enum.py",
  "functools.py",
  "genericpath.py",
  "io.py",
  "json",
  "keyword.py",
  "operator.py",
  "os.py",
  "posixpath.py",
  "random.py",
  "re",
  "reprlib.py",
  "stat.py",
  "types.py",
  "typing.py",
  "warnings.py",
)
# Bubblewrap isolates the user, PID and network namespaces. The filter also
# denies creating any processes or sockets and joining another namespace.
_DENIED_SYSCALLS = (
  b"add_key",
  b"bpf",
  b"clone",
  b"clone3",
  b"fork",
  b"io_uring_setup",
  b"keyctl",
  b"perf_event_open",
  b"pidfd_getfd",
  b"process_vm_readv",
  b"process_vm_writev",
  b"ptrace",
  b"request_key",
  b"setns",
  b"socket",
  b"socketpair",
  b"unshare",
  b"vfork",
)
_SECCOMP_ALLOW = 0x7FFF0000
_SECCOMP_ERRNO = 0x00050000
_UNAVAILABLE = "Mission Python sandbox unavailable"


class CellResult(TypedDict):
  edits: list[dict[str, Any]]
  outputs: list[Any]
  error: str | None


def _failed(error: str) -> CellResult:
  return {"edits": [], "outputs": [], "error": error}


def _architecture() -> tuple[str, str]:
  try:
    return _ARCHITECTURES[os.uname().machine]
  except KeyError as error:
    raise ValueError(_UNAVAILABLE) from error


def _filter(target: BinaryIO, lib_dir: Path) -> None:
  seccomp = ctypes.CDLL(str(lib_dir / "libseccomp.so.2"))
  seccomp.seccomp_init.argtypes = [ctypes.c_uint32]
  seccomp.seccomp_init.restype = ctypes.c_void_p
  seccomp.seccomp_release.argtypes = [ctypes.c_void_p]
  seccomp.seccomp_release.restype = None
  seccomp.seccomp_syscall_resolve_name.argtypes = [ctypes.c_char_p]
  seccomp.seccomp_syscall_resolve_name.restype = ctypes.c_int
  seccomp.seccomp_rule_add.argtypes = [
    ctypes.c_void_p,
    ctypes.c_uint32,
    ctypes.c_int,
    ctypes.c_uint,
  ]
  seccomp.seccomp_rule_add.restype = ctypes.c_int
  seccomp.seccomp_export_bpf.argtypes = [ctypes.c_void_p, ctypes.c_int]
  seccomp.seccomp_export_bpf.restype = ctypes.c_int
  policy = seccomp.seccomp_init(_SECCOMP_ALLOW)
  if not policy:
    raise ValueError(_UNAVAILABLE)
  try:
    for name in _DENIED_SYSCALLS:
      syscall = seccomp.seccomp_syscall_resolve_name(name)
      if syscall == -1:
        raise ValueError(_UNAVAILABLE)
      # Architecture-specific pseudo numbers denote absent syscalls. For
      # example, aarch64 implements fork and vfork through clone.
      if syscall >= 0 and seccomp.seccomp_rule_add(
        policy, _SECCOMP_ERRNO | errno.EPERM, syscall, 0
      ):
        raise ValueError(_UNAVAILABLE)
    if seccomp.seccomp_export_bpf(policy, target.fileno()):
      raise ValueError(_UNAVAILABLE)
  finally:
    seccomp.seccomp_release(policy)
  target.seek(0)


def _mounts(lib_dir: Path, loader: Path) -> list[tuple[Path, Path]]:
  """Only project approved files into a fixed, isolated prefix."""
  mounts = [(_PYTHON, _CELL_PYTHON), (loader, loader)]
  modules = list(_MODULES)
  if sys.version_info < (3, 11):
    modules.remove("re")
    modules += ["re.py", "sre_compile.py", "sre_parse.py", "sre_constants.py"]
  if sys.version_info >= (3, 14):
    modules += ["annotationlib.py", "_colorize.py", "_py_warnings.py"]
  for name in modules:
    mounts.append((_STDLIB / name, _CELL_LIB / name))
  if "resource" not in sys.builtin_module_names:
    extension = Path(resource.__file__).resolve(strict=True)
    if (
      extension.name != "resource" + sysconfig.get_config_var("EXT_SUFFIX")
      or extension.parent != Path(sysconfig.get_config_var("DESTSHARED")).resolve()
    ):
      raise ValueError(_UNAVAILABLE)
    mounts.append((extension, _CELL_LIB / "lib-dynload" / extension.name))

  # Use the host loader's actual resolution, never ldd or a scan of arbitrary
  # search paths. Only admit reviewed dependencies, not all loaded objects.
  names = {
    "libc.so.6",
    "libexpat.so.1",
    "libm.so.6",
    "libz.so.1",
    "libpthread.so.0",
    "libdl.so.2",
    "libutil.so.1",
    "librt.so.1",
    f"libpython{_VERSION}.so.1.0",
    f"libpython{_VERSION}.so",
  }
  mapped = {
    Path(parts[5])
    for line in Path("/proc/self/maps").read_text().splitlines()
    if len(parts := line.split(maxsplit=5)) == 6 and parts[5].startswith("/")
  }
  for name in sorted(names):
    directory = (
      Path(sysconfig.get_config_var("LIBDIR"))
      if name.startswith("libpython")
      else lib_dir
    )
    path = (directory / name).resolve()
    if path in mapped:
      mounts.append((path, lib_dir / name))
  return mounts


def _command(
  filter_fd: int, lib_dir: Path, loader: Path, cpu_seconds: int
) -> list[str]:
  worker = Path(__file__).with_name("cell.py")
  if sys.implementation.name != "cpython" or not (3, 10) <= sys.version_info[:2] <= (
    3,
    14,
  ):
    raise ValueError(_UNAVAILABLE)
  command = [
    str(_BWRAP),
    "--unshare-all",
    "--unshare-user",
    "--die-with-parent",
    "--disable-userns",
    "--new-session",
    "--cap-drop",
    "ALL",
    "--clearenv",
    "--chdir",
    "/",
    "--seccomp",
    str(filter_fd),
  ]
  for source, target in _mounts(lib_dir, loader):
    command.extend(("--ro-bind", str(source.resolve(strict=True)), str(target)))
  command.extend(
    (
      "--ro-bind",
      str(worker.resolve(strict=True)),
      "/cell.py",
      "--remount-ro",
      "/",
      "--",
      str(_CELL_PYTHON),
      "-I",
      "-S",
      "-B",
      "-X",
      "utf8",
      "/cell.py",
      str(MAX_RESULT_BYTES),
      str(cpu_seconds),
    )
  )
  return command


def run_cell(
  source: str,
  context: dict[str, Any],
  callables: list[str],
  stopped: threading.Event,
  *,
  timeout_seconds: float = DEFAULT_TIMEOUT_SECONDS,
) -> CellResult:
  """Evaluate Python; return proposed edits and values for trusted admission."""
  if stopped.is_set():
    return _failed("Mission Python stopped")
  if not math.isfinite(timeout_seconds) or timeout_seconds <= 0:
    raise ValueError("Mission Python deadline must be positive and finite")
  try:
    request = json.dumps(
      {"source": source, "context": context, "callables": callables},
      ensure_ascii=False,
      allow_nan=False,
      separators=(",", ":"),
    ).encode()
  except (TypeError, ValueError, RecursionError):
    return _failed("Mission Python input must be JSON")
  if len(request) > MAX_INPUT_BYTES:
    return _failed("Mission Python input exceeds its byte budget")
  deadline = time.monotonic() + timeout_seconds
  try:
    architecture, loader = _architecture()
    lib_dir = Path("/lib") / architecture
    with (
      tempfile.TemporaryFile() as incoming,
      tempfile.TemporaryFile() as outgoing,
      tempfile.TemporaryFile() as filter_file,
    ):
      incoming.write(request)
      incoming.seek(0)
      _filter(filter_file, lib_dir)
      command = _command(
        filter_file.fileno(), lib_dir, Path(loader), math.ceil(timeout_seconds)
      )
      if stopped.is_set():
        return _failed("Mission Python stopped")
      with subprocess.Popen(
        command,
        stdin=incoming,
        stdout=outgoing,
        stderr=subprocess.DEVNULL,
        env={},
        close_fds=True,
        pass_fds=(filter_file.fileno(),),
        start_new_session=True,
      ) as worker:
        while worker.poll() is None:
          remaining = deadline - time.monotonic()
          if remaining <= 0 or stopped.wait(min(remaining, 0.025)):
            worker.kill()
            return _failed(
              "Mission Python stopped"
              if stopped.is_set()
              else "Mission Python timed out"
            )
        if stopped.is_set():
          return _failed("Mission Python stopped")
        if time.monotonic() >= deadline:
          return _failed("Mission Python timed out")
        failed = worker.returncode != 0
      outgoing.seek(0)
      if outgoing.read(len(_READY)) != _READY:
        return _failed(_UNAVAILABLE)
      if failed:
        return _failed("Mission Python worker terminated")
      reply = outgoing.read(MAX_RESULT_BYTES + 1)
  except (OSError, ValueError):
    return _failed(_UNAVAILABLE)
  return _decode(reply)


def _finite_number(text: str) -> float:
  value = float(text)
  if not math.isfinite(value):
    raise ValueError("Mission Python result contains a nonfinite number")
  return value


def _decode(reply: bytes) -> CellResult:
  if len(reply) > MAX_RESULT_BYTES:
    return _failed("Mission Python output exceeds its byte budget")
  try:
    value = json.loads(reply, parse_float=_finite_number, parse_constant=_finite_number)
  except (ValueError, RecursionError):
    return _failed("Mission Python returned an invalid result")
  if (
    not isinstance(value, dict)
    or set(value) != {"edits", "outputs", "error"}
    or not isinstance(value["edits"], list)
    or not all(isinstance(edit, dict) for edit in value["edits"])
    or not isinstance(value["outputs"], list)
    or (value["error"] is not None and not isinstance(value["error"], str))
  ):
    return _failed("Mission Python returned an invalid result")
  return {
    "edits": value["edits"] if value["error"] is None else [],
    "outputs": value["outputs"],
    "error": value["error"],
  }


def _identity() -> dict[str, Any]:
  architecture, loader = _architecture()
  lib_dir = Path("/lib") / architecture
  files = [_PYTHON, Path(loader), _BWRAP, lib_dir / "libseccomp.so.2"]
  mounts = _mounts(lib_dir, Path(loader))
  files.extend(source for source, target in mounts if target.is_relative_to("/lib"))
  if "resource" not in sys.builtin_module_names:
    files.append(Path(resource.__file__))
  return {
    "interpreter": str(_PYTHON),
    "version": sys.version.split()[0],
    "stdlib": str(_STDLIB),
    "resource": "built-in"
    if "resource" in sys.builtin_module_names
    else str(resource.__file__),
    "loader": loader,
    "sha256": {
      str(path): hashlib.sha256(path.read_bytes()).hexdigest() for path in set(files)
    },
  }


def check_sandbox(*, register: bool = False) -> None:
  """Exercise the configured worker before admitting a Mission node."""
  try:
    if not register and _BINDING.exists():
      saved = json.loads(_BINDING.read_text())
      current = _identity()
      # Extra libraries may already be loaded by the owner. Compare every
      # dependency from registration without trusting paths from the record.
      hashes = current["sha256"]
      current["sha256"] = {key: hashes.get(key) for key in saved["sha256"]}
      if saved != current:
        raise ValueError("Python binding changed; rerun ./install_dev.sh --python")
    value = run_cell("display(21)", {}, [], threading.Event())
    if value != {"edits": [], "outputs": [21], "error": None}:
      raise ValueError(_UNAVAILABLE)
    if register:
      if sys.prefix == sys.base_prefix:
        raise ValueError("registration requires an EI virtual environment")
      identity = _identity()
      with tempfile.NamedTemporaryFile(mode="w", dir=sys.prefix, delete=False) as f:
        json.dump(identity, f, sort_keys=True)
      os.replace(f.name, _BINDING)
  except (OSError, KeyError, TypeError, json.JSONDecodeError) as exc:
    raise ValueError(_UNAVAILABLE + ": cannot validate Python binding") from exc


if __name__ == "__main__":
  print(f"Mission CPython {_VERSION}: {_PYTHON}, stdlib: {_STDLIB}", file=sys.stderr)
  try:
    if not os.access(_BWRAP, os.X_OK):
      raise ValueError("missing executable /usr/bin/bwrap")
    architecture, loader = _architecture()
    directory = Path("/lib") / architecture
    with tempfile.TemporaryFile() as probe:
      _filter(probe, directory)
      _command(probe.fileno(), directory, Path(loader), 5)
    check_sandbox(register=sys.argv[1:] == ["--register"])
  except (ValueError, OSError) as exc:
    sys.exit(
      f"Mission sandbox failed: {exc}. Check Python, bubblewrap, user namespaces and libseccomp."
    )
  print("Mission sandbox: OK", file=sys.stderr)
