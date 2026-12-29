"""Persistent EI owner control endpoint over a private Unix socket."""

from __future__ import annotations

import hashlib
import json
import os
import re
import signal
import socket
import socketserver
import subprocess
import threading
import time
from copy import deepcopy
from pathlib import Path
from typing import TYPE_CHECKING, Any

from isos_foundation import FoundationError
from isos_foundation.identity import parse_id
from isos_foundation.transport import Channel, Kind, ProtocolError
from isos_foundation.transport import session as bridge_session
from isos_foundation.transport._contract import (
  FRAME_TIMEOUT_SECONDS,
  INPUT_LIMIT,
  SHM_THRESHOLD,
)
from pydantic import ValidationError

from ei.core.system.api import NodeBindings, OwnerCallback
from ei.core.system.builtins import create, definitions, owner_handler
from ei.core.system.extensions import validate_extensions
from ei.core.system.node_debug import NodeDebug
from ei.core.system.node_registry import load_registry
from ei.core.system.owner_logs import (
  NodeLogWriter,
  PortRateRecorder,
  _core_log,
  _read_core_logs,
  configure_owner_logging,
)
from ei.core.system.owner_processes import ProcessInventory
from ei.core.system.owner_transport import (
  HTTP_TIMEOUT_SECONDS,
  MAX_CONTROL_CONNECTIONS,
  MAX_REPLY_BYTES,
  _content_length,
  _HeaderTooLarge,
  _post_owner,
  _read_body,
  _read_head,
  _set_deadline,
  eos_route_node,
)
from ei.core.system.setup import (
  MAX_SETUP_INPUT_BYTES,
  SETUP_SCHEMA_VERSION,
  SetupDiagnostic,
  _input_sources,
  _setup_reply,
  _validate_setup_request,
)
from ei.reader_features import product_version

if TYPE_CHECKING:
  from ei.core.system.owner_bridge import _BridgeListener
  from ei.lib.node.connections import Connections
  from ei.lib.node.types import Node

BRIDGE_SHM_THRESHOLD = SHM_THRESHOLD


def _signal_group(pid: int, signum: int) -> None:
  try:
    os.killpg(pid, signum)
  except ProcessLookupError:
    pass


