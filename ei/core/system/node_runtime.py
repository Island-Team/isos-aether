"""Run-owned EI native node lifecycle for the Linux v1 ABI."""

from __future__ import annotations

import ctypes
import hashlib
import json
import time
from collections.abc import Callable
from datetime import datetime, timedelta
from pathlib import Path
from typing import Any

from ei.core.system.node_registry import _NodeApi, _safe_file, close_library
from ei.lib.clock import SYSTEM_CLOCK
from ei.lib.node.diagnostics import NodeLogger, NodeLogSink, NodeMonitor

_Emit = ctypes.CFUNCTYPE(
  ctypes.c_int32, ctypes.c_void_p, ctypes.POINTER(ctypes.c_uint8), ctypes.c_size_t
)
_Log = ctypes.CFUNCTYPE(
  None,
  ctypes.c_void_p,
  ctypes.c_uint32,
  ctypes.POINTER(ctypes.c_uint8),
  ctypes.c_size_t,
)


class _Host(ctypes.Structure):
  _fields_ = [
    ("abi_version", ctypes.c_uint32),
    ("struct_size", ctypes.c_uint32),
    ("context", ctypes.c_void_p),
    ("emit", _Emit),
    ("log", _Log),
  ]


_Create = ctypes.CFUNCTYPE(
  ctypes.c_int32,
  ctypes.POINTER(ctypes.c_uint8),
  ctypes.c_size_t,
  ctypes.POINTER(_Host),
  ctypes.POINTER(ctypes.c_void_p),
)
_One = ctypes.CFUNCTYPE(ctypes.c_int32, ctypes.c_void_p)
_Input = ctypes.CFUNCTYPE(
  ctypes.c_int32, ctypes.c_void_p, ctypes.POINTER(ctypes.c_uint8), ctypes.c_size_t
)
_Destroy = ctypes.CFUNCTYPE(None, ctypes.c_void_p)


class NativeNode:
  """Keep the library, host callbacks and opaque handle alive for one run."""

  def __init__(
    self,
    root: str,
    implementation: dict[str, Any],
    config: dict[str, Any],
    emit: Callable[[dict[str, Any]], None],
    *,
    diagnostics: NodeLogSink | None = None,
  ) -> None:
    self.monitor = _monitor(config, diagnostics)
    self.monitor.logger.info("node_starting")
    try:
      self._open(root, implementation, config, emit)
    except (OSError, ValueError, TypeError, AttributeError) as error:
      self.monitor.logger.error("node_start_failed", error_type=type(error).__name__)
      raise

  def _open(
    self,
    root: str,
    implementation: dict[str, Any],
    config: dict[str, Any],
    emit: Callable[[dict[str, Any]], None],
  ) -> None:
    self.library = ctypes.CDLL(
      str(_safe_file(__import__("pathlib").Path(root), implementation["library"])),
      mode=ctypes.RTLD_LOCAL,
    )
    entry = self.library.isos_node_v1
    entry.argtypes = []
    entry.restype = ctypes.POINTER(_NodeApi)
    api = entry().contents
    if api.abi_version != 1 or api.struct_size < ctypes.sizeof(_NodeApi):
      raise ValueError("unsupported EI native node ABI")
    if any(
      not getattr(api, name)
      for name in ("create", "start", "input", "health", "stop", "destroy")
    ):
      raise ValueError("incomplete EI native node ABI")
    self._create = _Create(api.create)
    self._start = _One(api.start)
    self._input = _Input(api.input)
    self._health = _One(api.health)
    self._stop = _One(api.stop)
    self._destroy = _Destroy(api.destroy)
    self._handle = ctypes.c_void_p()

    def _emit(_context: int, data: Any, length: int) -> int:
      if length > 1_048_576:
        return -1
      try:
        value = json.loads(ctypes.string_at(data, length))
        if not isinstance(value, dict):
          return -1
        emit(value)
        return 0
      except Exception:  # noqa: BLE001 -- exceptions cannot cross the C callback boundary
        return -1

    def _log(_context: int, level: int, message: Any, length: int) -> None:
      if not message or not 0 < length <= 2048:
        return
      severity = {0: "trace", 1: "debug", 2: "info", 3: "warn", 4: "error"}.get(level)
      if severity is not None:
        value = ctypes.string_at(message, length).decode("utf-8", errors="replace")
        self.monitor.logger.write(severity, "node_native_diagnostic", value, {})

    self._emit_callback = _Emit(_emit)
    self._log_callback = _Log(_log)
    self._host = _Host(
      1, ctypes.sizeof(_Host), None, self._emit_callback, self._log_callback
    )
    payload = json.dumps(config, separators=(",", ":")).encode()
    if len(payload) > 1_048_576:
      raise ValueError("EI node configuration too large")
    buffer = (ctypes.c_uint8 * len(payload)).from_buffer_copy(payload)
    if (
      self._create(
        buffer, len(payload), ctypes.byref(self._host), ctypes.byref(self._handle)
      )
      != 0
      or not self._handle
    ):
      raise ValueError("EI node create failed")
    if self._start(self._handle) != 0:
      self._destroy(self._handle)
      self._handle = ctypes.c_void_p()
      close_library(self.library)
      raise ValueError("EI node start failed")

  def input(self, value: dict[str, Any]) -> None:
    payload = json.dumps(value, separators=(",", ":")).encode()
    if len(payload) > 1_048_576:
      raise ValueError("EI node input too large")
    buffer = (ctypes.c_uint8 * len(payload)).from_buffer_copy(payload)
    if not self._handle or self._input(self._handle, buffer, len(payload)) != 0:
      self.monitor.issue("node_input_failed", operation="input")
      raise ValueError("EI node input failed")
    self.monitor.success("input")

  def ready(self) -> bool:
    return bool(self._handle) and self.monitor.observe_health(
      self._health(self._handle) == 1
    )

  def status_ready(self) -> bool:
    return bool(self._handle) and self.monitor.ready_snapshot()

  def stop(self) -> None:
    if self._handle:
      if self._stop(self._handle) != 0:
        self.monitor.issue("node_stop_unconfirmed")
        raise ValueError("EI node stop did not prove quiescence")
      self._destroy(self._handle)
      self._handle = ctypes.c_void_p()
      close_library(self.library)
      self.monitor.logger.info("node_stopped")


