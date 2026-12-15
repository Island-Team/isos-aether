"""Typed capability Build projection; no network or hardware is needed."""

from pathlib import Path

import pytest
from ei.lib.node.proto import ContractError, build, descriptors
from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parents[3]


def generate(tmp_path, text):
  (tmp_path / "device.proto").write_text(text)
  raw = build(tmp_path, ["device.proto"], [ROOT / "contract/proto"])
  return raw, descriptors(raw)


def source(field):
  return (
    """syntax = "proto3"; package fixture;
import "options/capability.proto";
message Command {
 option (island.node.v1.payload) = {
   id:"fixture.command@v0.1" version:"0.1" description:"Fixture"
   max_payload_bytes:1024 capability:"fixture.command"
   stop_semantics:"Independent run Stop" completion_semantics:"Measured evidence"
 };
"""
    + field
    + "\n}"
  )


def test_posture_build_has_no_embedded_json_schema_and_is_deterministic():
  path = ROOT / "examples/eos-capability/proto"
  first = build(path, ["posture.proto"], [ROOT / "contract/proto"])
  assert first == build(path, ["posture.proto"], [ROOT / "contract/proto"])
  [descriptor] = descriptors(first)
  validator = Draft202012Validator(descriptor["schema"])
  assert validator.is_valid({"posture": "stand"})
  assert validator.is_valid({"posture": "prone"})
  for value in (
    {},
    {"posture": "down"},
    {"posture": 1},
    {"posture": "stand", "url": "private"},
  ):
    assert not validator.is_valid(value)
  assert descriptor["schema"]["x-isos-command"]["capability"] == "robot.posture.set"


def test_new_action_projects_typed_bounds_without_generator_changes(tmp_path):
  _, [descriptor] = generate(
    tmp_path,
    source("""
 double speed = 1 [(island.node.v1.rules) = {
   required:true minimum:0 maximum:0.3 unit:"m/s" frame:"body" positive_direction:"forward"
 }];
 repeated int32 route = 2 [(island.node.v1.rules) = {max_items:4 minimum:0 maximum:10}];
"""),
  )
  schema = descriptor["schema"]
  assert schema["properties"]["speed"]["x-unit"] == "m/s"
  validator = Draft202012Validator(schema)
  assert validator.is_valid({"speed": 0.2, "route": [1, 2]})
  assert not validator.is_valid({"speed": 0.4})
  assert not validator.is_valid({"speed": 0.2, "route": [1] * 5})
  assert not validator.is_valid({"speed": 0.2, "route": [11]})


@pytest.mark.parametrize(
  "field",
  [
    "double speed = 1;",
    "string target = 1;",
    "uint64 identity = 1;",
    "repeated bool flags = 1;",
    "map<string, string> args = 1;",
    "oneof _choice { bool first = 1; }",
    "int32 value = 1 [(island.node.v1.rules) = {minimum:0.1 maximum:1}];",
    "double value = 1 [(island.node.v1.rules) = {minimum:2 maximum:1}];",
  ],
)
def test_ambiguous_or_unbounded_types_reject_at_build(tmp_path, field):
  with pytest.raises(ContractError):
    generate(tmp_path, source(field))


def test_oneof_preserves_exactly_one_typed_operation(tmp_path):
  _, [descriptor] = generate(
    tmp_path,
    source("""
    oneof operation {
      bool first = 1;
      int32 second = 2 [(island.node.v1.rules)={minimum:0 maximum:10}];
    }
  """),
  )
  validator = Draft202012Validator(descriptor["schema"])
  assert validator.is_valid({"first": False})
  assert validator.is_valid({"second": 0})
  for value in ({}, {"first": True, "second": 1}, {"second": 11}, {"first": 0}):
    assert not validator.is_valid(value)


@pytest.mark.parametrize(
  ("field", "target", "initial"),
  [
    ("posture", "stand", "prone"),
    ("posture", "prone", "stand"),
    ("gait", "trot", "walk"),
  ],
)
def test_generated_capability_uses_existing_task_and_bridge_with_adapter_evidence(
  tmp_path, field, target, initial
):
  from tests.ei.ei.system2_fixtures import decision, goal, snapshot, wait_until
  from tests.ei.ei.test_bridge_execute import P1, Harness

  text = (ROOT / f"examples/eos-capability/proto/{field}.proto").read_text()
  _, [descriptor] = generate(
    tmp_path, text.replace(f'member_id:"{field}"', 'member_id:"lift"')
  )
  chain = Harness(task_verify_effects=True, task_verification_seconds=1)

  def read(index):
    sample = snapshot(index)
    control = sample["capabilities"]["controls"][0]
    control["schema"] = descriptor["schema"]
    control["max_payload_bytes"] = descriptor["max_payload_bytes"]
    control["completion_checks"] = descriptor["schema"]["x-isos-command"][
      "completion_checks"
    ]
    control.pop("stop_payload", None)
    sample["members"][0]["payload"] = {field: target if index else initial}
    return sample

  try:
    chain.sample = read(0)
    chain.store.remember(P1, goal(), chain.sample)
    plan = decision(P1, "s0")
    action = plan["steps"][0]["actions"][0]
    action["payload"] = {field: target}
    # The model predicate is deliberately wrong. Adapter evidence takes priority.
    action["checks"] = (
      [
        {
          "member_id": "lift",
          "pointer": f"/{field}",
          "operation": "equals",
          "value": initial,
        }
      ]
      if target == "stand"
      else []
    )
    chain.send(plan)
    wait_until(lambda: chain.commands)
    chain.settle()
    wait_until(lambda: chain.runtime.node._state["state"] == "verifying")
    assert chain.store.execution()["state"] == "verifying"
    chain.sample = read(1)
    wait_until(chain.finished)
    assert chain.commands[0]["actions"][0]["payload"] == {field: target}
    assert len(chain.commands) == 1
    assert chain.store.execution()["action_history"][0]["checks"][0]["value"] == target
  finally:
    chain.runtime.stop()


def test_control_validation_rejects_nonfinite_values_and_encoded_byte_overflow():
  from ei.node.mission.command.execute.plan import validate_control

  schema = {"type": "object", "properties": {"text": {"type": "string"}}}
  validate_control(schema, {"text": "好"}, max_payload_bytes=14)
  with pytest.raises(ValueError, match="byte bound"):
    validate_control(schema, {"text": "好"}, max_payload_bytes=13)
  with pytest.raises(ValueError):
    validate_control({}, {"number": float("nan")})
  with pytest.raises(ValueError):
    validate_control({}, {}, max_payload_bytes=True)


def test_build_check_detects_stale_output_without_rewriting(tmp_path):
  import subprocess
  import sys

  args = [
    sys.executable,
    "-m",
    "ei.lib.node.proto",
    "--proto-root",
    str(ROOT / "examples/eos-capability/proto"),
    "--include",
    str(ROOT / "contract/proto"),
    "--output",
    str(tmp_path),
    "posture.proto",
  ]
  subprocess.run(args, cwd=ROOT, check=True, capture_output=True)
  subprocess.run([*args, "--check"], cwd=ROOT, check=True, capture_output=True)
  generated = tmp_path / "data_types.json"
  generated.write_text("[]\n")
  result = subprocess.run(
    [*args, "--check"], cwd=ROOT, capture_output=True, check=False
  )
  assert result.returncode != 0
  assert generated.read_text() == "[]\n"
