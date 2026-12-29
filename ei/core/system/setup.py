"""Side-effect-free IsOS configuration adapter for EI."""

from __future__ import annotations

import argparse
import json
import sys
from math import isfinite
from typing import Any, Literal

from pydantic import BaseModel, ConfigDict, Field, ValidationError

from ei.core.system.builtins import claims, definitions
from ei.core.system.extensions import validate_extensions
from ei.core.system.node_registry import (
  NodeRegistryError,
  load_claims,
  load_registry,
)
from ei.lib.config import (
  DEFAULT_EI_PORT,
  DEFAULT_EOS_GRPC_PORT,
  GatewayConfig,
  ServerConfig,
)
from ei.lib.node import input_sources
from ei.reader_features import SETUP_FEATURES, product_version

SCHEMA_VERSION = 1
SETUP_SCHEMA_VERSION = 3
MAX_SETUP_INPUT_BYTES = 1024 * 1024
PROFILE_VERSION = "1.0.0"
SUPPORTED_GRAPH_VERSIONS = ("0.2.1",)
SUPPORTED_NODE_TYPE_VERSIONS = ("0.2",)
REQUIRED_CONTRACTS = [
  {"name": "island.eos.v1.GatewayService", "version": "1.0.0"},
  {"name": "island.eos.v2.CapabilityService", "version": "2.0.0"},
  {"name": "island.eos.v1.SkillService", "version": "1.0.0"},
]


class ManagedServer(ServerConfig):
  """Strictly validate the IsOS-editable EI listener fields."""

  model_config = ConfigDict(extra="forbid")


class ManagedValues(BaseModel):
  """Values IsOS may edit without owning EI's full TOML schema."""

  model_config = ConfigDict(extra="forbid")

  mode: Literal["isos"] = "isos"
  server: ManagedServer = Field(default_factory=ManagedServer)
  gateway: GatewayConfig = Field(
    default_factory=lambda: GatewayConfig(transport="tcp", host="127.0.0.1")
  )


class SetupDiagnostic(ValueError):
  """Carry a graph JSON pointer and stable error code to the setup envelope."""

  def __init__(self, path: str, code: str, message: str) -> None:
    super().__init__(message)
    self.path = path
    self.code = code


def _pointer_segment(value: str) -> str:
  return value.replace("~", "~0").replace("/", "~1")


def _validate_ei_graph(
  graph: Any,
  *,
  validate_edges: bool = True,
  registry: dict[str, dict[str, Any]] | None = None,
  routes: list[dict[str, Any]] | None = None,
) -> None:
  """Validate the current IsOS EI graph projection and its local routes."""
  if not isinstance(graph, dict) or graph.get("version") != "0.2.1":
    raise SetupDiagnostic(
      "/graph/version", "unsupported_graph_version", "EI requires graph 0.2.1"
    )
  _validate_ei_projection(
    graph,
    validate_edges=validate_edges,
    registry=registry or load_registry([]),
    routes=routes,
  )


def _valid_custom_settings(settings: Any, fields: Any) -> bool:
  if not isinstance(settings, dict) or not isinstance(fields, list):
    return False
  declarations = {
    field.get("name"): field for field in fields if isinstance(field, dict)
  }
  if len(declarations) != len(fields) or set(settings) - set(declarations):
    return False
  for name, declaration in declarations.items():
    if not isinstance(name, str):
      return False
    if name not in settings:
      if declaration.get("required") is True and "default" not in declaration:
        return False
      continue
    value = settings[name]
    kind = declaration.get("data_type")
    if kind in {"string", "enum", "absolute_path"}:
      if not isinstance(value, str):
        return False
      if kind == "enum" and value not in declaration.get("options", []):
        return False
    elif kind in {"array", "string_array", "object_array"}:
      if (
        not isinstance(value, list)
        or (kind == "string_array" and not all(isinstance(item, str) for item in value))
        or (
          kind == "object_array" and not all(isinstance(item, dict) for item in value)
        )
      ):
        return False
    elif kind in {"object", "string_table", "endpoint"}:
      if not isinstance(value, dict) or (
        kind == "string_table"
        and not all(isinstance(item, str) for item in value.values())
      ):
        return False
    elif kind == "boolean":
      if type(value) is not bool:
        return False
    elif kind in {"integer", "positive_integer", "nonnegative_integer"}:
      if (
        type(value) is not int
        or (kind == "positive_integer" and value <= 0)
        or (kind == "nonnegative_integer" and value < 0)
      ):
        return False
    elif kind in {"number", "positive_number"}:
      if (
        type(value) not in {int, float}
        or not isfinite(value)
        or (kind == "positive_number" and value <= 0)
      ):
        return False
    else:
      return False
    if type(value) in {int, float} and (
      ("min" in declaration and value < declaration["min"])
      or ("max" in declaration and value > declaration["max"])
    ):
      return False
  return True


