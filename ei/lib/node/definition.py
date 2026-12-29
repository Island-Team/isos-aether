"""Pure setup declarations compiled into the existing EI node IDL."""

from __future__ import annotations

import copy
import inspect
import re
from dataclasses import dataclass, replace
from types import ModuleType
from typing import Any, get_args, get_origin

from pydantic import BaseModel, Field, create_model

from ei.lib.node.datatype import DataTypeRegistry, canonical_descriptors
from ei.lib.node.models import (
  Codec,
  ExecutionSettings,
  LocalInput,
  Settings,
  model_codec,
)
from ei.lib.node.private_settings import private_fields
from ei.lib.node.types import NodeDefinition


@dataclass(frozen=True)
class Port:
  name: str
  codec: Codec | LocalInput
  handler: str | None = None
  delivery: str = "direct"
  capacity: int = 1
  required: bool = True
  cardinality: str = "one"
  data_class: str = "event"
  contract: dict[str, Any] | None = None
  description: str | None = None
  transport: str = "in_process"
  owner_only: bool = False
  hidden: bool = False
  feedback: bool = False
  owner_delivery: bool = False
  endpoint_roles: tuple[str, ...] = ()
  action_client: bool = False
  snapshot_topic: str | None = None

  @property
  def port_type(self) -> str:
    if self.endpoint_roles:
      return self.endpoint_roles[0]
    return "sub" if self.handler is not None else "pub"

  def bind_endpoint(self, role: str) -> Port:
    return replace(self, endpoint_roles=tuple(sorted({*self.endpoint_roles, role})))

  @property
  def shared_codec(self) -> Codec:
    if not isinstance(self.codec, Codec):
      raise TypeError("owner-local input has no graph datatype")
    return self.codec

  def catalog(self) -> dict[str, Any]:
    descriptor = self.shared_codec.descriptor
    return {
      "name": self.name,
      "port_type": self.port_type,
      **(
        {"port_types": list(self.endpoint_roles)}
        if len(self.endpoint_roles) > 1
        else {}
      ),
      "description": self.description or descriptor["purpose"],
      "data_type": descriptor["id"],
      "transport": self.transport,
      "delivery_mode": "event",
      "data_class": self.data_class,
      "cardinality": self.cardinality,
      "required": self.required,
      "contract": copy.deepcopy(self.contract),
    }


@dataclass(frozen=True)
class Timer:
  name: str
  interval_seconds: float
  handler: str