class _OwnerServer(socketserver.ThreadingMixIn, socketserver.UnixStreamServer):
  allow_reuse_address = False

  def __init__(self, socket_path: str, handler: type[_Handler]) -> None:
    self.control_guard = threading.Lock()
    self.control_clients: set[socket.socket] = set()
    self.control_closing = False
    super().__init__(socket_path, handler)
    self.node_logs: NodeLogWriter | None = None
    self.port_rates: PortRateRecorder | None = None
    self.processes = ProcessInventory()
    self.worker: subprocess.Popen[bytes] | None = None
    self.run_id: str | None = None
    self.session_id: str | None = None
    self.revision: str | None = None
    self.terminal: dict[str, Any] | None = None
    self.previous_runs: set[tuple[str, str]] = set()
    self.eos_owner_path: str | None = None
    self.eos_owner_instance_id: str | None = None
    self.eos_activation_path: str | None = None
    self.eos_sessions: dict[str, str] = {}
    self.activation_graph: dict[str, Any] | None = None
    self.mission_config: Path | None = None
    self.mission_data: Path | None = None
    self.mission_profile: dict[str, Any] = {}
    self.custom_nodes: dict[str, Node] = {}
    self.node_debug = NodeDebug()
    self.node_outputs: dict[str, list[dict[str, Any]]] = {}
    self.node_edges: dict[str, list[tuple[str, str, str]]] = {}
    self.publication_connections: Connections | None = None
    self.output_condition = threading.Condition()
    self.cross_inputs: dict[tuple[str, str], set[tuple[str, str]]] = {}
    self.cross_outputs: dict[str, list[tuple[str, str, str]]] = {}
    self.node_depth = threading.local()
    self.lifecycle_lock = threading.RLock()
    # Admission never holds this lock across node callbacks. Callback locks may
    # already be held by a publisher on another thread.
    self.sdk_emission_lock = threading.RLock()
    self.sdk_generation: object | None = None
    self.data_closed_run: tuple[str, str] | None = None
    self.bridge_channels_lock = threading.Lock()
    self.bridge_channels: dict[tuple[str, str, str], Channel] = {}
    self.bridge_opening: dict[tuple[str, str, str], threading.Event] = {}
    self.bridge: _BridgeListener | None = None

  def start_bridge(self) -> _BridgeListener:
    from ei.core.system.owner_bridge import _BridgeListener

    if self.bridge is None:
      self.bridge = _BridgeListener(self, str(self.server_address) + ".bridge")
    return self.bridge

  def process_request(self, request: Any, client_address: Any) -> None:
    # Partial requests cannot monopolize lifecycle dispatch or allocate an
    # unbounded number of handler threads. Domain mutation stays serialized.
    with self.control_guard:
      if self.control_closing or len(self.control_clients) >= MAX_CONTROL_CONNECTIONS:
        self.shutdown_request(request)
        return
      self.control_clients.add(request)
    try:
      super().process_request(request, client_address)
    except BaseException:
      with self.control_guard:
        self.control_clients.discard(request)
      raise

  def process_request_thread(self, request: Any, client_address: Any) -> None:
    try:
      super().process_request_thread(request, client_address)
    finally:
      with self.control_guard:
        self.control_clients.discard(request)

  def input_data(self, request: dict[str, Any]) -> tuple[int, dict[str, Any]]:
    """Admit one EOS→EI datum only on an authored, run-fenced EI input."""
    try:
      bridge_session.validate("owner_input", request)
    except ValueError:
      return 400, {"error": "invalid_node_input"}
    if set(request) != {
      "schema_version",
      "core",
      "op",
      "run_id",
      "revision",
      "node",
      "port",
      "payload",
      "source_node",
      "source_port",
    }:
      return 400, {"error": "invalid_node_input"}
    server = self
    if (
      request.get("run_id") != server.run_id
      or request.get("revision") != server.revision
      or (server.run_id, server.revision) == server.data_closed_run
    ):
      return 409, {"error": "run_identity_mismatch"}
    path, port, payload = (
      request.get("node"),
      request.get("port"),
      request.get("payload"),
    )
    if (
      not isinstance(path, str)
      or not isinstance(port, str)
      or not isinstance(payload, dict)
    ):
      return 400, {"error": "invalid_node_input"}
    if (
      (path, port) not in server.cross_inputs
      or path not in server.custom_nodes
      or (request.get("source_node"), request.get("source_port"))
      not in server.cross_inputs[(path, port)]
    ):
      return 422, {"error": "node_input_route_unavailable"}
    node = server.custom_nodes[path]
    try:
      if not node.ready():
        return 503, {"error": "node_unready"}
      server.node_outputs[path].clear()
      self.deliver_node_input(path, {"port": port, "payload": payload})
    except Exception:  # noqa: BLE001 -- untrusted node callbacks own only this request
      return 503, {"error": "node_input_failed"}
    outputs = []
    for output in server.node_outputs[path]:
      out_port = output.get("port")
      data = output.get("payload", output.get("data"))
      if isinstance(out_port, str) and isinstance(data, dict):
        outputs.append({"node": path, "output": {"port": out_port, "payload": data}})
    return 200, {
      "schema_version": 1,
      "core": "ei",
      "ok": True,
      "run_id": server.run_id,
      "revision": server.revision,
      "outputs": outputs,
    }

  def close_bridge_channels(self) -> None:
    with self.bridge_channels_lock:
      channels = list(self.bridge_channels.values())
      opening = list(self.bridge_opening.values())
      self.bridge_channels.clear()
      self.bridge_opening.clear()
    for channel in channels:
      self._close_bridge_channel(channel)
    for pending in opening:
      pending.set()

  @staticmethod
  def _close_bridge_channel(channel: Channel) -> None:
    # close() alone need not wake a different thread's blocked socket syscall.
    try:
      channel.socket.shutdown(socket.SHUT_RDWR)
    except OSError:
      pass
    channel.close()

  def _discard_bridge_channel(
    self, key: tuple[str, str, str], channel: Channel
  ) -> None:
    with self.bridge_channels_lock:
      pending = None
      if self.bridge_channels.get(key) is channel:
        self.bridge_channels.pop(key)
        pending = self.bridge_opening.pop(key, None)
    self._close_bridge_channel(channel)
    if pending is not None:
      pending.set()

  def _bridge_run_open(self, run_id: str, revision: str) -> bool:
    return (
      (run_id, revision) == (self.run_id, self.revision)
      and (run_id, revision) != self.data_closed_run
      and not self.control_closing
    )

  def post_eos_owner(
    self,
    path: str,
    route: str,
    request: dict[str, Any],
    *,
    timeout: float | None = None,
  ) -> tuple[int, dict[str, Any]]:
    destination = self.eos_sessions.get(path)
    if destination is not None:
      request = {**request, "core_session_id": destination}
    status, reply = (
      _post_owner(path, route, request)
      if timeout is None
      else _post_owner(path, route, request, timeout=timeout)
    )
    if (
      destination is not None
      and reply.get("ok") is True
      and reply.pop("core_session_id", None) != destination
    ):
      raise ValueError("EOS returned a stale core session")
    return status, reply

  def post_input(
    self, owner_path: str, request: dict[str, Any]
  ) -> tuple[int, dict[str, Any]]:
    """Use the negotiated data lane; never replay an uncertain submission."""
    run_id, revision = self.run_id, self.revision
    if run_id is None or revision is None:
      raise ValueError("no bridge run selected")
    payload = json.dumps(request, ensure_ascii=False, separators=(",", ":")).encode()
    if len(payload) > INPUT_LIMIT:
      raise ValueError("bridge owner input exceeds configured bounds")
    pair = bridge_session.peer_pair(self.session_id, self.eos_sessions.get(owner_path))
    key = owner_path, run_id, revision
    with self.bridge_channels_lock:
      if not self._bridge_run_open(run_id, revision):
        raise ProtocolError("bridge run admission closed")
      channel = self.bridge_channels.get(key)
      opening = self.bridge_opening.get(key)
      creator = channel is None
      if channel is None:
        connection = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        connection.settimeout(FRAME_TIMEOUT_SECONDS)
        channel = Channel(
          connection,
          expected_uid=os.geteuid(),
          max_payload=MAX_REPLY_BYTES,
          frame_timeout=FRAME_TIMEOUT_SECONDS,
        )
        opening = threading.Event()
        self.bridge_channels[key] = channel
        self.bridge_opening[key] = opening
    if creator:
      try:
        try:
          channel.socket.connect(owner_path + ".bridge")
        except FileNotFoundError:
          raise ProtocolError("EOS bridge unavailable") from None
        with channel.handshake(
          bridge_session.with_peer_pair(
            bridge_session.hello("ei", "eos", run_id, revision), pair
          )
        ) as hello:
          metadata = hello.metadata_object()
          ack_pair = bridge_session.read_peer_pair("hello_ack", metadata)
          if (
            hello.kind != Kind.ACK
            or len(hello.payload) != 0
            or ack_pair != bridge_session.reverse_pair(pair)
            or metadata
            != bridge_session.with_peer_pair(
              bridge_session.hello_ack("eos", run_id, revision), ack_pair
            )
          ):
            raise ProtocolError("invalid EOS bridge hello")
        with self.bridge_channels_lock:
          if self.bridge_channels.get(key) is not channel or not self._bridge_run_open(
            run_id, revision
          ):
            raise ProtocolError("bridge run admission closed")
          self.bridge_opening.pop(key, None)
        assert opening is not None
        opening.set()
      except BaseException:
        self._discard_bridge_channel(key, channel)
        raise
    elif opening is not None and not opening.wait(FRAME_TIMEOUT_SECONDS):
      raise TimeoutError("bridge handshake deadline exceeded")
    with self.bridge_channels_lock:
      if self.bridge_channels.get(key) is not channel or not self._bridge_run_open(
        run_id, revision
      ):
        raise ProtocolError("bridge session closed")
    try:
      with channel.request(
        {"run_id": run_id, "revision": revision},
        payload,
        shm_threshold=BRIDGE_SHM_THRESHOLD,
      ) as response:
        metadata = response.metadata_object()
        bridge_session.validate("reply", metadata)
        status = metadata.get("status")
        if response.kind != Kind.ACK or type(status) is not int:
          raise ProtocolError("invalid EOS bridge reply")
        reply = json.loads(bytes(response.payload))
        if not isinstance(reply, dict):
          raise ProtocolError("invalid EOS bridge reply payload")
        return status, reply
    except BaseException:
      self._discard_bridge_channel(key, channel)
      raise

  def deliver_node_input(self, path: str, envelope: dict[str, Any]) -> None:
    from ei.lib.node.runtime import Runtime

    node = self.custom_nodes[path]
    node.input(envelope)
    rates = self.port_rates
    port = envelope.get("port")
    if rates is not None and isinstance(port, str) and not isinstance(node, Runtime):
      rates.observe(path, "input", port)

  def emit_node(self, path: str, value: dict[str, Any]) -> None:
    depth = getattr(self.node_depth, "value", 0)
    if depth >= 64:
      raise ValueError("EI node route depth exceeded")
    self.node_debug.publish(path, value)
    with self.output_condition:
      self.node_outputs[path].append(value)
      self.output_condition.notify_all()
    output = value.get("port")
    rates = self.port_rates
    if rates is not None and isinstance(output, str):
      rates.observe(path, "output", output)
    data = value.get("payload", value.get("data"))
    if not isinstance(output, str) or not isinstance(data, (dict, str)):
      return
    self.node_depth.value = depth + 1
    try:
      delivery_error: ValueError | None = None
      connections = self.publication_connections
      if connections is not None and path in connections.nodes:
        try:
          connections.deliver(path, output, data)
        except ValueError as error:
          delivery_error = error
      # The local SDK admits canonical scalar ports. Legacy and EOS carriers
      # still require object envelopes and get no additional routes here.
      if isinstance(data, str):
        if delivery_error is not None:
          raise delivery_error
        return
      for target, input_name, output_name in self.node_edges.get(path, []):
        if output == output_name:
          try:
            self.deliver_node_input(target, {"port": input_name, "payload": data})
          except Exception as error:  # noqa: BLE001 -- the destination owns its callback failure
            delivery_error = ValueError("EI destination rejected node route")
            delivery_error.__cause__ = error
      if delivery_error is not None:
        raise delivery_error
      for target, input_name, output_name in self.cross_outputs.get(path, []):
        if output != output_name:
          continue
        owner_path = self.eos_owner_path
        target_path = eos_route_node(target, self.eos_owner_instance_id)
        if owner_path is None or self.run_id is None or self.revision is None:
          raise ValueError("EOS owner route is unavailable")
        status, reply = self.post_input(
          owner_path,
          {
            "schema_version": 1,
            "core": "eos",
            "op": "input",
            "run_id": self.run_id,
            "revision": self.revision,
            "node": target_path,
            "port": input_name,
            "source_node": path,
            "source_port": output,
            "payload": data,
          },
        )
        if (
          status != 200
          or reply.get("ok") is not True
          or reply.get("run_id") != self.run_id
          or reply.get("revision") != self.revision
        ):
          raise ValueError("EOS owner rejected node route")
    finally:
      self.node_depth.value = depth

  def wait_output(self, path: str, port: str, payload: dict[str, Any]) -> bool:
    """Wait for a concrete legacy receipt without making graph delivery recursive."""
    from ei.lib.node.runtime import Runtime

    node = self.custom_nodes.get(path)
    if not isinstance(node, Runtime):
      return False
    deadline = time.monotonic() + node.publication_timeout
    with self.output_condition:
      while not any(
        value.get("port") == port and value.get("payload", value.get("data")) == payload
        for value in self.node_outputs.get(path, [])
      ):
        if not node.ready() or time.monotonic() >= deadline:
          return False
        self.output_condition.wait(min(0.05, deadline - time.monotonic()))
      return True

  def start_nodes(
    self,
    graph: dict[str, Any],
    packages: list[dict[str, Any]],
    run_id: str,
    revision: str,
    cross_edges: list[dict[str, Any]] | None = None,
    registry: dict[str, dict[str, Any]] | None = None,
    config_root: Path | None = None,
  ) -> None:
    from ei.lib.config import load_environment_prompt
    from ei.lib.node.connections import Connection, Connections
    from ei.lib.node.runtime import Reject, Runtime
    from ei.lib.node.types import NodeContext

    environment = (
      load_environment_prompt(config_root) if config_root is not None else None
    )
    if registry is None:
      registry = load_registry(packages)
    builtin_definitions = definitions()
    self.node_debug = NodeDebug()
    rates = PortRateRecorder() if self.node_logs is not None else None
    self.port_rates = rates
    generation = object()
    with self.sdk_emission_lock:
      self.sdk_generation = generation
    pending_emissions: list[tuple[str, dict[str, Any]]] = []
    pending_counts: dict[str, int] = {}
    pending_bytes: dict[str, int] = {}
    emission_open = False

    def sdk_emit(path: str, value: dict[str, Any]) -> None:
      with self.sdk_emission_lock:
        if getattr(
          self, "sdk_generation", None
        ) is not generation or self.data_closed_run == (run_id, revision):
          raise Reject("SDK run emission is closed")
        if not emission_open:
          source_node = self.custom_nodes.get(path)
          if not isinstance(source_node, Runtime):
            raise Reject("SDK startup publisher is unavailable")
          size = len(
            json.dumps(value, ensure_ascii=False, separators=(",", ":")).encode()
          )
          if (
            pending_counts.get(path, 0) >= source_node.execution.queue_capacity
            or pending_bytes.get(path, 0) + size > source_node.execution.queue_bytes
          ):
            raise Reject("SDK startup publication capacity exceeded")
          pending_emissions.append((path, value))
          pending_counts[path] = pending_counts.get(path, 0) + 1
          pending_bytes[path] = pending_bytes.get(path, 0) + size
          return
      dispatch(path, value)

    def dispatch(path: str, value: dict[str, Any]) -> None:
      # This delivery was admitted before the fence. Runtime.stop waits for
      # its publisher/handler to leave; the fence rejects every later emit.
      try:
        self.emit_node(path, value)
      except (EOFError, OSError, ValueError, ProtocolError) as error:
        reason = (
          str(error) if isinstance(error, ValueError) else "EOS owner route failed"
        )
        raise Reject(reason) from error
      finally:
        history = self.node_outputs.get(path)
        if history is not None and len(history) > 256:
          del history[:-256]

    def inputs_for(path: str) -> dict[str, Any]:
      parts = path.split("/")
      if len(parts) != 4 or parts[0] != "ei":
        raise ValueError(f"Expected an EI node path: {path}")
      _, layer, group, name = parts
      try:
        instance = graph["cores"]["ei"]["layers"][layer]["groups"][group]["nodes"][name]
      except KeyError as error:
        raise ValueError(f"Unknown EI node path: {path}") from error
      return deepcopy(instance.get("inputs", {}))

    resource_paths: dict[str, dict[str, Path]] = {}
    if self.mission_config is not None:
      resources = {"config_file": self.mission_config}
      if self.mission_data is not None:
        resources["data_dir"] = self.mission_data
      resource_paths["mission_memory_v1"] = resources

    publication_edges = []
    for layer_id, layer in graph["cores"]["ei"]["layers"].items():
      for group_id, group in layer["groups"].items():
        for node_id, instance in group["nodes"].items():
          spec = registry[instance["node_type"]]
          validate_extensions(spec, instance.get("settings", {}))
          built_in = instance["node_type"] in builtin_definitions
          implementation = spec.get("implementation", {})
          path = f"ei/{layer_id}/{group_id}/{node_id}"
          self.node_outputs[path] = []
          self.node_debug.register(path, instance, spec)
          configured_instance = instance
          if spec.get("extensions") and not instance.get("settings", {}).get(
            "private_profile"
          ):
            defaults = {
              field["name"]: field["default"]
              for field in spec.get("settings", [])
              if "default" in field
            }
            configured_instance = {
              **instance,
              "settings": {**defaults, **instance.get("settings", {})},
            }
          config = {
            "instance": configured_instance,
            "run_id": run_id,
            "revision": revision,
          }
          emit = lambda value, path=path: self.emit_node(path, value)
          diagnostics = self.node_logs.bind(path, run_id) if self.node_logs else None
          if rates is not None and diagnostics is not None:
            rates.register(path, spec, diagnostics)
          self.processes.mark(path, "starting")
          if built_in:
            self.custom_nodes[path] = create(
              builtin_definitions[instance["node_type"]],
              NodeContext(
                configured_instance,
                run_id,
                revision,
                diagnostics,
                environment,
                path=path,
                inputs_for=inputs_for,
                resource_paths={
                  dependency: paths.copy()
                  for dependency, paths in resource_paths.items()
                  if f"owner_dependency_v1:{dependency}" in spec.get("capabilities", [])
                },
                record_input=(
                  None
                  if rates is None
                  else lambda port, path=path: rates.observe(path, "input", port)
                ),
              ),
              lambda value, path=path: sdk_emit(path, value),
              autostart=False,
            )
          elif implementation["kind"] == "native_plugin":
            from ei.core.system.node_runtime import NativeNode

            self.custom_nodes[path] = NativeNode(
              spec["_package_root"],
              implementation,
              config,
              emit,
              diagnostics=diagnostics,
            )
          else:
            from ei.core.system.node_runtime import ExternalNode

            self.custom_nodes[path] = ExternalNode(
              spec["_package_root"],
              spec["_entrypoint"],
              config,
              emit,
              diagnostics=diagnostics,
              adapter=implementation["lifecycle_adapter"],
              on_spawn=lambda pid, path=path: self.processes.mark(
                path, "starting", pid
              ),
            )
    for layer_id, layer in graph["cores"]["ei"]["layers"].items():
      for group_id, group in layer["groups"].items():
        for node_id, instance in group["nodes"].items():
          target = f"ei/{layer_id}/{group_id}/{node_id}"
          if target not in self.custom_nodes:
            continue
          for input_name, binding in instance.get("inputs", {}).items():
            for link in _input_sources(binding):
              source = link["node"]
              if source in self.custom_nodes:
                if isinstance(self.custom_nodes[source], Runtime) and isinstance(
                  self.custom_nodes[target], Runtime
                ):
                  destination = self.custom_nodes[target]
                  assert isinstance(destination, Runtime)
                  if destination.compiled.inputs[input_name].action_client:
                    continue
                  publication_edges.append(
                    Connection(source, link["output"], target, input_name)
                  )
                else:
                  self.node_edges.setdefault(source, []).append(
                    (target, input_name, link["output"])
                  )
              elif (
                source.startswith("eos/")
                and instance["node_type"] not in builtin_definitions
              ):
                self.cross_inputs.setdefault((target, input_name), set()).add(
                  (source, link["output"])
                )

    for edge in cross_edges or []:
      if not isinstance(edge, dict) or set(edge) != {
        "source",
        "output",
        "target",
        "input",
      }:
        raise ValueError("invalid EI to EOS edge declaration")
      source, output, target, input_name = (
        edge[key] for key in ("source", "output", "target", "input")
      )
      if (
        not all(
          isinstance(value, str) for value in (source, output, target, input_name)
        )
        or source not in self.custom_nodes
        or source not in self.node_outputs
        or not target.startswith("eos/")
      ):
        raise ValueError("EI to EOS edge is not bound to a live node")
      source_type = _type_at_path(graph, source)
      if source_type is None:
        raise ValueError("EI to EOS source type is unavailable")
      sdk_delivery = (
        isinstance(self.custom_nodes[source], Runtime)
        and f"owner_bridge_output_v1:{output}"
        in registry[source_type].get("capabilities", [])
        and any(
          port.get("name") == output and port.get("transport") == "unix_socket"
          for port in registry[source_type].get("outputs", [])
        )
      )
      if source_type in builtin_definitions and not sdk_delivery:
        continue  # Legacy owner-managed delivery retains its existing boundary.
      self.cross_outputs.setdefault(source, []).append((target, input_name, output))

    self.publication_connections = Connections(
      {
        path: node
        for path, node in self.custom_nodes.items()
        if isinstance(node, Runtime)
      },
      publication_edges,
    )
    if rates is not None:
      rates.start()
    for path, node in self.custom_nodes.items():
      self.processes.mark(path, "starting")
      if isinstance(node, Runtime):
        node.bind_owner(NodeBindings(self, node, path))
        node.start()
      if not node.ready():
        self.processes.mark(path, "failed")
        raise ValueError("EI node is not ready")
      self.processes.mark(path, "ready")
    while True:
      with self.sdk_emission_lock:
        if not pending_emissions:
          emission_open = True
          break
        batch = pending_emissions[:]
        pending_emissions.clear()
        pending_counts.clear()
        pending_bytes.clear()
      for path, value in batch:
        dispatch(path, value)

  def fence_sdk_emissions(self, run: tuple[str, str] | None = None) -> None:
    """Close SDK admission atomically, without waiting on arbitrary callbacks."""
    with self.sdk_emission_lock:
      self.sdk_generation = None
      if self.publication_connections is not None:
        self.publication_connections.close()
      if run is not None:
        self.data_closed_run = run

  def stop_nodes(self) -> list[str]:
    """Attempt every Stop and retain unproven instances for a later retry."""
    rates, self.port_rates = self.port_rates, None
    if rates is not None:
      rates.close()
    failed = []
    for path, node in reversed(list(self.custom_nodes.items())):
      try:
        node.stop()
      except Exception:  # noqa: BLE001 -- retain every unconfirmed lifecycle resource
        failed.append(path)
      else:
        self.custom_nodes.pop(path, None)
        if self.run_id is not None:
          self.processes.mark(path, "stopped")
    return failed

  def node_health(self) -> dict[str, object]:
    """Read cached node health without calling package code or worker RPC."""
    from ei.lib.node.runtime import Runtime

    unavailable = 0
    paths: list[str] = []
    for path, node in sorted(self.custom_nodes.items()):
      if isinstance(node, Runtime):
        ready = node.ready()
      else:
        status_ready = getattr(node, "status_ready", None)
        ready = not callable(status_ready) or status_ready()
      if not ready:
        unavailable += 1
        if len(paths) < 32:
          paths.append(path)
    return {
      "total": len(self.custom_nodes),
      "unavailable": unavailable,
      "unavailable_paths": paths,
    }

  def server_close(self) -> None:
    with self.control_guard:
      self.control_closing = True
      for client in self.control_clients:
        try:
          client.shutdown(socket.SHUT_RDWR)
        except OSError:
          pass
    with self.lifecycle_lock:
      bridge, self.bridge = self.bridge, None
    try:
      if bridge is not None:
        bridge.close()
      with self.lifecycle_lock:
        self.close_bridge_channels()
        self._close_nodes()
    finally:
      if self.node_logs is not None:
        self.node_logs.close()
      super().server_close()

  def _close_nodes(self) -> None:
    self.fence_sdk_emissions()
    self.stop_nodes()
    self.node_edges.clear()
    self.cross_inputs.clear()
    self.cross_outputs.clear()
    if self.worker is not None and self.worker.poll() is None:
      # A local owner signal takes the same graceful worker stop lane as the
      # normal Stop request, regardless of the saved run identity.
      _signal_group(self.worker.pid, signal.SIGINT)
      try:
        self.worker.wait(timeout=5)
      except subprocess.TimeoutExpired:
        _signal_group(self.worker.pid, signal.SIGTERM)
        try:
          self.worker.wait(timeout=2)
        except subprocess.TimeoutExpired:
          _signal_group(self.worker.pid, signal.SIGKILL)
          self.worker.wait(timeout=2)