# Data types carried on the full-cognition pipeline edges. IsOS merges these
# into its catalog so edge admission can resolve their unit schemas.


def _input_sources(binding: Any, path: str = "/inputs") -> list[dict[str, Any]]:
  sources = binding.get("sources", binding) if isinstance(binding, dict) else binding
  values = sources if isinstance(sources, list) else [sources]
  if (isinstance(binding, dict) and "desired_rate_hz" in binding) or any(
    isinstance(source, dict) and "frequency_hz" in source for source in values
  ):
    raise SetupDiagnostic(path, "port_rate_removed", "Ports use measured runtime rates")
  try:
    return input_sources(binding)
  except ValueError as error:
    raise SetupDiagnostic(path, "invalid_node_input", str(error)) from error


def _validate_local_routes(
  graph: dict[str, Any],
  registry: dict[str, dict[str, Any]],
  routes: list[dict[str, Any]],
) -> None:
  instances = {
    f"ei/{layer_id}/{group_id}/{node_id}": node
    for layer_id, layer in graph["cores"]["ei"]["layers"].items()
    for group_id, group in layer["groups"].items()
    for node_id, node in group["nodes"].items()
  }
  edges: dict[str, set[str]] = {path: set() for path in instances}
  capabilities = {
    capability
    for node in instances.values()
    for capability in registry[node["node_type"]].get("capabilities", ())
  }
  for definition in definitions().values():
    for dependency, (code, check) in definition.dependency_checks.items():
      if f"owner_dependency_v1:{dependency}" in capabilities:
        try:
          check()
        except ValueError as error:
          raise SetupDiagnostic("/graph", code, str(error)) from error
  for target, instance in instances.items():
    target_type = instance["node_type"]
    inputs = {port["name"]: port for port in registry[target_type]["inputs"]}
    for input_name, binding in instance.get("inputs", {}).items():
      _, layer_id, group_id, node_id = target.split("/")
      path = (
        f"/graph/cores/ei/layers/{_pointer_segment(layer_id)}"
        f"/groups/{_pointer_segment(group_id)}/nodes/{_pointer_segment(node_id)}"
        f"/inputs/{_pointer_segment(input_name)}"
      )
      sources = _input_sources(binding, path)
      input_port = inputs[input_name]
      if input_port.get("cardinality", "one") != "many" and len(sources) != 1:
        raise SetupDiagnostic(
          path, "invalid_node_input", "input cardinality permits one source"
        )
      for source in sources:
        if source["node"] not in instances:
          if source["node"].startswith("ei/"):
            raise SetupDiagnostic(
              path, "invalid_node_input", "local source node is missing"
            )
          # The owner projection intentionally omits external source owners.
          continue
        source_type = instances[source["node"]]["node_type"]
        output_port = next(
          (
            port
            for port in registry[source_type]["outputs"]
            if port["name"] == source["output"]
          ),
          None,
        )
        if output_port is None or output_port["data_type"] != input_port["data_type"]:
          raise SetupDiagnostic(
            path,
            "invalid_node_input",
            "source output is missing or has incompatible payload type",
          )
        if f"action_result_binding_v1:{input_name}" in registry[target_type].get(
          "capabilities", []
        ):
          source_spec = registry[source_type]
          if (
            "package" in instance
            or "package" in instances[source["node"]]
            or input_port.get("contract") != output_port.get("contract")
            or input_port.get("transport") != "in_process"
            or output_port.get("transport") != "in_process"
            or source.get("priority", 0) != 0
            or sum(
              item.get("role") == "action" and item.get("output") == source["output"]
              for item in source_spec.get("endpoints", [])
            )
            != 1
          ):
            raise SetupDiagnostic(
              path, "invalid_action_binding", "Select one local SDK action result."
            )
        generic = (
          "publication_router_v1" in registry[source_type].get("capabilities", [])
          and "publication_router_v1" in registry[target_type].get("capabilities", [])
          and input_port.get("transport")
          == output_port.get("transport")
          == "in_process"
          and input_port.get("delivery_mode")
          == output_port.get("delivery_mode")
          == "event"
          and input_port.get("contract") == output_port.get("contract")
          and input_port.get("contract") is not None
          and (
            "data_class" not in input_port
            or "data_class" not in output_port
            or input_port["data_class"] == output_port["data_class"]
          )
        )
        if generic and source.get("priority", 0) != 0:
          raise SetupDiagnostic(
            path,
            "edge_qos_unavailable",
            "EI publication FIFO does not support priority",
          )
        if not generic and not any(
          route.get("source_type") == source_type
          and route.get("output") == source["output"]
          and route.get("target_type") == target_type
          and route.get("input") == input_name
          and route.get("data_type") == input_port["data_type"]
          and route.get("delivery_mode")
          == input_port.get("delivery_mode")
          == output_port.get("delivery_mode")
          and route.get("transport")
          == input_port.get("transport")
          == output_port.get("transport")
          and route.get("contract")
          == input_port.get("contract")
          == output_port.get("contract")
          for route in routes
        ):
          raise SetupDiagnostic(
            path, "invalid_node_input", "local route is not declared"
          )
        # SDK stateful feedback callbacks only latch bounded input; the SDK
        # forbids publication on their callback stack. An independently owned
        # task decides whether and when to consume that state.
        stateful_feedback = (
          generic
          and "package" not in instance
          and f"stateful_feedback_v1:{input_name}"
          in registry[target_type].get("capabilities", [])
        )
        if not stateful_feedback:
          edges[source["node"]].add(target)
  # Ordinary publication edges must remain acyclic; only the explicitly
  # declared SDK stateful-feedback boundary above breaks dependency cycles.
  pending = {path: 0 for path in instances}
  for targets in edges.values():
    for target in targets:
      pending[target] += 1
  ready = [path for path, count in pending.items() if count == 0]
  visited = 0
  while ready:
    source = ready.pop()
    visited += 1
    for target in edges[source]:
      pending[target] -= 1
      if pending[target] == 0:
        ready.append(target)
  if visited != len(instances):
    raise SetupDiagnostic(
      "/graph", "invalid_node_input", "local node routes contain a cycle"
    )


