"""SDK metadata expresses owner authority without granting transport execution."""

import itertools
import threading

import pytest
from ei.lib.node import Field, Node, Payload, Settings, Setup, compile_node, node, start

_ids = itertools.count()


class Message(Payload):
  value: int


class Receiver(Node):
  def receive(self, value):
    pass


def declarations():
  receiver = object.__new__(Receiver)
  receiver._prepare_setup()
  return Setup(receiver, "ei.bridge.sdk.metadata@v0.2"), receiver


def identifier():
  return f"ei.bridge.sdk.metadata{next(_ids)}@v0.2"


def test_routes_derive_exact_claims_from_port_carrier_and_contract():
  setup, receiver = declarations()
  setup.input("incoming", Message, receiver.receive, transport="unix_socket")
  setup.output("local", Message)
  setup.output("external", Message, transport="unix_socket")
  setup.ingress("incoming", "isos.ui.button.trigger@v0.2", "activation")
  setup.route("local", "ei.bridge.sdk.consumer@v0.2", "input")
  setup.route("external", "eos.interface.ingress.trigger@v0.2", "activation")
  assert [route["transport"] for route in setup.routes] == [
    "unix_socket",
    "in_process",
    "unix_socket",
  ]
  assert all(
    route["data_type"] == setup.outputs["local"].codec.descriptor["id"]
    for route in setup.routes
  )
  assert setup.routes[0]["contract"] == setup.inputs["incoming"].catalog()["contract"]
  with pytest.raises(ValueError, match="duplicate"):
    setup.route("external", "eos.interface.ingress.trigger@v0.2", "activation")
  for output, target in (
    ("local", "eos.interface.ingress.trigger@v0.2"),
    ("external", "ei.bridge.sdk.consumer@v0.2"),
  ):
    with pytest.raises(ValueError, match="carrier"):
      setup.route(output, target, "input")
  with pytest.raises(ValueError, match="endpoint"):
    setup.route("local", "arbitrary.target", "input")
  with pytest.raises(ValueError, match="declared output"):
    setup.route("missing", "ei.bridge.sdk.consumer@v0.2", "input")


def test_owner_inputs_keep_runtime_validation_without_graph_visibility():
  class PrivateMessage(Message):
    @classmethod
    def model_json_schema(cls, **kwargs):
      raise AssertionError("owner-local model must never be projected")

  @node(identifier())
  class OwnerInputs(Node):
    def setup(self, setup):
      setup.input("visible", Message, self.receive, required=False)
      setup.input("internal", Message, self.receive, owner_only=True)
      setup.owner_input("hidden", PrivateMessage, self.receive)
      self.result = setup.output("result", Message)

    def receive(self, value):
      self.result.publish(value)

  spec = compile_node(OwnerInputs)
  assert spec.definition().input_names() == {"visible"}
  assert len(spec.export()["data_types"]) == 1
  assert spec.export()["runtime"]["inputs"]["hidden"]["local_model"].endswith(
    "PrivateMessage"
  )
  assert [p["name"] for p in spec.catalog()["inputs"]] == ["visible", "internal"]
  outputs = []
  owner = start(OwnerInputs, emit=outputs.append)
  try:
    owner.input({"port": "hidden", "payload": {"value": 4}})
    assert outputs == [{"port": "result", "payload": {"value": 4}}]
    with pytest.raises(ValueError):
      owner.input({"port": "hidden", "payload": {"value": "invalid"}})
    assert owner.ready()
  finally:
    owner.stop()
  setup, receiver = declarations()
  setup.owner_input("private", Message, receiver.receive)
  with pytest.raises(ValueError, match="graph-connectable"):
    setup.ingress("private", "ei.bridge.sdk.consumer@v0.2", "output")


@pytest.mark.parametrize(
  "options",
  [
    {"transport": "tcp"},
    {"owner_only": 1},
    {"hidden": True},
    {"description": ""},
    {"hidden": True, "owner_only": True, "transport": "unix_socket"},
  ],
)
def test_invalid_port_authority_and_carrier_metadata_reject(options):
  setup, receiver = declarations()
  with pytest.raises((TypeError, ValueError)):
    setup.input("input", Message, receiver.receive, **options)
  with pytest.raises(ValueError, match="owner-only"):
    setup.output("output", Message, owner_only=True)


def test_unavailable_declaration_cannot_be_started():
  @node(
    identifier(),
    graph_error="missing_model_package",
    availability="requires_verified_model",
    package_required=True,
    implementation="built_in",
  )
  class Unavailable(Node):
    def on_start(self):
      raise AssertionError("unavailable declaration started")

  definition = compile_node(Unavailable).definition()
  assert (
    definition.graph_error == "missing_model_package"
    and definition.runtime_factory is None
  )
  assert definition.catalog()["package_required"] is True
  with pytest.raises(ValueError, match="missing_model_package"):
    start(Unavailable)


