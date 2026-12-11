#!/usr/bin/env python3
"""Public EOS interface catalog and legacy wire-compatibility checks."""

import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from wire_surface import wire_surface

ROOT = Path(__file__).resolve().parents[2]
PROTO_ROOT = ROOT / "contract/proto"
GENERATED = ROOT / "data/generated/contracts/installer/schemas"
TOOL = ROOT / "scripts/print_contract_interfaces.py"
GOLDEN = Path(__file__).parent / "fixtures/public_wire_surface.json"

def test_eos_catalog_preserves_the_public_wire_surface():
  for name in ("gateway", "skills", "workflow", "capabilities"):
    assert (PROTO_ROOT / f"{name}.proto").is_file()
  assert {path.name for path in PROTO_ROOT.glob("*.proto")} == {
    "gateway.proto", "skills.proto", "workflow.proto", "capabilities.proto"
  }
  assert not (PROTO_ROOT / "northbound").exists()
  assert not any((PROTO_ROOT / f"island/{name}.proto").exists()
                 for name in ("gateway", "skills", "workflow"))

  # This baseline is updated when the public service adds a reviewed method.
  # Test execution needs only the checked-in fixture and current proto source.
  original = json.loads(GOLDEN.read_text(encoding="utf-8"))
  current = wire_surface(PROTO_ROOT)
  for kind, declarations in original.items():
    assert {name: current[kind].get(name) for name in declarations} == declarations, kind

  manifest = json.loads((GENERATED / "eos.manifest.json").read_text(encoding="utf-8"))
  assert manifest["schema_count"] == 40
  assert {entry["path"].split("/")[0] for entry in manifest["schemas"]} == {
    "actions", "body", "world"
  }
  schemas = {}
  for entry in manifest["schemas"]:
    schema = json.loads((GENERATED / entry["path"]).read_text(encoding="utf-8"))
    assert schema["$id"] == entry["id"]
    schemas[entry["path"]] = schema
  assert len(schemas) == 40
  for name in ("arm_movej", "arm_movel", "gripper_motion", "speaker_play"):
    old = schemas[f"actions/{name}.v1.json"]
    new = schemas[f"actions/{name}.v1_1.json"]
    assert new["x-island-primitive-version"] == "1.1.0"
    assert {key: value for key, value in new.items() if key not in ("$id", "x-island-primitive-version")} == {
      key: value for key, value in old.items() if key not in ("$id", "x-island-primitive-version")
    }
  assert all(schema["$id"].startswith("egia.contracts.") for schema in schemas.values())
  assert "opening_pct" in schemas["actions/gripper_motion.v1.json"]["properties"]
  assert "speed_pct" in schemas["actions/gripper_motion.v1.json"]["properties"]
  for resource in ("asr", "vision"):
    assert schemas[f"world/{resource}.v1.json"]["properties"]["schema_version"] == {
      "const": "1.0"
    }
  assert not (ROOT / "contract/perception/world/world.v1.json").exists()


  clean_environment = {
    key: value for key, value in os.environ.items()
    if key not in ("EOS_CONTRACTS", "ISLAND_SHARE")
  }

  def run(*args: str, env=clean_environment) -> subprocess.CompletedProcess[str]:
    return subprocess.run([sys.executable, str(TOOL), *args],
                          capture_output=True, text=True, check=False, env=env)


  explicit = run("--contracts", str(ROOT / "contract"), "--compact")
  assert explicit.returncode == 0, explicit.stderr
  repeat = run("--contracts", str(ROOT / "contract"), "--compact")
  assert repeat.stdout == explicit.stdout
  from_parent = run("--contracts", str(ROOT), "--compact")
  assert from_parent.returncode == 0, from_parent.stderr
  assert from_parent.stdout == explicit.stdout
  from_generated = run("--contracts", str(GENERATED), "--compact")
  assert from_generated.returncode == 0, from_generated.stderr
  assert json.loads(from_generated.stdout) == json.loads(explicit.stdout)
  default = run("--compact")
  assert default.returncode == 0, default.stderr
  assert json.loads(default.stdout) == json.loads(explicit.stdout)
  payload = json.loads(explicit.stdout)
  assert payload["schemaVersion"] == "5.0"
  assert [service["fullName"] for service in payload["services"]] == [
    "island.eos.v1.GatewayService",
    "island.eos.v1.SkillService",
    "island.eos.v1.WorkflowService",
    "island.eos.v2.CapabilityService",
  ]
  assert {key: len(payload["contracts"][key]) for key in
          ("primitives", "bodyDevices", "resources")} == {
    "primitives": 22, "bodyDevices": 7, "resources": 10
  }
  assert payload["contracts"]["acknowledgement"]["contract"] == "actions/ack.v1.json"
  assert all(item["contract"].startswith("actions/")
             for item in payload["contracts"]["primitives"])
  assert all(item["contract"].startswith("body/")
             for item in payload["contracts"]["bodyDevices"])
  assert all(item["contract"].startswith("world/")
             for item in payload["contracts"]["resources"])

  services = {service["fullName"].split(".")[-1]: service for service in payload["services"]}
  expected_methods = {
    "GatewayService": [
      "Discover", "GetStatus", "GetModelStatus", "WatchModelStatus", "ListResources",
      "ReadResource", "ListNavigationPoints", "GetNavigationPoint", "PutNavigationPoint",
      "DeleteNavigationPoint", "ReloadNavigationPoints", "QueryResourceHistory",
      "WatchResource", "CaptureFrames",
      "ObserveObjects", "InferVad", "DetectHumans", "EstimateHumanPose", "DetectFaces",
      "GetPerceptionRoles", "WatchMonitor",
    ],
    "SkillService": [
      "ListSkills", "GetSkill", "StartExecution", "GetExecution", "WatchExecution",
      "GetExecutionState", "WatchExecutionState", "TerminateExecution",
      "TerminateExecutions", "ListExecutions", "SignalExecution",
      "FollowExecutionJournal", "MonitorExecutions",
    ],
    "WorkflowService": [
      "ListWorkflowTemplates", "GetWorkflowTemplate", "RunWorkflowTemplate",
      "ApplyActionList", "GetActionList", "ListActionLists", "GetRuntimeSnapshot",
      "WatchActionListEvents",
    ],
    "CapabilityService": [
      "ListCapabilities", "SubmitOperation", "GetOperation", "WatchOperation",
      "CancelOperation",
    ],
  }
  for service_name, names in expected_methods.items():
    assert [method["name"] for method in services[service_name]["methods"]] == names

  methods = {method["name"]: method for service in payload["services"]
             for method in service["methods"]}
  assert len(methods) == sum(map(len, expected_methods.values()))
  assert methods["Discover"]["requestType"] == "Empty"
  assert methods["Discover"]["responseType"] == "DiscoverResponse"
  assert methods["Discover"]["http"] == {"verb": "GET", "path": "/v1/eos/discover"}
  assert methods["PutNavigationPoint"]["http"] == {
    "verb": "PUT", "path": "/v1/eos/robots/{robot_name}/navigation/waypoints/{name}", "body": "*"
  }
  assert methods["ObserveObjects"]["http"] == {
    "verb": "POST", "path": "/v1/eos/perception/objects:observe", "body": "*"
  }
  assert methods["StartExecution"]["http"] == {
    "verb": "POST", "path": "/v1/eos/skills/{reference.name}/versions/{reference.version}/executions",
    "body": "*"
  }
  assert methods["RunWorkflowTemplate"]["http"] == {
    "verb": "POST", "path": "/v1/eos/workflow-templates/{name}:run", "body": "*"
  }
  assert methods["WatchMonitor"]["http"] is None
  assert methods["WatchActionListEvents"]["http"] is None
  assert methods["ListCapabilities"]["http"] == {
    "verb": "GET", "path": "/v2/eos/capabilities"
  }
  assert methods["SubmitOperation"]["http"] == {
    "verb": "POST", "path": "/v2/eos/operations:submit", "body": "*"
  }
  assert methods["WatchOperation"]["http"] == {
    "verb": "GET", "path": "/v2/eos/operations/{operation_id}:watch"
  }
  assert {name for name, method in methods.items() if method["serverStreaming"]} == {
    "WatchModelStatus", "WatchResource", "WatchMonitor", "WatchExecution",
    "WatchExecutionState", "FollowExecutionJournal", "MonitorExecutions",
    "WatchActionListEvents", "WatchOperation",
  }

  # The catalog uses descriptor-derived references. Every public RPC message
  # and every type reference must resolve inside the emitted type table.
  types = payload["types"]
  for method in methods.values():
    for key in ("requestSchema", "responseSchema"):
      pending = [method[key]]
      while pending:
        value = pending.pop()
        if isinstance(value, dict):
          reference = value.get("$ref")
          if reference:
            assert reference.startswith("#/components/schemas/")
            assert reference.rsplit("/", 1)[1] in types, reference
          pending.extend(value.values())
        elif isinstance(value, list):
          pending.extend(value)
  for type_schema in types.values():
    pending = [type_schema]
    while pending:
      value = pending.pop()
      if isinstance(value, dict):
        reference = value.get("$ref")
        if reference:
          assert reference.rsplit("/", 1)[1] in types, reference
        pending.extend(value.values())
      elif isinstance(value, list):
        pending.extend(value)

  assert types["island_eos_v1_CaptureFramesResponse"]["properties"]["schema_version"] == {
    "type": "string"
  }
  assert types["island_eos_v1_ObserveObjectsRequest"]["properties"]["sourceTimestampNs"] == {
    "type": "string", "pattern": "^-?[0-9]+$"
  }
  assert types["island_eos_v1_WorkflowAction"]["properties"]["skill"] == {
    "$ref": "#/components/schemas/island_eos_v1_SkillReference"
  }
  assert types["island_eos_v1_WorkflowAction"]["properties"]["capability"] == {
    "$ref": "#/components/schemas/island_eos_v1_CapabilityActionTarget"
  }

  with tempfile.TemporaryDirectory() as directory:
    share = Path(directory) / "share"
    installed = share / "contract"
    shutil.copytree(GENERATED, installed / "schemas")
    for path in (share, installed):
      result = run("--contracts", str(path), "--compact")
      assert result.returncode == 0, result.stderr
      assert result.stdout == explicit.stdout
    for name, path in (("EOS_CONTRACTS", installed), ("ISLAND_SHARE", share)):
      result = run("--compact", env={**clean_environment, name: str(path)})
      assert result.returncode == 0, result.stderr
      assert result.stdout == explicit.stdout

    empty = run("--contracts", directory)
    assert empty.returncode != 0
    assert "no generated EOS contracts" in empty.stderr
    missing = run("--contracts", "/definitely/missing/eos/contracts")
    assert missing.returncode != 0
    assert "cannot resolve contracts root" in missing.stderr
