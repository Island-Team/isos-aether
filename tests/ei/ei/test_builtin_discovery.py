"""Trusted descriptor discovery, catalog consistency and lazy runtime construction."""

from __future__ import annotations

import dataclasses
import inspect
import json
import shutil
import subprocess
import sys
from pathlib import Path

import pytest
from ei.core.system.builtins import claims, collect, create, definitions
from ei.lib.node.definition import REGISTRY
from ei.lib.node.types import NodeContext


def test_discovery_is_deterministic_and_catalogs_have_one_identity():
  nodes = definitions()
  assert list(nodes) == sorted(nodes)
  for identifier, definition in nodes.items():
    assert definition.catalog()["id"] == identifier
    authored_description = REGISTRY[identifier].cls.__doc__
    assert authored_description and authored_description.strip(), identifier
    assert definition.catalog()["description"] == inspect.cleandoc(authored_description)
    assert definition.placement == (
      definition.catalog()["layer"],
      definition.catalog()["group"],
    )
    assert definition.input_names() <= {
      port["name"] for port in definition.catalog()["inputs"]
    }
  routes, data_types = claims()
  assert len({value["id"] for value in data_types}) == len(data_types)
  assert routes
  routes.clear()
  assert claims()[0]  # Caller mutation cannot alter shipped claims.


@pytest.mark.parametrize(
  "change,reason",
  [
    ({"id": "ei.invalid"}, "invalid"),
    ({"runtime_factory": None}, "missing"),
    ({"runtime_factory": "outside:factory"}, "invalid"),
    ({"graph_inputs": frozenset({"undeclared"})}, "unknown"),
  ],
)
def test_invalid_definition_fails_before_runtime_import(change, reason):
  definition = definitions()["ei.cognition.model.openai@v0.2"]
  with pytest.raises(ValueError, match=reason):
    collect([dataclasses.replace(definition, **change)])


def test_duplicate_and_mismatched_catalog_identity_reject():
  definition = definitions()["ei.cognition.model.openai@v0.2"]
  with pytest.raises(ValueError, match="duplicate"):
    collect([definition, definition])
  broken = dataclasses.replace(definition, catalog_factory=lambda *_: {"id": "other"})
  with pytest.raises(ValueError, match="identity mismatch"):
    collect([broken])


def test_isolated_availability_cannot_be_bypassed():
  definition = definitions()["ei.cognition.policy.vla@v0.2"]
  with pytest.raises(ValueError, match=definition.graph_error):
    create(definition, NodeContext({"settings": {}}, "run", "a" * 64), lambda _: None)


