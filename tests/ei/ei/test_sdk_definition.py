"""Single-file schema/catalog generation and canonical identity boundaries."""

from __future__ import annotations

import json
import runpy

import pytest
from ei.lib.node import (
  Node,
  Payload,
  Settings,
  Setup,
  compile_node,
  node,
  payload,
  shared_payload,
  start,
)
from pydantic import Field


@payload("sdk.test.definition_value@v0.1", max_bytes=128)
class Value(Payload):
  number: float = Field(ge=0, le=10)


class Config(Settings):
  label: str = "default"


@node("ei.cognition.context.definition_fixture@v0.2")
class Example(Node[Config]):
  def setup(self, setup: Setup) -> None:
    self.result = setup.output("value", Value)
    setup.input("value", Value, self.receive)

  def receive(self, value: Value) -> None:
    self.result.publish(value)


def test_typed_setup_generates_settings_schema_ports_and_validated_json():
  spec = compile_node(Example)
  export = spec.export()
  assert export["settings_schema"]["properties"]["label"]["default"] == "default"
  assert (
    export["node_type"]["inputs"][0]["data_type"] == "sdk.test.definition_value@v0.1"
  )
  assert export["data_types"][0]["schema"]["properties"]["number"]["maximum"] == 10
  outputs = []
  runtime = start(Example, emit=outputs.append)
  try:
    with pytest.raises(ValueError):
      runtime.input({"port": "value", "payload": {"number": 20}})
    runtime.input({"port": "value", "payload": {"number": 2.0}})
    assert runtime.node.settings.label == "default"
    assert outputs == [{"port": "value", "payload": {"number": 2.0}}]
  finally:
    runtime.stop()


def test_schema_and_wire_reject_unknown_fields_nonfinite_values_and_over_budget():
  codec = compile_node(Example).inputs["value"].codec
  for value in ({"number": "1"}, {"number": float("nan")}, {"number": 1, "extra": 2}):
    with pytest.raises(ValueError):
      codec.validate(value)
  assert codec.descriptor["max_payload_bytes"] == 128
  altered = codec.descriptor
  altered["schema"]["properties"]["number"]["maximum"] = 999
  with pytest.raises(ValueError):
    codec.validate({"number": 11})


def test_setup_cannot_access_runtime_settings_or_publish():
  with pytest.raises(RuntimeError, match="settings"):

    @node("ei.cognition.context.settings_during_setup@v0.2")
    class Bad(Node[Config]):
      def setup(self, setup: Setup) -> None:
        _ = self.settings.label

  with pytest.raises(RuntimeError, match="setup"):

    @node("ei.cognition.context.publish_during_setup@v0.2")
    class BadPublish(Node[Config]):
      def setup(self, setup: Setup) -> None:
        setup.output("value", Value).publish(Value(number=1))


def test_canonical_schema_identity_cannot_be_redefined_and_reference_is_cached():
  assert shared_payload("part_status@v0.1") is shared_payload("part_status@v0.1")

  @payload("part_status@v0.1")
  class Fake(Payload):
    wrong: str

  with pytest.raises(ValueError, match="shared_payload"):

    @node("ei.cognition.context.fake_canonical@v0.2")
    class FakeNode(Node[Config]):
      def setup(self, setup: Setup) -> None:
        setup.output("fake", Fake)


def test_single_file_example_runs_and_does_not_change_discovered_inventory(
  capsys, sdk_example_path
):
  from ei.core.system.builtins import definitions

  previous = tuple(definitions())
  script = sdk_example_path("single_file")
  runpy.run_path(str(script), run_name="__main__")
  result = json.loads(capsys.readouterr().out)
  assert result == {
    "outputs": [{"port": "context", "payload": {"text": "left_arm: 0.5"}}],
    "stopped": True,
  }
  assert tuple(definitions()) == previous