def _validate_ei_projection(
  graph: dict[str, Any],
  *,
  validate_edges: bool,
  registry: dict[str, dict[str, Any]],
  routes: list[dict[str, Any]] | None = None,
) -> None:
  """Admit registered EI instances and their explicitly declared local routes."""
  cores = graph.get("cores")
  if not isinstance(cores, dict) or set(cores) != {"ei"}:
    raise SetupDiagnostic(
      "/graph/cores", "invalid_graph", "EI requires its isolated ei core"
    )
  core = cores["ei"]
  layers = core.get("layers") if isinstance(core, dict) else None
  if not isinstance(layers, dict):
    raise SetupDiagnostic(
      "/graph/cores/ei/layers", "invalid_graph", "EI layers must be an object"
    )
  for layer_id, layer in layers.items():
    layer_path = f"/graph/cores/ei/layers/{_pointer_segment(layer_id)}"
    groups = layer.get("groups") if isinstance(layer, dict) else None
    if not isinstance(groups, dict):
      raise SetupDiagnostic(layer_path, "invalid_graph", "EI layer requires groups")
    for group_id, group in groups.items():
      group_path = f"{layer_path}/groups/{_pointer_segment(group_id)}"
      nodes = group.get("nodes") if isinstance(group, dict) else None
      if not isinstance(nodes, dict):
        raise SetupDiagnostic(group_path, "invalid_graph", "EI group requires nodes")
      for node_id, node in nodes.items():
        node_path = f"{group_path}/nodes/{_pointer_segment(node_id)}"
        node_type = node.get("node_type") if isinstance(node, dict) else None
        spec = registry.get(node_type) if isinstance(node_type, str) else None
        placement = (spec["layer"], spec["group"]) if spec is not None else None
        if placement is None:
          raise SetupDiagnostic(
            f"{node_path}/node_type",
            "unsupported_node_type_version",
            f"unsupported EI type {node_type!r}",
          )
        if placement != (layer_id, group_id):
          raise SetupDiagnostic(
            f"{node_path}/node_type",
            "invalid_node_placement",
            f"{node_type} belongs at ei/{placement[0]}/{placement[1]}",
          )
        assert spec is not None
        definition = (
          definitions().get(node_type) if isinstance(node_type, str) else None
        )
        if definition is not None and definition.graph_error is not None:
          raise SetupDiagnostic(
            f"{node_path}/node_type",
            definition.graph_error,
            f"EI node is unavailable for graph execution: {definition.graph_error}",
          )
        custom = definition is None
        if custom:
          pin = node.get("package")
          if not isinstance(pin, dict) or pin != {
            "id": spec["_package_id"],
            "version": spec["_package_version"],
          }:
            raise SetupDiagnostic(
              f"{node_path}/package",
              "package_pin_mismatch",
              "EI node package pin does not match its registered release",
            )
        settings = node.get("settings", {})
        try:
          validate_extensions(spec, settings)
        except (ValueError, TypeError, KeyError) as exc:
          raise SetupDiagnostic(
            node_path, "invalid_node_settings", "EI node extensions are invalid"
          ) from exc
        valid_settings = (
          _valid_custom_settings(settings, spec.get("settings", []))
          if custom
          else isinstance(settings, dict) and not settings
        )
        if definition is not None:
          try:
            settings = definition.validate_settings(settings)
            valid_settings = True
          except (ValueError, TypeError):
            valid_settings = False
        if (
          set(node)
          - {
            "id",
            "label",
            "description",
            "node_type",
            "settings",
            "inputs",
            "package",
            "debug_inputs",
            "debug_endpoints",
          }
          or not valid_settings
        ):
          raise SetupDiagnostic(
            node_path, "invalid_node_settings", "EI node settings are invalid"
          )
        inputs = node.get("inputs", {})
        if definition is not None:
          allowed_ports = definition.input_names()
        else:
          allowed_ports = {item["name"] for item in spec.get("inputs", [])}
        for field, allowed in (
          ("debug_inputs", allowed_ports),
          ("debug_endpoints", {item["name"] for item in spec.get("endpoints", [])}),
        ):
          selected = node.get(field, [])
          if (
            not isinstance(selected, list)
            or len(selected) > 64
            or any(
              not isinstance(port, str) or port not in allowed for port in selected
            )
            or len(set(selected)) != len(selected)
            or (
              selected
              and (
                spec.get("kind") != "software"
                or spec.get("layer") == "dispatcher"
                or spec.get("safety_adapter_type") is not None
              )
            )
          ):
            raise SetupDiagnostic(
              node_path,
              "invalid_" + field,
              f"{field} must name distinct admitted declarations",
            )
        if not isinstance(inputs, dict) or set(inputs) - allowed_ports:
          raise SetupDiagnostic(
            f"{node_path}/inputs",
            "unsupported_node_port",
            "EI stage has an unsupported input port",
          )
        for input_name, binding in inputs.items():
          path = f"{node_path}/inputs/{input_name}"
          sources = _input_sources(binding, path)
          if definition is not None and definition.validate_input_binding is not None:
            try:
              definition.validate_input_binding(settings, input_name, sources)
            except ValueError as error:
              raise SetupDiagnostic(path, "invalid_node_input", str(error)) from error
  if validate_edges:
    _validate_local_routes(
      graph, registry, routes if routes is not None else claims()[0]
    )