@pytest.mark.parametrize("packaged", [False, True])
def test_new_shipped_descriptor_drives_registry_catalog_validation_and_factory(
  tmp_path,
  packaged,
):
  group = tmp_path / "cognition" / "context"
  group.mkdir(parents=True)
  (group.parent / "__init__.py").write_text("")
  (group / "__init__.py").write_text("")
  source = group / "extra.py"
  misplaced = group / "misplaced.py"
  if packaged:
    source = group / "extra" / "__init__.py"
    source.parent.mkdir()
    (source.parent / "unused.py").write_text(
      "raise AssertionError('unexpected import')\n"
    )
    misplaced = group / "misplaced"
  source.write_text("""from ei.lib.node import Node, Payload, Setup, node

class Value(Payload):
  pass

@node("ei.cognition.context.extra@v0.2")
class Extra(Node):
  \"\"\"Extra fixture.\"\"\"
  def setup(self, setup: Setup):
    self.result = setup.output("fixture", Value)
    setup.input("fixture", Value, self.receive)
  def receive(self, value):
    self.result.publish(value)
""")
  script = """import json, sys
import ei.node
import ei.node.node
ei.node.__path__ = [sys.argv[1]]
from ei.core.system.builtins import definitions
from ei.core.system.setup import _setup_reply, _validate_ei_graph
assert "ei.core.system.node_runtime" not in sys.modules
assert "ei.node.cognition.model.infer.runtime" not in sys.modules
identifier = "ei.cognition.context.extra@v0.2"
assert "ei.node.cognition.context.extra" not in sys.modules
assert set(definitions()) == {identifier}
assert _setup_reply({"op":"catalog","packages":[]})["catalog"]["stage_types"][0]["id"] == identifier
graph = {"version":"0.2.1","cores":{"ei":{"layers":{"cognition":{"groups":{"context":{"nodes":{"extra":{"node_type":identifier}}}}}}}}}
_validate_ei_graph(graph)
from ei.core.system.owner_service import _OwnerServer, _Handler
server = _OwnerServer(sys.argv[1] + "/owner.sock", _Handler)
try:
  server.start_nodes(graph, [], "run", "a" * 64)
  node = server.custom_nodes["ei/cognition/context/extra"]
  assert node.ready()
  node.input({"port":"fixture","payload":{}})
  assert len(server.node_outputs["ei/cognition/context/extra"]) == 1
finally:
  server.server_close()
print("discovered and constructed")
"""
  result = subprocess.run(
    [sys.executable, "-c", script, str(tmp_path)],
    capture_output=True,
    text=True,
    check=False,
  )
  assert result.returncode == 0, result.stderr
  (source.parent if packaged else source).rename(misplaced)
  rejected = subprocess.run(
    [sys.executable, "-c", script, str(tmp_path)],
    capture_output=True,
    text=True,
    check=False,
  )
  assert rejected.returncode != 0
  assert "built-in node module must match its identity" in rejected.stderr
  assert result.stdout.strip() == "discovered and constructed"


def test_settings_defaults_and_bounds_are_shared_with_catalog():
  definition = definitions()["ei.cognition.model.openai@v0.2"]
  configured = definition.validate_settings({"retained_results": 12})
  fields = {value["name"]: value for value in definition.catalog()["settings_fields"]}
  assert configured["retained_results"] == 12
  assert configured["timeout_seconds"] == fields["timeout_seconds"]["default"]
  with pytest.raises(ValueError):
    definition.validate_settings(
      {"retained_results": fields["retained_results"]["max"] + 1}
    )


def test_each_shipped_node_can_be_removed_by_its_declaration_alone(tmp_path):
  import ei.node

  root = tmp_path / "node"
  shutil.copytree(
    Path(ei.node.__file__).parent, root, ignore=shutil.ignore_patterns("__pycache__")
  )
  identifiers = set(definitions())
  script = """import json, sys
import ei.node
ei.node.__path__ = [sys.argv[1]]
from ei.core.system.setup import _setup_reply
catalog = _setup_reply({"op": "catalog", "packages": []})["catalog"]
print(json.dumps([node["id"] for node in catalog["stage_types"]]))
"""
  for identifier in sorted(identifiers):
    module = root.joinpath(*identifier.split("@")[0].split(".")[1:])
    declaration = module / "__init__.py"
    if not declaration.is_file():
      declaration = module.with_suffix(".py")
    hidden = declaration.rename(tmp_path / "hidden.py")
    try:
      result = subprocess.run(
        [sys.executable, "-B", "-c", script, str(root)],
        capture_output=True,
        text=True,
        check=False,
      )
      assert result.returncode == 0, f"{identifier}: {result.stderr}"
      assert set(json.loads(result.stdout)) == identifiers - {identifier}
    finally:
      hidden.rename(declaration)


def test_conflicting_payload_and_missing_runtime_fail_explicitly():
  definition = definitions()["ei.cognition.model.openai@v0.2"]
  data_type = {**definition.data_types[0], "purpose": "conflicting fixture"}
  other = dataclasses.replace(
    definition,
    id="ei.cognition.model.other@v0.2",
    catalog_factory=lambda identifier, *_: {
      **definition.catalog(),
      "id": identifier,
    },
    data_types=(data_type,),
  )
  with pytest.raises(ValueError, match="conflicting"):
    collect([definition, other])
  missing = dataclasses.replace(
    definition, runtime_factory="ei.lib.node.runtime:missing"
  )
  with pytest.raises(ValueError, match="builtin_runtime_unavailable"):
    create(missing, NodeContext({"settings": {}}, "run", "a" * 64), lambda _: None)