def _monitor(config: dict[str, Any], diagnostics: NodeLogSink | None) -> NodeMonitor:
  return NodeMonitor(
    NodeLogger(
      config.get("instance", {}).get("node_type", "ei.package"),
      config.get("run_id", ""),
      diagnostics,
    )
  )


class ExternalNode:
  """Run one package process over the owner-private external-node v1 socket."""

  def __init__(
    self,
    root: str,
    entrypoint: str,
    config: dict[str, Any],
    emit: Callable[[dict[str, Any]], None],
    *,
    diagnostics: NodeLogSink | None = None,
    on_spawn: Callable[[int], None] | None = None,
    adapter: str | None = None,
  ) -> None:
    self.monitor = _monitor(config, diagnostics)
    self.monitor.logger.info("node_starting")
    try:
      self._open(root, entrypoint, config, emit, on_spawn, adapter)
    except (OSError, ValueError, TypeError) as error:
      self.monitor.logger.error("node_start_failed", error_type=type(error).__name__)
      raise

  def _open(
    self,
    root: str,
    entrypoint: str,
    config: dict[str, Any],
    emit: Callable[[dict[str, Any]], None],
    on_spawn: Callable[[int], None] | None,
    adapter: str | None,
  ) -> None:
    import os
    import subprocess
    import sys
    import tempfile
    from pathlib import Path

    from ei.lib.node.package import PYTHON_WORKER

    entry = _safe_file(Path(root), entrypoint)
    command = [str(entry)]
    if adapter == PYTHON_WORKER:
      if sys.implementation.name != "cpython" or sys.version_info < (3, 12):
        raise ValueError("EI Python package workers require the owner CPython 3.12+")
      sdk_root = Path(__file__).resolve().parents[3]
      command = [
        sys.executable,
        "-I",
        "-B",
        "-c",
        (
          "import runpy,sys; sys.path.insert(0,sys.argv.pop(1)); "
          "runpy.run_module('ei.lib.node', run_name='__main__')"
        ),
        str(sdk_root),
        "package-worker",
        str(entry),
        "--node",
        config["instance"]["node_type"],
      ]

    self._directory = tempfile.TemporaryDirectory(prefix="ei-node-")
    self._path = str(Path(self._directory.name) / "node.sock")
    self._emit = emit
    self._process = subprocess.Popen(
      command,
      env={
        **os.environ,
        "ISOS_NODE_SOCKET": self._path,
        "ISOS_RUN_ID": config["run_id"],
        "ISOS_REVISION": config["revision"],
      },
      stdin=subprocess.DEVNULL,
      stdout=subprocess.DEVNULL,
      stderr=subprocess.DEVNULL,
      start_new_session=True,
    )
    if on_spawn is not None:
      on_spawn(self._process.pid)
    deadline = SYSTEM_CLOCK.monotonic() + 5
    while not Path(self._path).is_socket():
      if self._process.poll() is not None or SYSTEM_CLOCK.monotonic() >= deadline:
        self._process.kill()
        self._process.wait()
        self._directory.cleanup()
        raise ValueError("EI external node failed to open socket")
      time.sleep(0.01)
    try:
      reply = self._exchange({"version": 1, "op": "start", "config": config})
      if reply.get("ok") is not True:
        raise ValueError("EI external node start failed")
    except (OSError, TimeoutError, ValueError):
      self._process.kill()
      self._process.wait()
      self._directory.cleanup()
      raise

  def _exchange(self, request: dict[str, Any]) -> dict[str, Any]:
    import socket

    body = json.dumps(request, separators=(",", ":")).encode() + b"\n"
    if len(body) > 1_048_576:
      raise ValueError("EI external request too large")
    deadline = time.monotonic() + 5
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as connection:

      def set_remaining() -> None:
        remaining = deadline - time.monotonic()
        if remaining <= 0:
          raise TimeoutError("EI external node exchange deadline exceeded")
        connection.settimeout(remaining)

      set_remaining()
      connection.connect(self._path)
      set_remaining()
      connection.sendall(body)
      response = bytearray()
      while not response.endswith(b"\n"):
        set_remaining()
        chunk = connection.recv(4096)
        if not chunk or len(response) + len(chunk) > 1_048_576:
          raise ValueError("EI external response is invalid")
        response.extend(chunk)
    value = json.loads(response)
    if not isinstance(value, dict) or value.get("version") != 1:
      raise ValueError("EI external response version is invalid")
    records = value.get("logs")
    if isinstance(records, list):
      for record in records[:16]:
        if not isinstance(record, dict):
          continue
        level, event, message, fields = (
          record.get("level"),
          record.get("event_code"),
          record.get("message"),
          record.get("fields"),
        )
        if (
          isinstance(level, str)
          and isinstance(event, str)
          and isinstance(message, str)
          and isinstance(fields, dict)
        ):
          self.monitor.logger.write(level, event, message, fields)
    return value

  def input(self, value: dict[str, Any]) -> None:
    try:
      reply = self._exchange({"version": 1, "op": "input", "data": value})
      outputs = reply.get("outputs")
      if reply.get("ok") is not True or not isinstance(outputs, list):
        raise ValueError("EI external node input failed")
      if any(not isinstance(output, dict) for output in outputs):
        raise TypeError("EI external node output is invalid")
      for output in outputs:
        self._emit(output)
    except (OSError, ValueError, TypeError) as error:
      self.monitor.issue(
        "node_input_failed", operation="input", error_type=type(error).__name__
      )
      raise
    self.monitor.success("input")

  def ready(self) -> bool:
    try:
      ready = (
        self._process.poll() is None
        and self._exchange({"version": 1, "op": "health"}).get("ready") is True
      )
    except (OSError, ValueError):
      ready = False
    return self.monitor.observe_health(ready)

  def status_ready(self) -> bool:
    if self._process.poll() is not None:
      return self.monitor.observe_health(False)
    return self.monitor.ready_snapshot()

  def stop(self) -> None:
    try:
      if self._process.poll() is not None:
        raise ValueError("EI external node exited without stop proof")
      reply = self._exchange({"version": 1, "op": "stop"})
      if reply.get("ok") is not True or reply.get("quiesced") is not True:
        raise ValueError("EI external node stop did not prove quiescence")
    except (OSError, ValueError):
      self.monitor.issue("node_stop_unconfirmed")
      raise
    try:
      self._process.wait(timeout=2)
    except __import__("subprocess").TimeoutExpired:
      self._process.terminate()
      self._process.wait(timeout=2)
    self._directory.cleanup()
    self.monitor.logger.info("node_stopped")