class Setup:
  """Describe immutable ports/timers; runtime resources belong in on_start."""

  def __init__(self, owner: Any, identifier: str) -> None:
    self.owner, self.id = owner, identifier
    self.inputs: dict[str, Port] = {}
    self.outputs: dict[str, Port] = {}
    self.endpoints: dict[str, dict[str, str]] = {}
    self.timers: list[Timer] = []
    self.routes: list[dict[str, Any]] = []

  def _port(self, name: str, model: Any, **options: Any) -> Port:
    if not re.fullmatch(r"[a-z][a-z0-9_]*", name):
      raise ValueError("invalid SDK port name")
    codec = model if isinstance(model, (Codec, LocalInput)) else model_codec(model)
    contract = options.pop("contract", None)
    if isinstance(codec, LocalInput):
      if not options.get("hidden") or contract is not None:
        raise ValueError("owner-local input cannot declare a graph contract")
    else:
      if contract is None:
        descriptor = codec.descriptor
        contract = {
          "owner": "ei",
          "id": descriptor["id"].rsplit("@v", 1)[0],
          "version": descriptor["version"],
        }
      if (
        not isinstance(contract, dict)
        or set(contract) != {"owner", "id", "version"}
        or not all(isinstance(v, str) and v for v in contract.values())
      ):
        raise ValueError("SDK port contract requires nonblank owner, id and version")
    if {"action_client", "endpoint_roles", "port_type", "port_types"} & options.keys():
      raise ValueError("port types derive from direction and declared endpoints")
    port = Port(name, codec, contract=copy.deepcopy(contract), **options)
    if any(
      type(value) is not bool for value in (port.required, port.owner_only, port.hidden)
    ):
      raise TypeError("SDK required, owner_only and hidden must be boolean")
    if port.snapshot_topic is not None and (
      not isinstance(port.snapshot_topic, str)
      or not re.fullmatch(r"[a-z][a-z0-9_]*_v[1-9][0-9]*", port.snapshot_topic)
      or port.transport != "in_process"
      or port.owner_only
    ):
      raise ValueError(
        "snapshot_topic requires a versioned topic on a local graph port"
      )
    if type(port.feedback) is not bool:
      raise TypeError("SDK feedback must be boolean")
    if port.feedback and (port.delivery != "queue" or port.transport != "in_process"):
      raise ValueError("SDK feedback requires queued in-process input")
    if port.hidden and (not port.owner_only or port.transport != "in_process"):
      raise ValueError("hidden SDK ports must be local owner-only inputs")
    if port.transport not in {"in_process", "unix_socket"}:
      raise ValueError("invalid SDK port transport")
    if port.description is not None and (
      not isinstance(port.description, str) or not port.description
    ):
      raise ValueError("SDK port description must be nonempty text")
    if port.delivery not in {"direct", "queue", "latest"}:
      raise ValueError("invalid SDK delivery policy")
    if type(port.capacity) is not int or not 1 <= port.capacity <= 4096:
      raise ValueError("invalid SDK port capacity")
    if port.cardinality not in {"one", "many"}:
      raise ValueError("invalid SDK cardinality")
    if port.data_class not in {
      "event",
      "evidence",
      "observation",
      "state",
      "image",
      "proposal",
      "configuration",
      "feedback",
      "mission",
    }:
      raise ValueError("invalid SDK data class")
    return port

  def _handler(self, handler: Any) -> str:
    if (
      not inspect.ismethod(handler)
      or handler.__self__ is not self.owner
      or not handler.__name__.isidentifier()
      or inspect.iscoroutinefunction(handler)
      or inspect.isasyncgenfunction(handler)
    ):
      raise TypeError("SDK handler must be a synchronous bound node method")
    return handler.__name__

  def input(self, name: str, model: Any, handler: Any, **options: Any) -> None:
    if name in self.inputs:
      raise ValueError("duplicate SDK input")
    inspect.signature(handler).bind(object())
    if options.get("feedback", False):
      options.setdefault("delivery", "queue")
    options.setdefault("cardinality", "one" if options.get("owner_only") else "many")
    self.inputs[name] = self._port(
      name, model, handler=self._handler(handler), **options
    )

  def action_result(self, name: str, model: Any, handler: Any, **options: Any) -> None:
    """Declare the result port used to select an outgoing local action call."""
    self.input(name, model, handler, cardinality="one", **options)
    self.inputs[name] = replace(
      self.inputs[name].bind_endpoint("action"), action_client=True
    )

  def owner_input(self, name: str, model: Any, handler: Any) -> None:
    """Declare an owner-injected input absent from the authored graph catalog."""
    if isinstance(model, type) and issubclass(model, BaseModel):
      model = LocalInput(model)
    self.input(name, model, handler, owner_only=True, hidden=True)

  def output(self, name: str, model: Any, **options: Any) -> Any:
    from ei.lib.node.runtime import Publisher

    if name in self.outputs:
      raise ValueError("duplicate SDK output")
    if "handler" in options:
      raise ValueError("SDK output cannot declare an input handler")
    options.setdefault("required", False)
    options.setdefault("cardinality", "many")
    self.outputs[name] = self._port(name, model, **options)
    if self.outputs[name].owner_only or self.outputs[name].hidden:
      raise ValueError("SDK output cannot be owner-only or hidden")
    return Publisher(self.owner, name)

  def endpoint(
    self,
    name: str,
    role: str,
    input: str,
    output: str,
    handler: Any,
    *,
    feedback: str | None = None,
  ) -> None:
    """Bind a correlated operation to registered ports and a cooperative handler."""
    if (
      not re.fullmatch(r"[A-Za-z][A-Za-z0-9_]{0,47}", name)
      or len(self.endpoints) >= 64
      or name in self.endpoints
      or role not in {"service", "action"}
      or input not in self.inputs
      or self.inputs[input].owner_only
      or output not in self.outputs
      or (feedback is not None and (role != "action" or feedback not in self.outputs))
    ):
      raise ValueError("invalid endpoint declaration")
    inspect.signature(handler).bind(object(), object())
    descriptor = {
      "name": name,
      "role": role,
      "input": input,
      "output": output,
      "handler": self._handler(handler),
    }
    if feedback is not None:
      descriptor["feedback"] = feedback
    self.inputs[input] = self.inputs[input].bind_endpoint(role)
    self.outputs[output] = self.outputs[output].bind_endpoint(role)
    if feedback is not None:
      self.outputs[feedback] = self.outputs[feedback].bind_endpoint(role)
    self.endpoints[name] = descriptor

  def timer(self, name: str, *, hz: float, callback: Any) -> None:
    import math

    if (
      not re.fullmatch(r"[a-z][a-z0-9_]*", name)
      or any(t.name == name for t in self.timers)
      or isinstance(hz, bool)
      or not isinstance(hz, (int, float))
      or not math.isfinite(hz)
      or not 0 < hz <= 1000
    ):
      raise ValueError("invalid SDK timer")
    inspect.signature(callback).bind()
    self.timers.append(Timer(name, 1 / hz, self._handler(callback)))

  @staticmethod
  def _endpoint(identifier: str, port: str) -> None:
    if not re.fullmatch(
      r"(?:ei|eos|isos)\.[a-z0-9_]+\.[a-z0-9_]+\.[a-z0-9_]+@v[0-9]+\.[0-9]+", identifier
    ):
      raise ValueError("invalid SDK route endpoint type")
    if not re.fullmatch(r"[a-z][a-z0-9_]*", port):
      raise ValueError("invalid SDK route port name")

  def route(
    self, output: str, target_type: str, input: str, *, owner_delivery: bool = False
  ) -> None:
    """Claim an existing route from this node; owners still admit the carrier."""
    self._endpoint(target_type, input)
    if output not in self.outputs:
      raise ValueError("SDK route requires a declared output")
    if type(owner_delivery) is not bool:
      raise TypeError("SDK owner_delivery must be boolean")
    if owner_delivery:
      if self.outputs[output].transport != "unix_socket":
        raise ValueError("SDK owner delivery requires a Unix owner route")
      self.outputs[output] = replace(self.outputs[output], owner_delivery=True)
    source = self.outputs[output].catalog()
    self._route(self.id, output, target_type, input, source)

  def ingress(self, input: str, source_type: str, output: str) -> None:
    """Claim an existing incoming route using this node's input contract."""
    self._endpoint(source_type, output)
    if input not in self.inputs or self.inputs[input].owner_only:
      raise ValueError("SDK ingress requires a graph-connectable input")
    self._route(source_type, output, self.id, input, self.inputs[input].catalog())

  def _route(
    self, source: str, output: str, target: str, input: str, port: dict[str, Any]
  ) -> None:
    cross_owner = source.split(".", 1)[0] != target.split(".", 1)[0]
    if cross_owner != (port["transport"] == "unix_socket"):
      raise ValueError("SDK route carrier does not match endpoint owners")
    route = {
      "source_type": source,
      "output": output,
      "target_type": target,
      "input": input,
      "transport": port["transport"],
      "delivery_mode": "event",
      "data_type": port["data_type"],
      "contract": port["contract"],
    }
    if route in self.routes:
      raise ValueError("duplicate SDK route")
    self.routes.append(route)

  def signature(self) -> dict[str, Any]:
    return {
      "inputs": {
        k: {
          **(
            {"local_model": f"{p.codec.model.__module__}.{p.codec.model.__qualname__}"}
            if isinstance(p.codec, LocalInput)
            else p.catalog()
          ),
          "handler": p.handler,
          "delivery": p.delivery,
          "capacity": p.capacity,
          "owner_only": p.owner_only,
          "hidden": p.hidden,
        }
        for k, p in self.inputs.items()
      },
      "outputs": {k: p.catalog() for k, p in self.outputs.items()},
      "endpoints": copy.deepcopy(self.endpoints),
      "timers": [vars(t) for t in self.timers],
      "snapshot_ports": {
        direction: {
          p.name: p.snapshot_topic for p in ports.values() if p.snapshot_topic
        }
        for direction, ports in (("inputs", self.inputs), ("outputs", self.outputs))
      },
      "routes": copy.deepcopy(self.routes),
    }