def test_single_file_payload_schema_collisions_are_rejected():
  @payload("sdk.test.colliding@v0.1")
  class First(Payload):
    a: int

  @payload("sdk.test.colliding@v0.1")
  class Second(Payload):
    b: str

  with pytest.raises(ValueError, match="conflicting"):

    @node("ei.cognition.context.colliding_models@v0.2")
    class Colliding(Node[Config]):
      def setup(self, setup: Setup) -> None:
        setup.output("first", First)
        setup.output("second", Second)


def test_same_type_connects_ports_with_different_names_and_full_settings_catalog():
  spec = compile_node(Example)
  assert spec.catalog()["settings_fields"]
  from ei.lib.node.definition import Setup

  owner = object()
  setup = Setup(owner, "ei.cognition.context.contract_fixture@v0.2")
  left = setup._port("left", Value)
  right = setup._port("right", Value)
  assert (
    left.contract
    == right.contract
    == {"owner": "ei", "id": "sdk.test.definition_value", "version": "0.1"}
  )


@pytest.mark.parametrize(
  "options",
  [
    {"snapshot_topic": "request"},
    {"snapshot_topic": "request_v0"},
    {"snapshot_topic": "request_v1", "transport": "unix_socket"},
    {"snapshot_topic": "request_v1", "owner_only": True},
  ],
)
def test_snapshot_declaration_requires_versioned_topic_on_local_graph_port(options):
  setup = Setup(object(), "ei.cognition.context.contract_fixture@v0.2")
  with pytest.raises(ValueError, match="snapshot_topic"):
    setup.output("result", Value, **options)


def test_conflicting_schemas_are_rejected_across_node_types():
  @payload("sdk.test.definition_value@v0.1", max_bytes=128)
  class Other(Payload):
    text: str

  with pytest.raises(ValueError, match="conflicting"):

    @node("ei.cognition.context.cross_node_conflict@v0.2")
    class OtherNode(Node[Config]):
      def setup(self, setup: Setup) -> None:
        setup.output("out", Other)


def test_defaults_cannot_expand_payload_past_encoded_budget():
  from ei.lib.node.models import model_codec

  @payload("sdk.test.expanding_defaults@v0.1", max_bytes=32)
  class Expanded(Payload):
    text: str = "x" * 1000

  codec = model_codec(Expanded)
  for operation in (codec.validate, codec.encode):
    with pytest.raises(ValueError, match="byte budget"):
      operation({})


def test_settings_defaults_are_validated():
  class InvalidDefaults(Settings):
    count: int = Field(default=-1, ge=0)

  @node("ei.cognition.context.invalid_defaults@v0.2")
  class BadDefaults(Node[InvalidDefaults]):
    pass

  with pytest.raises(ValueError):
    start(BadDefaults)


def test_execution_settings_export_defaults_validate_input_names_and_custom_models():
  from ei.lib.node import ExecutionSettings
  from pydantic import BaseModel

  @node("ei.cognition.context.custom_settings_fixture@v0.2", settings=BaseModel)
  class Custom(Node):
    def setup(self, setup):
      setup.input("value", Value, self.receive)

    def receive(self, value):
      pass

  spec = compile_node(Custom)
  definition = spec.definition()
  fields = {field["name"]: field for field in definition.catalog()["settings_fields"]}
  assert fields["execution"]["data_type"] == "object"
  assert fields["execution"]["default"]["queue_capacity"] == 64
  assert "publication_router_v1" in definition.catalog()["capabilities"]
  assert definition.catalog()["inputs"][0]["cardinality"] == "many"
  normalized = definition.validate_settings(
    {
      "execution": {
        "queue_capacity": 2,
        "inputs": {"value": {"capacity": 1}},
      }
    }
  )
  assert normalized["execution"]["inputs"]["value"] == {"capacity": 1}
  with pytest.raises(ValueError, match="undeclared inputs"):
    definition.validate_settings({"execution": {"inputs": {"missing": {}}}})
  owner = start(Custom, settings={"execution": {"queue_capacity": 2}})
  try:
    assert isinstance(owner.node.settings.execution, ExecutionSettings)
    assert owner.execution.queue_capacity == 2
  finally:
    owner.stop()