def test_settings_defined_timeout_fences_and_retries_unconfirmed_stop():
  release = threading.Event()

  class Config(Settings):
    timeout: float = Field(default=0.05, ge=0.01, le=0.2)

  @node(identifier(), settings=Config, stop_timeout="timeout")
  class SlowStop(Node):
    def on_stop(self):
      release.wait()

  owner = start(SlowStop, settings={"timeout": 0.02})
  try:
    with pytest.raises(RuntimeError, match="Stop unconfirmed"):
      owner.stop()
    assert not owner.ready()
  finally:
    release.set()
    owner.stop()


@pytest.mark.parametrize("timeout", ["missing", "text", "unbounded"])
def test_settings_defined_timeout_requires_a_bounded_numeric_field(timeout):
  class Config(Settings):
    text: str = "slow"
    unbounded: float = 1.0

  with pytest.raises(ValueError, match="Stop timeout setting"):
    node(identifier(), settings=Config, stop_timeout=timeout)(Receiver)


def test_direction_and_endpoint_roles_are_projected_per_port():
  @node(identifier())
  class Operations(Node):
    def setup(self, setup):
      setup.input("shared", Message, self.receive)
      setup.input("ordinary", Message, self.receive)
      setup.output("ordinary", Message)
      setup.output("result", Message)
      setup.output("progress", Message)
      setup.output("reply", Message)
      setup.endpoint("ask", "service", "shared", "result", self.call)
      setup.endpoint(
        "work", "action", "shared", "result", self.call, feedback="progress"
      )
      setup.endpoint("again", "service", "shared", "reply", self.call)

    def call(self, value, context):
      return value

    def receive(self, value):
      pass

  spec = compile_node(Operations)
  catalog = spec.catalog()
  assert "interaction_roles" not in catalog
  shared = ["action", "service"]
  assert [(p["port_type"], p.get("port_types")) for p in catalog["inputs"]] == [
    ("action", shared),
    ("sub", None),
  ]
  assert [(p["port_type"], p.get("port_types")) for p in catalog["outputs"]] == [
    ("pub", None),
    ("action", shared),
    ("action", None),
    ("service", None),
  ]
  assert spec.export()["runtime"]["inputs"]["shared"]["port_types"] == shared
  assert spec.export()["node_type"] == catalog
  assert spec.inputs["shared"].port_type == "action"
  catalog["inputs"][0]["port_types"].clear()
  assert spec.inputs["shared"].catalog()["port_types"] == shared


@pytest.mark.parametrize(
  "overrides",
  [
    {"port_type": "service"},
    {"port_types": ["action", "service"]},
    {"endpoint_roles": ("action",)},
  ],
)
def test_port_type_cannot_override_direction_or_endpoint_binding(overrides):
  setup, receiver = declarations()
  with pytest.raises(ValueError, match="derive"):
    setup.input("input", Message, receiver.receive, **overrides)
  with pytest.raises(ValueError, match="derive"):
    setup.output("output", Message, **overrides)


def test_node_schema_accepts_legacy_ports_and_checks_new_role_shape():
  import json
  from pathlib import Path

  from jsonschema import Draft202012Validator

  path = (
    Path(__file__).parents[3]
    / "contract/foundation/schemas/graph/node-type.v3.schema.json"
  )
  schema = json.loads(path.read_text())
  Draft202012Validator.check_schema(schema)
  validator = Draft202012Validator(schema)
  setup, receiver = declarations()
  setup.input("sample", Message, receiver.receive)
  setup.output("result", Message)
  candidate = {
    "id": setup.id,
    "core": "ei",
    "layer": "bridge",
    "group": "sdk",
    "kind": "software",
    "lifecycle": "internal",
    "capabilities": [],
    "settings": [],
    "inputs": [setup.inputs["sample"].catalog()],
    "outputs": [setup.outputs["result"].catalog()],
  }
  validator.validate(candidate)
  for direction in ("inputs", "outputs"):
    candidate[direction][0].pop("port_type")
  candidate["interaction_roles"] = ["subscriber", "publisher"]
  validator.validate(candidate)
  candidate.pop("interaction_roles")
  primary = candidate["inputs"][0]
  primary.update(port_type="action", port_types=["action", "service"])
  validator.validate(candidate)
  for invalid in [
    {"port_type": "pub"},
    {"port_type": "unknown"},
    {"port_types": ["action", "service"]},
    {"port_type": "action", "port_types": ["action"]},
    {"port_type": "action", "port_types": ["service", "action"]},
    {"port_type": "service", "port_types": ["action", "service"]},
  ]:
    candidate["inputs"] = [{**setup.inputs["sample"].catalog(), **invalid}]
    assert not validator.is_valid(candidate)
