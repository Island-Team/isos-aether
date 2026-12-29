"""Run-scoped operations supplied to trusted built-in node adapters."""

import copy
from collections.abc import Callable
from typing import Any

from ei.core.system.owner_transport import _post_owner, eos_route_node
from ei.lib.node import BoundAction, Runtime, input_sources

__all__ = ["NodeBindings", "OwnerCallback", "eos_route_node", "single_input_target"]


class NodeBindings:
  """Resolve owner services and local action endpoints for one applied instance."""

  def __init__(self, owner: Any, runtime: Runtime, path: str) -> None:
    self._owner = owner
    self._runtime = runtime
    self._path = path

  @property
  def path(self) -> str:
    return self._path

  @property
  def inputs(self) -> dict[str, Any]:
    return self._runtime.applied_inputs

  @property
  def run_id(self) -> str:
    return self._runtime.context.run_id

  @property
  def revision(self) -> str:
    return self._runtime.context.revision

  @property
  def mission_profile(self) -> dict[str, Any]:
    return copy.deepcopy(getattr(self._owner, "mission_profile", {}) or {})

  @property
  def eos_owner_instance_id(self) -> str | None:
    return getattr(self._owner, "eos_owner_instance_id", None)

  @property
  def eos_owner_path(self) -> str | None:
    return self._owner.eos_owner_path

  def is_current(self) -> bool:
    identity = (self.run_id, self.revision)
    return (
      self._owner.run_id,
      self._owner.revision,
    ) == identity and self._owner.data_closed_run != identity

  @property
  def post_eos_owner(self) -> Callable[..., tuple[int, dict[str, Any]]]:
    return getattr(self._owner, "post_eos_owner", _post_owner)

  @property
  def cross_outputs(self) -> list[tuple[str, str, str]]:
    return list(self._owner.cross_outputs.get(self.path, []))

  def bind_cross_input(self, port: str) -> None:
    (source,) = input_sources(self.inputs[port])
    self._owner.cross_inputs.setdefault((self.path, port), set()).add(
      (source["node"], source["output"])
    )

  def source_snapshot(self, topic: str, key: str) -> dict[str, Any] | None:
    """Read a snapshot through the complete set of ports declared for its topic."""
    if (
      not self.is_current()
      or not self._runtime.ready()
      or self._owner.custom_nodes.get(self.path) is not self._runtime
    ):
      return None
    bindings = self.inputs
    paths = set()
    connections = {}
    for port, declared_topic in self._runtime.compiled.signature["snapshot_ports"][
      "inputs"
    ].items():
      if declared_topic != topic:
        continue
      if port not in bindings:
        return None
      links = input_sources(bindings[port])
      if len(links) != 1:
        return None
      paths.add(links[0]["node"])
      connections[port] = links[0]["output"]
    if len(paths) != 1:
      return None
    source = self._owner.custom_nodes.get(paths.pop())
    if not isinstance(source, Runtime) or (
      source.context.run_id,
      source.context.revision,
    ) != (self.run_id, self.revision):
      return None
    outputs = {
      name
      for name, port in source.compiled.outputs.items()
      if port.snapshot_topic == topic
    }
    if set(connections.values()) != outputs or len(connections) != len(outputs):
      return None
    for port, output in connections.items():
      consumer = self._runtime.compiled.inputs[port]
      provider = source.compiled.outputs[output]
      if consumer.contract != provider.contract or (
        self._runtime.compiled.signature["inputs"][port]["data_type"]
        != source.compiled.signature["outputs"][output]["data_type"]
      ):
        return None
    return source.inspect_snapshot(topic, key)

  def action(self, port: str) -> BoundAction:
    if (
      not self.is_current()
      or self._owner.custom_nodes.get(self.path) is not self._runtime
    ):
      raise ValueError("action input belongs to a closed run")
    declared = self._runtime.compiled.inputs.get(port)
    if declared is None or not declared.action_client:
      raise ValueError("action lookup requires a declared action result input")
    (link,) = input_sources(self.inputs[port])
    host = self._owner.custom_nodes[link["node"]]
    if not isinstance(host, Runtime) or (
      host.context.run_id,
      host.context.revision,
    ) != (self.run_id, self.revision):
      raise TypeError("Action input requires a local SDK action.")
    return host.endpoints.bind_action(link["output"])