class GatewayStage:
  """Admit attributed, bounded EOS records without opening a graph link."""

  def __init__(self, emit, run_id: str | None = None):
    self._emit = emit
    self._ready = True
    self._run_id = run_id
    self._latest_health = None

  def input(self, value):
    if not self._ready:
      raise ValueError("Gateway stage is stopped")
    port = value.get("port")
    data = value.get("payload", value.get("data"))
    if port in {"resource", "health", "result"}:
      if not isinstance(data, dict):
        raise ValueError("Gateway record must be an object")
      if data.get("owner") != "eos" or (
        self._run_id is not None and data.get("run_id") != self._run_id
      ):
        raise ValueError("Gateway record owner or run mismatch")
      source_time = data.get("source_time")
      if not isinstance(source_time, str):
        raise ValueError("Gateway record requires source time")
      try:
        observed = datetime.fromisoformat(source_time)
      except ValueError as exc:
        raise ValueError("Gateway source time is invalid") from exc
      age = SYSTEM_CLOCK.utc_now() - observed if observed.tzinfo else None
      if age is None or not timedelta(seconds=-1) <= age <= timedelta(seconds=300):
        raise ValueError("Gateway source time is stale or in the future")
      if len(json.dumps(data, allow_nan=False).encode()) > 65_536:
        raise ValueError("Gateway record exceeds byte bound")
    if port == "resource":
      self._emit({"port": "resource", "payload": data})
    elif port == "health":
      self._latest_health = data
      self._emit({"port": "health", "payload": data})
    elif port in ("gateway", "proposal"):
      pass  # fixed inputs, owner-internal
    elif port == "result":
      self._emit({"port": "result", "payload": data})
    else:
      raise ValueError(f"Gateway stage received unsupported port: {port!r}")

  def ready(self):
    return self._ready

  def stop(self):
    self._ready = False