def _reply(
  data: Any = None, diagnostics: list[dict[str, str]] | None = None
) -> dict[str, Any]:
  issues = diagnostics or []
  return {
    "schema_version": SCHEMA_VERSION,
    "ok": not issues,
    "data": data,
    "diagnostics": issues,
  }


def _read_values() -> ManagedValues:
  try:
    payload = json.load(sys.stdin)
  except (ValueError, UnicodeDecodeError) as exc:
    raise ValueError(f"invalid JSON input: {exc}") from exc
  if not isinstance(payload, dict):
    raise TypeError("input must be a JSON object")
  if payload.get("schema_version") != SCHEMA_VERSION:
    raise ValueError(f"schema_version must be {SCHEMA_VERSION}")
  return ManagedValues.model_validate(payload.get("values", {}))


def _read_setup_request() -> dict[str, Any]:
  """Read one bounded graph setup request without touching runtime state."""
  raw = (
    sys.stdin.buffer.read(MAX_SETUP_INPUT_BYTES + 1)
    if hasattr(sys.stdin, "buffer")
    else sys.stdin.read(MAX_SETUP_INPUT_BYTES + 1).encode("utf-8")
  )
  if len(raw) > MAX_SETUP_INPUT_BYTES:
    raise ValueError("setup request exceeds 1 MiB")
  try:
    request = json.loads(raw)
  except (ValueError, UnicodeDecodeError) as exc:
    raise ValueError(f"invalid JSON input: {exc}") from exc
  if not isinstance(request, dict):
    raise TypeError("setup request must be an object")
  return _validate_setup_request(request)