@dataclass(frozen=True)
class CompiledNode:
  id: str
  cls: type
  settings_model: type[BaseModel]
  documentation: str
  inputs: dict[str, Port]
  outputs: dict[str, Port]
  timers: tuple[Timer, ...]
  routes: tuple[dict[str, Any], ...]
  stop_timeout: float | str
  task_limit: int
  signature: dict[str, Any]
  graph_error: str | None = None
  availability: str | None = None
  package_required: bool | None = None
  implementation: str = "external"

  def _catalog(self) -> dict[str, Any]:
    _, layer, group, _ = self.id.split(".", 3)
    catalog = {
      "id": self.id,
      "core": "ei",
      "layer": layer,
      "group": group,
      "description": inspect.getdoc(self.cls) or self.cls.__name__,
      "kind": "software",
      "lifecycle": "internal",
      "implementation": {
        "kind": "external",
        "interface": "ei.owner.stage.v1",
        "version": "1",
        "lifecycle_adapter": "ei-owner-stage",
      },
      "capabilities": [] if self.graph_error else ["publication_router_v1"],
      "settings_fields": [],
      "service_inputs": {},
      "inputs": [p.catalog() for p in self.inputs.values() if not p.hidden],
      "outputs": [p.catalog() for p in self.outputs.values()],
    }
    endpoints = self.signature["endpoints"]
    if endpoints:
      catalog["endpoints"] = [
        {k: v for k, v in endpoint.items() if k != "handler"}
        for endpoint in endpoints.values()
      ]
    catalog["capabilities"].extend(
      "owner_bridge_output_v1:" + p.name
      for p in self.outputs.values()
      if p.owner_delivery
    )
    feedback = [p.name for p in self.inputs.values() if p.feedback]
    catalog["capabilities"].extend(
      "action_result_binding_v1:" + p.name
      for p in self.inputs.values()
      if p.action_client
    )
    for direction, topics in self.signature["snapshot_ports"].items():
      for port, topic in topics.items():
        catalog["capabilities"].append(f"snapshot_{direction[:-1]}_v1:{port}:{topic}")
    if feedback:
      catalog["capabilities"].extend(
        "stateful_feedback_v1:" + name for name in feedback
      )
    bridge = {
      direction: [
        p.name for p in ports.values() if p.transport == "unix_socket" and not p.hidden
      ]
      for direction, ports in (("inputs", self.inputs), ("outputs", self.outputs))
    }
    if bridge["inputs"] or bridge["outputs"]:
      catalog["capabilities"].append("bridge")
      catalog["bridge"] = {"adapter": "unix_socket", **bridge}
    if self.implementation == "built_in":
      catalog["implementation"] = {"kind": "built_in"}
      catalog.pop("service_inputs")
    catalog["capabilities"].extend(
      f"owner_dependency_v1:{name}"
      for name in getattr(self.cls, "owner_dependencies", ())
    )
    if self.availability is not None:
      catalog["availability"] = self.availability
    if self.package_required is not None:
      catalog["package_required"] = self.package_required
    return catalog

  def catalog(self) -> dict[str, Any]:
    return self.definition().catalog()

  def graph_codecs(self) -> tuple[Codec, ...]:
    return tuple(
      port.shared_codec
      for port in (*self.inputs.values(), *self.outputs.values())
      if not port.hidden
    )

  def definition(self) -> NodeDefinition:
    codecs = self.graph_codecs()
    registry = DataTypeRegistry(
      (codec.descriptor for codec in codecs if not codec.canonical),
      canonical=(codec.descriptor for codec in codecs if codec.canonical),
    )
    return NodeDefinition(
      self.id,
      lambda *_: self._catalog(),
      None if self.graph_error else "ei.lib.node.runtime:factory",
      self.documentation,
      settings_model=self.settings_model,
      graph_error=self.graph_error,
      graph_inputs=frozenset(p.name for p in self.inputs.values() if not p.owner_only),
      bridge=any(
        p.transport == "unix_socket"
        for p in (*self.inputs.values(), *self.outputs.values())
      ),
      routes=tuple(copy.deepcopy(self.routes)),
      data_types=tuple(registry.descriptors()),
      dependency_checks=dict(getattr(self.cls, "dependency_checks", {})),
      owner_handlers=dict(getattr(self.cls, "owner_handlers", {})),
      validate_input_binding=getattr(self.cls, "validate_input_binding", None),
    )

  def export(self) -> dict[str, Any]:
    values = self.definition().data_types
    return {
      "schema_version": 1,
      "node_type": self.definition().catalog(),
      "settings_schema": self.settings_model.model_json_schema(),
      "data_types": list(values),
      "canonical_contracts": sorted(
        {codec.descriptor["id"] for codec in self.graph_codecs() if codec.canonical}
      ),
      "runtime": {
        "inputs": copy.deepcopy(self.signature["inputs"]),
        "timers": copy.deepcopy(self.signature["timers"]),
        "stop_timeout": self.stop_timeout,
        "task_limit": self.task_limit,
      },
    }