class AdmissionStage:
  """Accept resource/hearing inputs and emit observations."""

  def __init__(self, emit):
    self._emit = emit
    self._ready = True

  def input(self, value):
    if not self._ready:
      raise ValueError("Admission stage is stopped")
    port = value.get("port")
    data = value.get("payload", value.get("data"))
    if port in ("resource", "hearing", "result"):
      if not isinstance(data, dict):
        raise ValueError("Admission requires attributed evidence")
      kind = data.get("kind")
      source = data.get("source")
      text = data.get("text")
      if (
        not isinstance(kind, str)
        or not kind
        or not isinstance(source, str)
        or not source
        or not isinstance(text, str)
        or not text
      ):
        raise ValueError("Admission requires kind, source and text")
      if len(text.encode()) > 4096:
        raise ValueError("Admission evidence is too large")
      observation = {"kind": kind, "source": source, "text": text, "raw": data}
      self._emit({"port": "observations", "payload": observation})
    else:
      raise ValueError(f"Admission stage received unsupported port: {port!r}")

  def ready(self):
    return self._ready

  def stop(self):
    self._ready = False


class QueueStage:
  """Select unique missions from a bounded local priority queue."""

  def __init__(self, emit, capacity: int = 8):
    if type(capacity) is not int or not 1 <= capacity <= 256:
      raise ValueError("mission capacity must be 1–256")
    self._emit = emit
    self._ready = True
    self._latest_selected = None
    self._capacity = capacity
    self._missions: dict[str, dict[str, Any]] = {}

  def input(self, value):
    if not self._ready:
      raise ValueError("Queue stage is stopped")
    port = value.get("port")
    data = value.get("payload", value.get("data"))
    if port == "intent":
      if not isinstance(data, dict):
        raise ValueError("Mission intent must be an object")
      mission_id = data.get("mission_id")
      mission_text = data.get("text")
      priority = data.get("priority", 0)
      if (
        not isinstance(mission_id, str)
        or not 1 <= len(mission_id) <= 128
        or not isinstance(mission_text, str)
        or not 1 <= len(mission_text) <= 4096
        or type(priority) is not int
        or not -100 <= priority <= 100
      ):
        raise ValueError("Mission intent ID, text or priority is invalid")
      if mission_id in self._missions or len(self._missions) >= self._capacity:
        raise ValueError("Duplicate mission ID or queue capacity exhausted")
      self._missions[mission_id] = {
        "mission_id": mission_id,
        "text": mission_text,
        "priority": priority,
      }
      selected = max(self._missions.values(), key=lambda item: item["priority"])
      if selected != self._latest_selected:
        self._latest_selected = selected.copy()
        self._emit({"port": "selected", "payload": selected.copy()})
    elif port == "result":
      if (
        not isinstance(data, dict)
        or data.get("mission_id") not in self._missions
        or data.get("state") not in {"completed", "failed", "cancelled"}
      ):
        raise ValueError("Mission result does not match a queued mission")
      del self._missions[data["mission_id"]]
      self._latest_selected = None
      self._emit({"port": "lifecycle", "payload": data})
      if self._missions:
        selected = max(self._missions.values(), key=lambda item: item["priority"])
        self._latest_selected = selected.copy()
        self._emit({"port": "selected", "payload": selected.copy()})
    else:
      raise ValueError(f"Queue stage received unsupported port: {port!r}")

  def ready(self):
    return self._ready

  def stop(self):
    self._ready = False
    self._missions.clear()