def _validate_setup_request(request: dict[str, Any]) -> dict[str, Any]:
  """Validate one decoded setup request for either supported transport."""
  if request.get("op") == "identity":
    if set(request) != {"schema_version", "op", "core"}:
      raise ValueError("identity request fields must be schema_version, op, core")
    if request["schema_version"] != SETUP_SCHEMA_VERSION:
      raise ValueError(f"setup schema_version must be {SETUP_SCHEMA_VERSION}")
    if request["core"] != "ei":
      raise ValueError("setup core must be ei")
    return request
  if set(request) != {
    "schema_version",
    "op",
    "core",
    "revision",
    "graph",
    "endpoints",
    "packages",
  }:
    raise ValueError(
      "setup request fields must be schema_version, op, core, revision, graph, endpoints, packages"
    )
  if request["schema_version"] != SETUP_SCHEMA_VERSION:
    raise ValueError(f"setup schema_version must be {SETUP_SCHEMA_VERSION}")
  if request["op"] not in {"catalog", "options", "validate", "render"}:
    raise ValueError("setup op must be catalog, options, validate, or render")
  if request["core"] != "ei":
    raise ValueError("setup core must be ei")
  if (
    not isinstance(request["revision"], str) or not 1 <= len(request["revision"]) <= 128
  ):
    raise ValueError("setup revision must be a 1-128 character string")
  graph = request["graph"]
  try:
    registry = load_registry(request["packages"])
  except (NodeRegistryError, OSError, ValueError, TypeError) as exc:
    raise SetupDiagnostic("/packages", "invalid_node_registry", str(exc)) from exc
  _validate_ei_graph(
    graph,
    validate_edges=request["op"] not in {"catalog", "options"},
    registry=registry,
    routes=[*claims()[0], *load_claims(request["packages"], registry)[0]],
  )
  if not isinstance(request["endpoints"], dict):
    raise TypeError("setup endpoints must be an object")
  if not isinstance(request["packages"], list) or len(request["packages"]) > 256:
    raise ValueError("setup packages must be an array of at most 256 entries")
  return request


def _setup_values(request: dict[str, Any]) -> ManagedValues:
  """Project EI settings from IsOS-resolved endpoints and its graph core."""
  endpoints = request["endpoints"]
  northbound = endpoints.get("ei_northbound", {})
  gateway = endpoints.get(
    "eos_gateway",
    {"transport": "tcp", "host": "127.0.0.1", "port": DEFAULT_EOS_GRPC_PORT},
  )
  if not isinstance(northbound, dict) or not isinstance(gateway, dict):
    raise TypeError("ei_northbound and eos_gateway endpoints must be objects")
  if gateway.get("transport", "tcp") not in {"tcp", "uds"}:
    raise ValueError("endpoints.eos_gateway.transport must be tcp or uds")
  server = {
    "host": northbound.get("host", "127.0.0.1"),
    "port": northbound.get("port", DEFAULT_EI_PORT),
  }
  if gateway.get("transport", "tcp") == "uds":
    gateway_values = {"transport": "uds", "path": gateway.get("path")}
  else:
    gateway_values = {
      "transport": "tcp",
      "host": gateway.get("host", "127.0.0.1"),
      "grpc_port": gateway.get("port", DEFAULT_EOS_GRPC_PORT),
    }
  return ManagedValues.model_validate({"server": server, "gateway": gateway_values})


