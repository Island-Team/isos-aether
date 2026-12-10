"""Owner graph admission and delivery for explicit single and many sources."""

import copy
import threading
from datetime import UTC, datetime

import pytest
from ei.core.system.builtins import claims
from ei.core.system.node_registry import load_registry
from ei.core.system.owner_service import _Handler, _OwnerServer
from ei.core.system.setup import SetupDiagnostic, _validate_ei_graph

PART = "ei.cognition.context.part@v0.2"
COMPILER = "ei.cognition.context.compiler@v0.2"
ARM = "ei/cognition/context/arm"
BASE = "ei/cognition/context/base"
COMPILED = "ei/cognition/context/compiler"


def graph(binding=None):
  return {
    "version": "0.2.1",
    "cores": {
      "ei": {
        "layers": {
          "cognition": {
            "groups": {
              "context": {
                "nodes": {
                  "arm": {
                    "node_type": PART,
                    "settings": {"part_id": "arm", "source_id": "arm-status"},
                  },
                  "base": {
                    "node_type": PART,
                    "settings": {"part_id": "base", "source_id": "base-status"},
                  },
                  "compiler": {
                    "node_type": COMPILER,
                    "inputs": {
                      "section": binding
                      if binding is not None
                      else [
                        {"node": ARM, "output": "section"},
                        {"node": BASE, "output": "section"},
                      ]
                    },
                  },
                }
              }
            }
          }
        }
      }
    },
  }


@pytest.mark.parametrize("wrapped", [False, True])
def test_many_part_sources_reach_compiler_through_owner(tmp_path, wrapped):
  current = graph()
  compiler = current["cores"]["ei"]["layers"]["cognition"]["groups"]["context"][
    "nodes"
  ]["compiler"]
  if wrapped:
    compiler["inputs"]["section"] = {
      "sources": compiler["inputs"]["section"],
      "desired_rate_hz": {"min": 1},
    }
  _validate_ei_graph(current)
  server = _OwnerServer(str(tmp_path / "ei.sock"), _Handler)
  try:
    server.start_nodes(current, [], "run-1", "revision")
    processed = threading.Event()
    compiler_node = server.custom_nodes[COMPILED]
    original = compiler_node._handlers["section"]
    sections = []

    def observe_section(value):
      original(value)
      sections.append(value)
      if len(sections) == 2:
        processed.set()

    compiler_node._handlers["section"] = observe_section
    now = datetime.now(UTC).isoformat()
    for part, path in (("arm", ARM), ("base", BASE)):
      server.custom_nodes[path].input(
        {
          "port": "status",
          "payload": {
            "message_id": part + "-1",
            "source_id": part + "-status",
            "source_time": now,
            "sequence": 1,
            "part_id": part,
            "status": {"moving": False},
          },
        }
      )
    assert processed.wait(2)
    compiler_node.input(
      {
        "port": "goal",
        "payload": {
          "message_id": "goal-1",
          "source_id": "operator",
          "source_time": now,
          "sequence": 1,
          "text": "Inspect both parts",
        },
      }
    )
    compiler_node.input({"port": "compile", "payload": {"request_id": "request-1"}})
    request = server.node_outputs[COMPILED][-1]["payload"]
    assert "arm-status" in str(request) and "base-status" in str(request)
    connections = server.publication_connections
    assert connections.incoming[COMPILED, "section"] == 2
    assert len(connections.outgoing[ARM, "section"]) == 1
    assert len(connections.outgoing[BASE, "section"]) == 1
  finally:
    server.server_close()


@pytest.mark.parametrize(
  "binding",
  [
    [],
    [{"node": ARM, "output": "section"}] * 2,
    {"node": ARM, "output": "missing"},
    {"node": ARM, "output": "section", "unknown": True},
    {"sources": [], "desired_rate_hz": {"min": 1}},
    {
      "sources": {"node": ARM, "output": "section"},
      "desired_rate_hz": {"min": 2, "max": 1},
    },
  ],
)
def test_invalid_many_bindings_reject(binding):
  with pytest.raises(SetupDiagnostic):
    _validate_ei_graph(graph(binding))


def test_compatible_ports_allow_different_names_without_pair_route():
  registry = copy.deepcopy(load_registry([]))
  registry[PART]["outputs"][0]["name"] = "rendered"
  routes = claims()[0]
  for route in routes:
    if route["source_type"] == PART:
      route["output"] = "rendered"
  current = graph({"node": ARM, "output": "rendered"})
  _validate_ei_graph(current, registry=registry, routes=routes)
  _validate_ei_graph(current, registry=registry, routes=[])


def test_payload_type_and_single_cardinality_reject():
  registry = copy.deepcopy(load_registry([]))
  registry[COMPILER]["inputs"][0]["data_type"] = "text_message@v0.1"
  with pytest.raises(SetupDiagnostic, match="incompatible payload"):
    _validate_ei_graph(graph(), registry=registry)
  registry = copy.deepcopy(load_registry([]))
  registry[COMPILER]["inputs"][0]["cardinality"] = "one"
  with pytest.raises(SetupDiagnostic, match="cardinality"):
    _validate_ei_graph(graph(), registry=registry)


def test_local_cycle_rejects_before_worker_start():
  registry = copy.deepcopy(load_registry([]))
  registry[COMPILER]["outputs"] = [copy.deepcopy(registry[PART]["outputs"][0])]
  routes = claims()[0]
  cycle_route = next(
    copy.deepcopy(route) for route in routes if route["source_type"] == PART
  )
  cycle_route["source_type"] = COMPILER
  routes.append(cycle_route)
  with pytest.raises(SetupDiagnostic, match="cycle"):
    _validate_ei_graph(
      graph({"node": COMPILED, "output": "section"}), registry=registry, routes=routes
    )


def test_external_sources_remain_valid_in_isolated_projection():
  _validate_ei_graph(
    graph({"node": "eos/robot/hardware/state/arm", "output": "section"})
  )
  with pytest.raises(SetupDiagnostic, match="local source node is missing"):
    _validate_ei_graph(
      graph({"node": "ei/cognition/context/missing", "output": "section"})
    )


@pytest.mark.parametrize(
  "field,value",
  [
    ("transport", "unix_socket"),
    ("contract", {"owner": "ei", "id": "different-contract", "version": "1"}),
  ],
)
@pytest.mark.parametrize("endpoint", ["route", "source", "target"])
def test_route_carrier_and_contract_must_match_both_ports(field, value, endpoint):
  registry = copy.deepcopy(load_registry([]))
  routes = claims()[0]
  route = next(route for route in routes if route["source_type"] == PART)
  if endpoint == "route":
    route[field] = value
  elif endpoint == "source":
    registry[PART]["outputs"][0][field] = value
  else:
    registry[COMPILER]["inputs"][0][field] = value
  if endpoint == "route":
    _validate_ei_graph(graph(), registry=registry, routes=routes)
  else:
    with pytest.raises(SetupDiagnostic, match="route is not declared"):
      _validate_ei_graph(graph(), registry=registry, routes=routes)


@pytest.mark.parametrize("control", ["priority", "frequency_hz", "max"])
def test_generic_publications_reject_unimplemented_scheduling_controls(control):
  source = {"node": ARM, "output": "section"}
  if control == "max":
    binding = {"sources": source, "desired_rate_hz": {"max": 30}}
  else:
    source[control] = 1
    binding = source
  with pytest.raises(SetupDiagnostic, match="does not support priority or rate caps"):
    _validate_ei_graph(graph(binding))


def test_generic_publication_accepts_explicit_default_priority():
  _validate_ei_graph(graph({"node": ARM, "output": "section", "priority": 0}))