class PlannerStage:
  """Produce a bounded plan from a provider or explicitly abstain."""

  def __init__(
    self,
    emit,
    provider: Callable[[dict[str, Any], dict[str, Any]], dict[str, Any]] | None = None,
    verified_model: tuple[str, str] | None = None,
    max_steps: int = 8,
    deadline_ms: int = 1000,
  ):
    if (
      type(max_steps) is not int
      or not 1 <= max_steps <= 64
      or type(deadline_ms) is not int
      or not 1 <= deadline_ms <= 30_000
    ):
      raise ValueError("Planner max steps or deadline is invalid")
    if provider is not None:
      if verified_model is None or len(verified_model) != 2:
        raise ValueError("Planner provider requires exact verified model")
      path, digest = verified_model
      if (
        not Path(path).is_file()
        or hashlib.sha256(Path(path).read_bytes()).hexdigest() != digest
      ):
        raise ValueError("Planner verified model bytes changed or missing")
    self._emit = emit
    self._ready = True
    self._provider = provider
    self._verified_model = verified_model
    self._max_steps = max_steps
    self._deadline_ms = deadline_ms
    self._latest_selected = None
    self._latest_snapshot = None

  def input(self, value):
    if not self._ready:
      raise ValueError("Planner stage is stopped")
    port = value.get("port")
    data = value.get("payload", value.get("data"))
    if port == "selected":
      if (
        not isinstance(data, dict)
        or not isinstance(data.get("mission_id"), str)
        or not data["mission_id"]
      ):
        raise ValueError("Planner requires selected mission identity")
      self._latest_selected = data
    elif port == "snapshot":
      if not isinstance(data, dict) or not isinstance(data.get("text"), str):
        raise ValueError("Planner requires context text")
      if len(data["text"].encode()) > 65_536:
        raise ValueError("Planner context exceeds byte bound")
      self._latest_snapshot = data
    else:
      raise ValueError(f"Planner stage received unsupported port: {port!r}")

    if self._latest_selected is not None and self._latest_snapshot is not None:
      if self._provider is None:
        self._emit(
          {
            "port": "plan_state",
            "payload": {
              "state": "abstained",
              "reason": "missing_model",
            },
          }
        )
        return
      if self._verified_model is not None:
        path, digest = self._verified_model
        if (
          not Path(path).is_file()
          or hashlib.sha256(Path(path).read_bytes()).hexdigest() != digest
        ):
          raise ValueError("Planner verified model bytes changed or missing")
      started = SYSTEM_CLOCK.monotonic()
      result = self._provider(self._latest_selected, self._latest_snapshot)
      if (SYSTEM_CLOCK.monotonic() - started) * 1000 > self._deadline_ms:
        raise ValueError("Planner deadline exceeded")
      if (
        not isinstance(result, dict)
        or set(result) != {"plan_id", "steps", "proposal"}
        or not isinstance(result["plan_id"], str)
        or not result["plan_id"]
        or not isinstance(result["steps"], list)
        or not 1 <= len(result["steps"]) <= self._max_steps
        or not all(
          isinstance(step, str) and 1 <= len(step) <= 256 for step in result["steps"]
        )
      ):
        raise ValueError("Planner result is invalid or exceeds step bound")
      proposal = result["proposal"]
      if (
        not isinstance(proposal, dict)
        or not all(
          isinstance(proposal.get(key), str) and proposal[key]
          for key in ("backend", "device", "primitive", "version", "target_id")
        )
        or not isinstance(proposal.get("arguments"), dict)
        or not isinstance(proposal.get("expires_at"), str)
      ):
        raise ValueError("Planner proposal lacks target or expiry")
      try:
        expiry = datetime.fromisoformat(proposal["expires_at"])
      except ValueError as exc:
        raise ValueError("Planner proposal expiry is invalid") from exc
      if expiry.tzinfo is None or expiry <= SYSTEM_CLOCK.utc_now():
        raise ValueError("Planner proposal has expired")
      if len(json.dumps(result, allow_nan=False).encode()) > 65_536:
        raise ValueError("Planner output exceeds byte bound")
      self._emit({"port": "proposal", "payload": proposal})
      self._emit(
        {
          "port": "plan_state",
          "payload": {
            "state": "planned",
            "plan_id": result["plan_id"],
            "steps": len(result["steps"]),
          },
        }
      )

  def ready(self):
    return self._ready

  def stop(self):
    self._ready = False