@pytest.mark.parametrize(
  "identifier",
  [
    "ei.cognition.intent.context@v0.2",
    "ei.cognition.perception.admission@v0.2",
    "ei.cognition.state.arm_status@v0.2",
    "ei.cognition.context.builder@v0.2",
    "ei.cognition.missions.queue@v0.2",
    "ei.cognition.decision.planner@v0.2",
    "ei.cognition.memory.recall@v0.2",
    "ei.cognition.memory.remember@v0.2",
    "ei.cognition.intent.forwarder@v0.2",
    "ei.cognition.model.parse@v0.2",
    "ei.mission.command.translator@v0.2",
    "ei.mission.decision.history@v0.2",
    "ei.mission.decision.planner@v0.2",
    "ei.mission.decision.system2@v0.2",
    "ei.mission.memory.recall@v0.2",
    "ei.mission.memory.remember@v0.2",
    "ei.mission.queue.priority@v0.2",
  ],
)
def test_removed_graph_nodes_are_not_discovered_or_admitted(identifier):
  from ei.core.system.setup import SetupDiagnostic, _validate_ei_graph

  _, layer, group, _ = identifier.split(".", 3)
  assert identifier not in definitions()
  graph = {
    "version": "0.2.1",
    "cores": {
      "ei": {
        "layers": {
          layer: {"groups": {group: {"nodes": {"removed": {"node_type": identifier}}}}}
        }
      }
    },
  }
  with pytest.raises(SetupDiagnostic) as error:
    _validate_ei_graph(graph)
  assert error.value.code == "unsupported_node_type_version"


def test_catalog_matches_shipped_contracts():
  baseline = json.loads(
    (Path(__file__).parents[1] / "fixtures/builtin_catalog.json").read_text()
  )
  actual = {
    identifier: {
      "catalog": definition.catalog(),
      "graph_inputs": sorted(definition.input_names()),
      "graph_error": definition.graph_error,
      "bridge": definition.bridge,
    }
    for identifier, definition in definitions().items()
  }
  assert actual == baseline["nodes"]
  routes, payloads = claims()
  assert routes == baseline["routes"]
  import hashlib

  current = {
    p["id"]: hashlib.sha256(json.dumps(p, sort_keys=True).encode()).hexdigest()
    for p in payloads
  }
  assert {k: current[k] for k in baseline["payloads"]} == baseline["payloads"]
  assert all(
    definition.runtime_factory == "ei.lib.node.runtime:factory"
    for definition in definitions().values()
    if definition.graph_error is None
  )


def test_dependency_preflight_runs_once_for_selected_instances(monkeypatch):
  from unittest.mock import Mock

  from ei.core.system import setup

  mission = definitions()["ei.mission.decision.mission@v0.2"]
  check = Mock()
  declared = dataclasses.replace(
    mission, dependency_checks={"mission_python_v1": ("sandbox_offline", check)}
  )
  monkeypatch.setattr(setup, "definitions", lambda: collect([declared]))
  instances = {}
  graph = {
    "cores": {
      "ei": {"layers": {"mission": {"groups": {"decision": {"nodes": instances}}}}}
    }
  }
  registry = {mission.id: declared.catalog()}

  setup._validate_local_routes(graph, registry, [])
  check.assert_not_called()
  instances.update({name: {"node_type": mission.id} for name in ("first", "second")})
  setup._validate_local_routes(graph, registry, [])
  check.assert_called_once_with()
  check.side_effect = ValueError("unavailable")
  with pytest.raises(setup.SetupDiagnostic, match="unavailable") as exc:
    setup._validate_local_routes(graph, registry, [])
  assert exc.value.code == "sandbox_offline"