def _setup_reply(request: dict[str, Any]) -> dict[str, Any]:
  op = request["op"]
  if op == "identity":
    return {
      "schema_version": SETUP_SCHEMA_VERSION,
      "ok": True,
      "diagnostics": [],
      "files": [],
      "identity": {
        "core": "ei",
        "product_version": product_version(),
        "graph_version": "0.2.1",
        "node_type_version": "0.2",
        "supported_graph_versions": list(SUPPORTED_GRAPH_VERSIONS),
        "supported_node_type_versions": list(SUPPORTED_NODE_TYPE_VERSIONS),
        "supported_node_types": sorted(
          node_id
          for node_id, definition in definitions().items()
          if definition.graph_error != "isolated_node_only"
        ),
        "features": list(SETUP_FEATURES),
        "setup_schema_version": SETUP_SCHEMA_VERSION,
      },
    }
  if op == "catalog":
    builtin_definitions = definitions()
    registry = load_registry(request["packages"])
    package_routes, package_bridges = load_claims(request["packages"], registry)
    builtin_routes, builtin_data_types = claims()
    return {
      "schema_version": SETUP_SCHEMA_VERSION,
      "ok": True,
      "diagnostics": [],
      "files": [],
      "catalog": {
        "profiles": [_profile()],
        "stage_types": [
          definition.catalog() for definition in builtin_definitions.values()
        ]
        + [
          {key: value for key, value in spec.items() if not key.startswith("_")}
          for node_id, spec in registry.items()
          if node_id not in builtin_definitions
        ],
        "routed_edges": [],
        "port_routes": builtin_routes + package_routes,
        "bridge_adapters": [
          {"core": "ei", "adapter": "unix_socket", "node_type": definition.id}
          for definition in builtin_definitions.values()
          if definition.bridge
        ]
        + package_bridges,
        "data_types": builtin_data_types,
        "defaults": ManagedValues().model_dump(mode="json"),
      },
    }
  if op == "options":
    return {
      "schema_version": SETUP_SCHEMA_VERSION,
      "ok": True,
      "diagnostics": [],
      "files": [],
      "catalog": {"setting_options": []},
    }
  values = _setup_values(request)
  return {
    "schema_version": SETUP_SCHEMA_VERSION,
    "ok": True,
    "diagnostics": [],
    "files": _render(values)["files"] if op == "render" else [],
  }


def _toml_string(value: str) -> str:
  return json.dumps(value, ensure_ascii=False)


def _render(values: ManagedValues) -> dict[str, Any]:
  gateway = values.gateway
  server = values.server
  content = (
    "# Managed by IsOS; other EI settings layer from factory configuration.\n"
    'default = "isos"\n\n'
    "[server]\n"
    f"host = {_toml_string(server.host)}\n"
    f"port = {server.port}\n"
    f"status_frequency_hz = {server.status_frequency_hz}\n"
  )
  content += "\n[modes.isos.gateway]\n"
  if gateway.transport == "uds":
    content += f'transport = "uds"\npath = {_toml_string(gateway.path or "")}\n'
  else:
    content += (
      'transport = "tcp"\n'
      f"host = {_toml_string(gateway.host or '')}\n"
      f"grpc_port = {gateway.grpc_port}\n"
    )
  return {"files": [{"path": "ei/ei.toml", "content": content}]}