class _Handler(socketserver.StreamRequestHandler):
  def setup(self) -> None:
    super().setup()
    self.deadline = time.monotonic() + HTTP_TIMEOUT_SECONDS
    _set_deadline(self.connection, self.deadline)

  def _reply(self, status: int, value: dict[str, Any]) -> None:
    body = json.dumps(value, ensure_ascii=False, separators=(",", ":")).encode()
    if len(body) > MAX_REPLY_BYTES:
      status, body = 500, b'{"error":"response_too_large"}'
    reason = {
      200: "OK",
      400: "Bad Request",
      409: "Conflict",
      404: "Not Found",
      405: "Method Not Allowed",
      411: "Length Required",
      413: "Payload Too Large",
      422: "Unprocessable Content",
      431: "Request Header Fields Too Large",
      501: "Not Implemented",
      503: "Service Unavailable",
    }.get(status, "Internal Server Error")
    _set_deadline(self.connection, self.deadline)
    self.wfile.write(
      f"HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\n"
      f"Content-Length: {len(body)}\r\nConnection: close\r\n\r\n".encode()
    )
    _set_deadline(self.connection, self.deadline)
    self.wfile.write(body)
    self.wfile.flush()

  def handle(self) -> None:
    try:
      self._handle()
    except (OSError, TimeoutError, UnicodeError):
      return

  def _handle(self) -> None:
    try:
      head, prefix = _read_head(self.connection, self.deadline)
    except _HeaderTooLarge:
      return self._reply(431, {"error": "headers_too_large"})
    except ValueError:
      return self._reply(400, {"error": "invalid_http"})
    lines = head.decode("ascii").split("\r\n")
    parts = lines[0].split()
    if len(parts) != 3 or parts[2] != "HTTP/1.1":
      return self._reply(400, {"error": "invalid_http"})
    method, path, _ = parts
    headers: dict[str, str] = {}
    for line in lines[1:]:
      if not line:
        continue
      if ":" not in line:
        return self._reply(400, {"error": "invalid_header"})
      name, value = line.split(":", 1)
      key = name.lower()
      if key in headers:
        return self._reply(400, {"error": "duplicate_header"})
      headers[key] = value.strip()
    if "transfer-encoding" in headers:
      return self._reply(400, {"error": "transfer_encoding_unsupported"})
    if method == "GET" and path == "/v1/setup-identity":
      return self._reply(200, {"core": "ei", "version": product_version()})
    if method == "GET" and path == "/v1/processes":
      server: _OwnerServer = self.server  # type: ignore[assignment]
      return self._reply(200, server.processes.snapshot())
    if method == "GET" and path == "/v1/health":
      server: _OwnerServer = self.server  # type: ignore[assignment]
      inventory = server.processes.snapshot()
      if inventory["launching"]:
        return self._reply(
          200,
          {
            **inventory,
            "state": "starting",
            "run_id": None,
            "revision": None,
            "setup_schema_version": SETUP_SCHEMA_VERSION,
          },
        )
      self._acquire_lifecycle(server)
      try:
        worker = server.worker
        state = (
          "idle"
          if worker is None
          else ("running" if worker.poll() is None else "exited")
        )
        if state == "running" and server.node_health()["unavailable"]:
          state = "degraded"
        health = {
          "schema_version": 1,
          "core": "ei",
          "state": state,
          "run_id": server.run_id,
          "session_id": server.session_id,
          "data_session_version": bridge_session.PEER_SESSION_VERSION,
          "revision": server.revision,
          "setup_schema_version": SETUP_SCHEMA_VERSION,
          "processes": inventory["processes"],
        }
      finally:
        server.lifecycle_lock.release()
      return self._reply(200, health)
    if method == "GET" and path.startswith("/v1/logs"):
      log_prefix = "/v1/logs?after="
      cursor = path.removeprefix(log_prefix) if path.startswith(log_prefix) else ""
      if not cursor.isascii() or not cursor.isdecimal() or len(cursor) > 20:
        return self._reply(400, {"error": "invalid_log_cursor"})
      try:
        return self._reply(200, _read_core_logs(int(cursor)))
      except OSError:
        return self._reply(503, {"error": "owner_logs_unavailable"})
    if method != "POST":
      return self._reply(405, {"error": "method_not_allowed"})
    try:
      length = _content_length(headers, MAX_SETUP_INPUT_BYTES)
    except KeyError:
      return self._reply(411, {"error": "length_required"})
    except ValueError:
      return self._reply(400, {"error": "invalid_length"})
    except OverflowError:
      return self._reply(413, {"error": "request_too_large"})
    try:
      body = _read_body(self.connection, prefix, length, self.deadline)
    except ValueError:
      return self._reply(400, {"error": "truncated_body"})
    if path == "/v1/apply":
      return self._reply(
        501,
        {
          "schema_version": 1,
          "core": "ei",
          "ok": False,
          "error": "lifecycle_handoff_unavailable",
        },
      )
    op = path.removeprefix("/v1/")
    if path not in {
      "/v1/identity",
      "/v1/catalog",
      "/v1/options",
      "/v1/validate",
      "/v1/render",
      "/v1/run",
      "/v1/stop",
      "/v1/status",
      "/v1/activate",
      "/v1/result",
      "/v1/node-input",
      "/v1/debug-endpoint",
      "/v1/debug-capabilities",
      "/v1/debug-read",
      "/v1/debug-pub",
      "/v1/model-monitor",
      "/v1/text-input",
    }:
      return self._reply(404, {"error": "not_found"})
    try:
      request = json.loads(body)
    except (ValueError, UnicodeDecodeError):
      return self._reply(400, {"error": "invalid_json"})
    if (
      not isinstance(request, dict)
      or request.get("schema_version") != 1
      or request.get("core") != "ei"
      or request.get("op") != op
    ):
      return self._reply(400, {"error": "invalid_envelope"})
    server: _OwnerServer = self.server  # type: ignore[assignment]
    self._acquire_lifecycle(server)
    try:
      if server.control_closing:
        return
      data_session = None
      if op not in {
        "identity",
        "catalog",
        "options",
        "validate",
        "render",
        "run",
        "status",
        "stop",
      }:
        if "core_session_id" in request:
          data_session = request.pop("core_session_id")
          if not isinstance(data_session, str):
            return self._reply(400, {"error": "invalid_core_session"})
        if data_session != server.session_id:
          return self._reply(409, {"error": "core_session_mismatch"})
      result = (
        server.node_debug.admit(server, request)
        if op == "debug-endpoint"
        else self._dispatch_runtime(op, request)
      )
    finally:
      server.lifecycle_lock.release()
    if result is not None:
      status, reply = result() if callable(result) else result
      if data_session is not None and reply.get("ok") is True:
        reply = {**reply, "core_session_id": data_session}
      return self._reply(status, reply)
    request["schema_version"] = SETUP_SCHEMA_VERSION
    try:
      reply = _setup_reply(_validate_setup_request(request))
    except SetupDiagnostic as exc:
      reply = {
        "schema_version": SETUP_SCHEMA_VERSION,
        "ok": False,
        "diagnostics": [
          {"path": exc.path, "code": exc.code, "message": str(exc)[:512]}
        ],
        "files": [],
      }
    except (ValidationError, TypeError, ValueError) as exc:
      reply = {
        "schema_version": SETUP_SCHEMA_VERSION,
        "ok": False,
        "diagnostics": [
          {"path": "$", "code": "invalid_input", "message": str(exc)[:512]}
        ],
        "files": [],
      }
    return self._reply(200 if reply["ok"] else 422, reply)

  def _acquire_lifecycle(self, server: _OwnerServer) -> None:
    remaining = self.deadline - time.monotonic()
    if remaining <= 0 or not server.lifecycle_lock.acquire(timeout=remaining):
      raise TimeoutError("owner lifecycle deadline exceeded")

  def _dispatch_runtime(
    self, op: str, request: dict[str, Any]
  ) -> tuple[int, dict[str, Any]] | None:
    if op in {"run", "stop", "status"}:
      return self._lifecycle(op, request)
    server: _OwnerServer = self.server  # type: ignore[assignment]
    if op in {"text-input", "model-monitor", "activate", "result"}:
      binding = owner_handler(op)
      if binding is None:
        error = {
          "text-input": "text_input_unavailable",
          "model-monitor": "model_monitor_unavailable",
          "activate": "activation_path_invalid",
          "result": "activation_path_invalid",
        }[op]
        return 422, {"error": error}
      node_type, handler = binding
      owner = OwnerCallback(
        server,
        node_type,
        path=request.get("node") if op in {"model-monitor", "text-input"} else None,
        source=request.get("source_node") if op == "activate" else None,
        eos_operation=op if op in {"activate", "result"} else None,
      )
      if op == "activate":
        return handler(request, owner, log=_core_log)
      return handler(request, owner)
    if op in {"debug-capabilities", "debug-read", "debug-pub"}:
      return server.node_debug.request(server, request)
    if op == "node-input":
      return self._node_input(request)
    return None

  def _lifecycle(self, op: str, request: dict[str, Any]) -> tuple[int, dict[str, Any]]:
    run_id = request.get("run_id")
    revision = request.get("revision")
    if (
      not isinstance(run_id, str)
      or not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]{0,127}", run_id)
      or not isinstance(revision, str)
      or not re.fullmatch(r"[0-9a-f]{64}", revision)
    ):
      return 400, {"error": "invalid_run_identity"}
    server: _OwnerServer = self.server  # type: ignore[assignment]
    session_id = request.get("session_id")
    session_field: dict[str, str] = {}
    if "session_id" in request:
      if not isinstance(session_id, str):
        return 400, {"error": "invalid_core_session"}
      try:
        parse_id(session_id)
      except FoundationError:
        return 400, {"error": "invalid_core_session"}
      session_field = {"session_id": session_id}
    if op != "run" and session_id != server.session_id:
      return 409, {"error": "core_session_mismatch"}
    if op == "run":
      if server.run_id is not None:
        _core_log(
          "warn", "Run rejected: owner already has a selected run", run_id=run_id
        )
        return 409, {"error": "owner_run_already_selected"}
      if (run_id, revision) in server.previous_runs:
        return 409, {"error": "stale_run_identity"}
      launch = request.get("launch")
      if not isinstance(launch, dict) or set(launch) != {"sha256", "args", "env"}:
        return 400, {"error": "invalid_launch"}
      args, env = launch["args"], launch["env"]
      if (
        not isinstance(args, list)
        or len(args) > 64
        or any(
          not isinstance(arg, str) or len(arg) > 1024 or "\x00" in arg for arg in args
        )
        or not isinstance(env, dict)
        or len(env) > 64
        or any(
          not isinstance(key, str)
          or not re.fullmatch(r"[A-Z][A-Z0-9_]{0,63}", key)
          or not isinstance(value, str)
          or len(value) > 4096
          or "\x00" in value
          for key, value in env.items()
        )
      ):
        return 400, {"error": "invalid_launch"}
      setup = {
        key: request.get(key) for key in ("revision", "graph", "endpoints", "packages")
      }
      setup.update(
        {"schema_version": SETUP_SCHEMA_VERSION, "core": "ei", "op": "validate"}
      )
      try:
        verified = _setup_reply(_validate_setup_request(setup))
      except (SetupDiagnostic, ValidationError, TypeError, ValueError):
        return 422, {"error": "owner_graph_rejected"}
      if not verified["ok"]:
        return 422, {"error": "owner_graph_rejected"}
      endpoints = request.get("endpoints")
      if not isinstance(endpoints, dict):
        return 400, {"error": "invalid_owner_endpoints"}
      mission = endpoints.get("mission")
      server.mission_profile = {}
      server.mission_config = None
      server.mission_data = None
      if mission is not None:
        if (
          not isinstance(mission, dict)
          or set(mission) != {"config", "data", "profile"}
          or any(
            not isinstance(mission[key], str) or not Path(mission[key]).is_absolute()
            for key in ("config", "data")
          )
          or not isinstance(mission["profile"], dict)
        ):
          return 400, {"error": "invalid_mission_resources"}
        server.mission_config = Path(mission["config"])
        server.mission_data = Path(mission["data"])
        server.mission_profile = mission["profile"]
      cross_edges = endpoints.get("ei_to_eos_edges", [])
      if not isinstance(cross_edges, list):
        return 400, {"error": "invalid_ei_to_eos_edges"}
      eos_owner = endpoints.get("eos_owner")
      if cross_edges and eos_owner is None:
        return 400, {"error": "missing_eos_owner_endpoint"}
      eos_path = None
      eos_instance_id = None
      eos_activation_path = None
      eos_sessions: dict[str, str] = {}
      if eos_owner is not None:
        if not isinstance(eos_owner, dict):
          return 400, {"error": "invalid_eos_owner_endpoint"}
        eos_path = eos_owner.get("path")
        eos_instance_id = eos_owner.get("instance_id")
        if (
          eos_owner.get("transport") != "uds"
          or not isinstance(eos_path, str)
          or not Path(eos_path).is_absolute()
          or (
            eos_instance_id is not None
            and (
              not isinstance(eos_instance_id, str)
              or re.fullmatch(r"[A-Za-z0-9_-]{1,48}", eos_instance_id) is None
            )
          )
        ):
          return 400, {"error": "invalid_eos_owner_endpoint"}
        if session_id is not None:
          try:
            pair = bridge_session.peer_pair(session_id, eos_owner.get("session_id"))
          except ValueError:
            return 400, {"error": "invalid_eos_owner_session"}
          if pair:
            eos_sessions[eos_path] = pair[1]
        if eos_instance_id is not None:
          binding = owner_handler("activation_eos_path")
          if binding is not None:
            _, select_path = binding
            eos_activation_path = select_path(
              request["graph"], endpoints, eos_instance_id, eos_path
            )
      directory = Path(
        os.environ.get("ISOS_EI_BIN_DIR", Path(__file__).parents[2] / "bin")
      )
      program = directory / "ei"
      try:
        digest = hashlib.sha256(program.read_bytes()).hexdigest()
      except OSError:
        return 503, {"error": "owner_worker_unavailable"}
      if launch["sha256"] != digest:
        return 422, {"error": "worker_digest_mismatch"}
      if env.get("ISOS_RUN_ID", run_id) != run_id:
        return 422, {"error": "worker_run_identity_mismatch"}
      graph = request["graph"]
      # Use the same registry as node construction to classify actual subprocesses.
      try:
        registry = load_registry(request["packages"])
      except (OSError, TypeError, ValueError):
        return 422, {"error": "owner_graph_rejected"}
      targets = [
        (
          f"ei/{layer_id}/{group_id}/{node_id}",
          "process"
          if registry[instance["node_type"]].get("implementation", {}).get("kind")
          == "external"
          else "node",
        )
        for layer_id, layer in graph["cores"]["ei"]["layers"].items()
        for group_id, group in layer["groups"].items()
        for node_id, instance in group["nodes"].items()
      ]
      server.processes.begin([("ei-runtime", "process"), *targets])
      server.processes.mark("ei-runtime", "starting")
      try:
        worker = subprocess.Popen(
          [str(program), *args, "--managed", "--health-only"],
          env={**os.environ, **env, "ISOS_RUN_ID": run_id},
          stdin=subprocess.DEVNULL,
          stdout=subprocess.DEVNULL,
          stderr=subprocess.DEVNULL,
          start_new_session=True,
        )
      except OSError:
        server.processes.finish(False)
        _core_log("error", "Run failed: EI worker unavailable", run_id=run_id)
        return 503, {"error": "owner_worker_unavailable"}
      server.worker, server.run_id, server.revision, server.terminal = (
        worker,
        run_id,
        revision,
        None,
      )
      server.session_id = session_id
      server.processes.mark("ei-runtime", "ready", worker.pid)
      server.data_closed_run = None
      server.eos_owner_path = eos_path
      server.eos_owner_instance_id = eos_instance_id
      server.eos_activation_path = eos_activation_path
      server.eos_sessions = eos_sessions
      server.activation_graph = request["graph"]
      try:
        if server.node_logs is None:
          try:
            server.node_logs = NodeLogWriter()
          except (OSError, ValueError, RuntimeError):
            # Logging is observational and cannot veto deployment Run.
            pass
        server.start_bridge()
        server.start_nodes(
          request["graph"],
          request["packages"],
          run_id,
          revision,
          cross_edges,
          registry,
          config_root=Path(env["EI_ETC"]) if "EI_ETC" in env else None,
        )
      except Exception:  # noqa: BLE001 -- author lifecycle callbacks can raise any Exception
        server.fence_sdk_emissions((run_id, revision))
        failed = server.stop_nodes()
        _signal_group(worker.pid, signal.SIGINT)
        try:
          worker.wait(timeout=5)
        except subprocess.TimeoutExpired:
          _signal_group(worker.pid, signal.SIGKILL)
          worker.wait(timeout=2)
        server.close_bridge_channels()
        server.processes.finish(False)
        if failed:
          server.terminal = {
            "outcome": "unknown",
            "reason_code": "ei_node_start_cleanup_unproven",
            "run_id": run_id,
            "revision": revision,
            "worker_exited": worker.poll() is not None,
          }
          return 503, {"error": "owner_node_start_cleanup_unproven"}
        server.node_outputs.clear()
        server.node_edges.clear()
        server.cross_inputs.clear()
        server.cross_outputs.clear()
        server.worker = None
        server.run_id = None
        server.session_id = None
        server.revision = None
        server.eos_owner_path = None
        server.eos_owner_instance_id = None
        server.eos_activation_path = None
        server.eos_sessions = {}
        server.activation_graph = None
        return 422, {"error": "owner_node_start_failed"}
      server.processes.finish(True)
      _core_log("info", "EI health worker started", run_id=run_id, pid=worker.pid)
      return 200, {
        "schema_version": 1,
        "core": "ei",
        "ok": True,
        "run_id": run_id,
        "revision": revision,
        "state": "starting",
        "pid": worker.pid,
        **session_field,
      }
    if run_id != server.run_id or revision != server.revision:
      return 409, {"error": "run_identity_mismatch"}
    if op == "status":
      worker = server.worker
      state = "running" if worker is not None and worker.poll() is None else "exited"
      node_health = server.node_health()
      if state == "running" and node_health["unavailable"]:
        state = "degraded"
      if state == "exited" and server.terminal is None:
        server.terminal = {
          "outcome": "unknown",
          "reason_code": "ei_worker_exited_unexpectedly",
          "run_id": run_id,
          "revision": revision,
          "worker_exited": True,
        }
        _core_log("error", "EI health worker exited unexpectedly", run_id=run_id)
      return 200, {
        "schema_version": 1,
        "core": "ei",
        "ok": True,
        "run_id": run_id,
        "revision": revision,
        "state": state,
        "node_health": node_health,
        "terminal": server.terminal,
        **session_field,
      }
    worker = server.worker
    server.fence_sdk_emissions((run_id, revision))
    if server.bridge is not None:
      server.bridge.fence_connections()
    server.close_bridge_channels()
    if server.stop_nodes():
      return 503, {"error": "ei_node_stop_unproven"}
    server.custom_nodes.clear()
    server.node_outputs.clear()
    server.node_edges.clear()
    server.cross_inputs.clear()
    server.cross_outputs.clear()
    if worker is not None and worker.poll() is None:
      _signal_group(worker.pid, signal.SIGINT)
      try:
        worker.wait(timeout=5)
      except subprocess.TimeoutExpired:
        _signal_group(worker.pid, signal.SIGTERM)
        try:
          worker.wait(timeout=2)
        except subprocess.TimeoutExpired:
          _signal_group(worker.pid, signal.SIGKILL)
          worker.wait(timeout=2)
    server.terminal = {
      "outcome": "stopped",
      "reason_code": "ei_worker_stopped",
      "run_id": run_id,
      "revision": revision,
      "worker_exited": worker is None or worker.poll() is not None,
    }
    server.previous_runs.add((run_id, revision))
    server.run_id = None
    server.session_id = None
    server.revision = None
    server.worker = None
    server.eos_owner_path = None
    server.eos_owner_instance_id = None
    server.eos_activation_path = None
    server.eos_sessions = {}
    server.activation_graph = None
    server.processes.stopped()
    _core_log("info", "EI health worker stopped", run_id=run_id)
    return 200, {
      "schema_version": 1,
      "core": "ei",
      "ok": True,
      "terminal": server.terminal,
      **session_field,
    }

  def _node_input(self, request: dict[str, Any]) -> tuple[int, dict[str, Any]]:
    if set(request) != {
      "schema_version",
      "core",
      "op",
      "run_id",
      "revision",
      "node",
      "data",
    }:
      return 400, {"error": "invalid_node_input"}
    server: _OwnerServer = self.server  # type: ignore[assignment]
    if (
      request.get("run_id") != server.run_id
      or request.get("revision") != server.revision
      or (server.run_id, server.revision) == server.data_closed_run
    ):
      return 409, {"error": "run_identity_mismatch"}
    path = request.get("node")
    if (
      not isinstance(path, str)
      or path not in server.custom_nodes
      or not isinstance(request.get("data"), dict)
    ):
      return 422, {"error": "node_input_unavailable"}
    node = server.custom_nodes[path]
    try:
      if not node.ready():
        return 503, {"error": "node_unready"}
      server.node_outputs[path].clear()
      server.deliver_node_input(path, request["data"])
    except Exception:  # noqa: BLE001 -- untrusted node callbacks own only this request
      return 503, {"error": "node_input_failed"}
    return 200, {
      "schema_version": 1,
      "core": "ei",
      "ok": True,
      "run_id": server.run_id,
      "revision": server.revision,
      "outputs": list(server.node_outputs[path]),
    }