def single_input_target(
  graph: dict[str, Any] | None, node_type: str, port: str, source: str, output: str
) -> str | None:
  """Find the sole declared instance with exactly this single input source."""
  if graph is None:
    return None
  core, layer, group, _ = node_type.split(".", 3)
  nodes = (
    graph.get("cores", {})
    .get(core, {})
    .get("layers", {})
    .get(layer, {})
    .get("groups", {})
    .get(group, {})
    .get("nodes", {})
  )
  matches = []
  for key, instance in nodes.items():
    if not isinstance(instance, dict) or instance.get("node_type") != node_type:
      continue
    try:
      links = input_sources(instance.get("inputs", {}).get(port))
    except ValueError:
      continue
    if len(links) == 1 and links[0]["node"] == source and links[0]["output"] == output:
      matches.append(f"{core}/{layer}/{group}/{key}")
  return matches[0] if len(matches) == 1 else None


class OwnerCallback:
  """Owner operations for a trusted handler's declaration under the lifecycle lock."""

  def __init__(
    self,
    owner: Any,
    node_type: str,
    *,
    path: str | None = None,
    source: str | None = None,
    eos_operation: str | None = None,
  ) -> None:
    self._owner = owner
    self._node_type = node_type
    self._path = path
    self._source = source
    self._eos_operation = eos_operation
    self.run_id = owner.run_id
    self.revision = owner.revision

  def matches(
    self, run_id: object, revision: object, *, require_open: bool = True
  ) -> bool:
    identity = (self.run_id, self.revision)
    return (run_id, revision) == identity == (
      self._owner.run_id,
      self._owner.revision,
    ) and (not require_open or self._owner.data_closed_run != identity)

  def runtime(self, path: str) -> Runtime | None:
    if (
      not isinstance(path, str)
      or path != self._path
      or not self.matches(self.run_id, self.revision)
    ):
      return None
    runtime = self._owner.custom_nodes.get(path)
    if (
      isinstance(runtime, Runtime)
      and runtime.compiled.id == self._node_type
      and (runtime.context.run_id, runtime.context.revision)
      == (self.run_id, self.revision)
    ):
      return runtime
    return None

  def source_snapshot(self, path: str, topic: str, key: str) -> dict[str, Any] | None:
    runtime = self.runtime(path)
    if runtime is None:
      return None
    return NodeBindings(self._owner, runtime, path).source_snapshot(topic, key)

  @property
  def worker_available(self) -> bool:
    worker = self._owner.worker
    return worker is not None and worker.poll() is None

  def input_target(self, port: str, source: str, output: str) -> str | None:
    if self._source is None or self._source != source:
      return None
    path = single_input_target(
      self._owner.activation_graph, self._node_type, port, source, output
    )
    if self._path is not None and self._path != path:
      return None
    self._path = path
    return path

  @property
  def _eos_path(self) -> str | None:
    if self._eos_operation is None:
      return None
    if self._owner.eos_owner_instance_id is not None:
      return self._owner.eos_activation_path
    return self._owner.eos_owner_path

  @property
  def eos_available(self) -> bool:
    return self._eos_path is not None

  def post_eos(self, request: dict[str, Any]) -> tuple[int, dict[str, Any]]:
    endpoint = self._eos_path
    if (
      endpoint is None
      or request.get("op") != self._eos_operation
      or not self.matches(
        request.get("run_id"),
        request.get("revision"),
        require_open=self._eos_operation != "result",
      )
    ):
      raise ValueError("owner callback EOS route unavailable")
    return self._owner.post_eos_owner(endpoint, f"/v1/{self._eos_operation}", request)

  def input_receipt(self, path: str, port: str, payload: dict[str, Any]) -> bool:
    """Deliver a fresh input and wait for its matching publication."""
    runtime = self.runtime(path)
    if runtime is None:
      raise ValueError("owner callback runtime unavailable")
    with self._owner.output_condition:
      self._owner.node_outputs[path].clear()
    runtime.input({"port": port, "payload": payload})
    return self._owner.wait_output(path, port, payload)