def _profile() -> dict[str, Any]:
  settings_fields = [
    {
      "name": "server.host",
      "type": "string",
      "label": "Listener host",
      "description": "Address for the EI northbound WebSocket listener.",
      "default": "127.0.0.1",
      "required": True,
    },
    {
      "name": "server.port",
      "type": "integer",
      "label": "Listener port",
      "description": "Port for the EI northbound WebSocket listener.",
      "default": DEFAULT_EI_PORT,
      "min": 1,
      "max": 65535,
      "required": True,
    },
    {
      "name": "server.status_frequency_hz",
      "type": "number",
      "label": "Status frequency (Hz)",
      "description": "Rate of health status updates; 0.5 sends one update every two seconds.",
      "default": 0.5,
      "exclusive_min": 0,
      "required": True,
    },
    {
      "name": "gateway.transport",
      "type": "enum",
      "label": "EOS transport",
      "description": "Connection type for the EOS gateway.",
      "default": "tcp",
      "options": ["uds", "tcp"],
      "required": True,
    },
    {
      "name": "gateway.host",
      "type": "string",
      "label": "EOS host",
      "description": "EOS gateway address when using TCP; omit for a Unix socket.",
      "default": "127.0.0.1",
    },
    {
      "name": "gateway.grpc_port",
      "type": "integer",
      "label": "EOS gRPC port",
      "description": "EOS gateway port when using TCP.",
      "default": DEFAULT_EOS_GRPC_PORT,
      "min": 1,
      "max": 65535,
    },
    {
      "name": "gateway.path",
      "type": "absolute_path",
      "label": "EOS socket path",
      "description": "Absolute Unix socket path when using UDS; omit for TCP.",
    },
  ]
  return {
    "id": "ei.agent",
    "version": PROFILE_VERSION,
    "template": "process",
    "inputs": [
      {
        "name": "eos",
        "type": "grpc",
        "required": True,
        "contracts": REQUIRED_CONTRACTS,
        "transports": ["uds", "tcp"],
      }
    ],
    "outputs": [],
    "settings_fields": settings_fields,
    "fields": {
      "server.host": {"type": "string", "default": "127.0.0.1"},
      "server.port": {"type": "integer", "default": DEFAULT_EI_PORT},
      "gateway.transport": {"type": "enum", "values": ["uds", "tcp"]},
      "gateway.path": {"type": "absolute_path"},
    },
    "provides": [],
    "requires": REQUIRED_CONTRACTS,
    "readiness": {
      "kind": "tcp",
      "host_field": "server.host",
      "port_field": "server.port",
    },
  }


def main(argv: list[str] | None = None) -> int:
  """Emit one versioned JSON reply; never create files or start runtime services."""
  public_name = "ei-config"
  parser = argparse.ArgumentParser(prog=public_name)
  parser.add_argument(
    "operation",
    choices=[
      "describe",
      "defaults",
      "profiles",
      "render",
      "validate",
      "setup",
      "owner",
    ],
  )
  parser.add_argument(
    "--json", action="store_true", help="JSON is the only output format"
  )
  parser.add_argument("--socket", help="Absolute private Unix socket for owner service")
  args = parser.parse_args(argv)
  operation = args.operation
  if operation == "owner":
    if not args.socket:
      parser.error("owner requires --socket")
    from ei.core.system.owner_service import serve

    return serve(args.socket)
  try:
    if operation == "setup":
      response = _setup_reply(_read_setup_request())
    elif operation == "describe":
      response = _reply(
        {
          "component": "ei",
          "version": product_version(),
          "provides": [],
          "requires": REQUIRED_CONTRACTS,
          "profile_version": PROFILE_VERSION,
        }
      )
    elif operation == "defaults":
      response = _reply(ManagedValues().model_dump(mode="json"))
    elif operation == "profiles":
      response = _reply([_profile()])
    else:
      values = _read_values()
      response = _reply(
        _render(values)
        if operation == "render"
        else {"values": values.model_dump(mode="json")}
      )
  except SetupDiagnostic as exc:
    response = {
      "schema_version": SETUP_SCHEMA_VERSION,
      "ok": False,
      "diagnostics": [{"path": exc.path, "code": exc.code, "message": str(exc)}],
      "files": [],
    }
  except ValidationError as exc:
    diagnostics = [
      {
        "path": ("endpoints." if operation == "setup" else "values.")
        + ".".join(str(part) for part in item["loc"]),
        "code": str(item["type"]),
        "message": str(item["msg"]),
      }
      for item in exc.errors()
    ]
    response = (
      {
        "schema_version": SETUP_SCHEMA_VERSION,
        "ok": False,
        "diagnostics": diagnostics,
        "files": [],
      }
      if operation == "setup"
      else _reply(diagnostics=diagnostics)
    )
  except (TypeError, ValueError) as exc:
    diagnostics = [{"path": "$", "code": "invalid_input", "message": str(exc)}]
    response = (
      {
        "schema_version": SETUP_SCHEMA_VERSION,
        "ok": False,
        "diagnostics": diagnostics,
        "files": [],
      }
      if operation == "setup"
      else _reply(diagnostics=diagnostics)
    )
  json.dump(response, sys.stdout, ensure_ascii=False, separators=(",", ":"))
  sys.stdout.write("\n")
  return 0 if response["ok"] else 2