REGISTRY: dict[str, CompiledNode] = {}


def node(
  identifier: str,
  *,
  settings: type[BaseModel] | None = None,
  documentation: str | None = None,
  stop_timeout: float | str = 3,
  task_limit: int = 4,
  graph_error: str | None = None,
  availability: str | None = None,
  package_required: bool | None = None,
  implementation: str = "external",
):
  """Compile a single authoring class without starting runtime work."""
  import math

  if not re.fullmatch(r"ei\.[a-z0-9_]+\.[a-z0-9_]+\.[a-z0-9_]+@v0\.2", identifier):
    raise ValueError("invalid SDK node identity")
  if not isinstance(stop_timeout, str) and (
    not isinstance(stop_timeout, (int, float))
    or isinstance(stop_timeout, bool)
    or not math.isfinite(stop_timeout)
    or not 0 < stop_timeout <= 60
  ):
    raise ValueError("invalid SDK Stop timeout")
  if isinstance(stop_timeout, str) and not stop_timeout.isidentifier():
    raise ValueError("SDK Stop timeout setting must name a field")
  for value in (graph_error, availability):
    if value is not None and (
      not isinstance(value, str) or not re.fullmatch(r"[a-z][a-z0-9_]*", value)
    ):
      raise ValueError("invalid SDK availability declaration")
  if package_required is not None and type(package_required) is not bool:
    raise TypeError("SDK package_required must be boolean")
  if implementation not in {"built_in", "external"} or (
    implementation == "built_in" and graph_error is None
  ):
    raise ValueError("built_in metadata requires an unavailable graph declaration")
  if type(task_limit) is not int or not 1 <= task_limit <= 64:
    raise ValueError("invalid SDK task limit")

  def decorate(cls: type) -> type:
    from ei.lib.node.runtime import Node

    if not issubclass(cls, Node) or "__init__" in cls.__dict__:
      raise TypeError("SDK node must inherit Node and initialize resources in on_start")
    inferred = next(
      (
        get_args(base)[0]
        for base in getattr(cls, "__orig_bases__", ())
        if get_origin(base) is Node and get_args(base)
      ),
      Settings,
    )
    model = settings if settings is not None else inferred
    if not isinstance(model, type) or not issubclass(model, BaseModel):
      raise TypeError("SDK settings must be a Pydantic model")
    execution = model.model_fields.get("execution")
    if execution is None:
      model = create_model(
        f"{model.__name__}Execution",
        __base__=model,
        execution=(ExecutionSettings, Field(default_factory=ExecutionSettings)),
      )
    elif execution.annotation is not ExecutionSettings:
      raise ValueError("SDK settings execution is reserved for ExecutionSettings")
    private = private_fields(model)
    if isinstance(stop_timeout, str):
      if stop_timeout in private:
        raise ValueError("SDK Stop timeout cannot be private")
      field = model.model_fields.get(stop_timeout)
      schema = model.model_json_schema().get("properties", {}).get(stop_timeout, {})
      if field is None or schema.get("type") not in {"number", "integer"}:
        raise ValueError("SDK Stop timeout setting must be numeric")
      if not (schema.get("minimum", 0) > 0 and schema.get("maximum", 61) <= 60):
        raise ValueError("SDK Stop timeout setting requires bounds within (0, 60]")
    probe = object.__new__(cls)
    probe._prepare_setup()
    setup = Setup(probe, identifier)
    probe.setup(setup)
    doc = (
      documentation
      or identifier.split(".")[1] + "/" + identifier.split(".")[2] + ".mdx"
    )
    compiled = CompiledNode(
      identifier,
      cls,
      model,
      doc,
      dict(setup.inputs),
      dict(setup.outputs),
      tuple(setup.timers),
      tuple(setup.routes),
      stop_timeout if isinstance(stop_timeout, str) else float(stop_timeout),
      task_limit,
      setup.signature(),
      graph_error,
      availability,
      package_required,
      implementation,
    )
    compiled.definition().catalog()  # Validate representable settings during setup.
    if identifier in REGISTRY and REGISTRY[identifier].cls is not cls:
      raise ValueError(f"duplicate SDK node identity: {identifier}")
    codecs = [
      codec for item in (*REGISTRY.values(), compiled) for codec in item.graph_codecs()
    ]
    DataTypeRegistry(
      (codec.descriptor for codec in codecs if not codec.canonical),
      canonical=canonical_descriptors(),
      references=(codec.descriptor for codec in codecs if codec.canonical),
    )
    REGISTRY[identifier] = compiled
    setattr(cls, "__ei_node__", compiled)  # noqa: B010 -- metadata added to an author class
    return cls

  return decorate


def compile_node(cls: type) -> CompiledNode:
  value = cls.__dict__.get("__ei_node__")
  if not isinstance(value, CompiledNode):
    raise TypeError("class is not decorated with @node")
  return value


def module_nodes(module: ModuleType) -> tuple[CompiledNode, ...]:
  result = {
    value.__ei_node__.id: value.__ei_node__
    for value in vars(module).values()
    if isinstance(value, type)
    and "__ei_node__" in value.__dict__
    and value.__module__ == module.__name__
  }
  return tuple(result[k] for k in sorted(result))