def _type_at_path(graph: dict[str, Any], path: str) -> str | None:
  parts = path.split("/")
  if len(parts) != 4 or parts[0] != "ei":
    return None
  node = (
    graph.get("cores", {})
    .get("ei", {})
    .get("layers", {})
    .get(parts[1], {})
    .get("groups", {})
    .get(parts[2], {})
    .get("nodes", {})
    .get(parts[3], {})
  )
  return node.get("node_type") if isinstance(node, dict) else None


def serve(socket_path: str) -> int:
  """Serve setup and a fenced worker lifecycle independently of IsOS."""
  path = Path(socket_path)
  if not path.is_absolute() or not path.parent.is_dir() or path.exists():
    raise ValueError(
      "owner socket must be a new absolute path in an existing directory"
    )
  configure_owner_logging()
  old_umask = os.umask(0o177)
  try:
    server = _OwnerServer(socket_path, _Handler)
  finally:
    os.umask(old_umask)
  try:
    os.chmod(socket_path, 0o600)
    _core_log("info", "EI owner service listening")
    previous_handlers: dict[int, Any] = {}

    def request_shutdown(_signum: int, _frame: Any) -> None:
      # shutdown() must run outside the serve_forever thread. The signal
      # handler itself never waits for a worker or performs socket I/O.
      threading.Thread(target=server.shutdown, daemon=True).start()

    for signum in (signal.SIGINT, signal.SIGTERM):
      previous_handlers[signum] = signal.signal(signum, request_shutdown)
    server.serve_forever(poll_interval=0.2)
  finally:
    _core_log("info", "EI owner service stopping")
    for signum, handler in locals().get("previous_handlers", {}).items():
      signal.signal(signum, handler)
    try:
      server.server_close()
    finally:
      path.unlink(missing_ok=True)
  return 0
