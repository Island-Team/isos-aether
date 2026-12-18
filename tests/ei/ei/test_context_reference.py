"""The model sees compact action semantics and exact applied argument constraints."""

import json
from pathlib import Path

from ei.node.cognition.context.reference import model_reference

ROOT = Path(__file__).resolve().parents[3]


def test_demo_model_reference_preserves_commands_without_hardware_inventory():
  graph = json.loads((ROOT / "config/graph-pool/demo-mujoco.nodes.json").read_text())
  pool = next(
    node
    for node in graph["nodes"].values()
    if node["node_type"] == "eos.pool.status.status_snapshot@v0.2"
  )
  types = {
    "arm-0": "normalized_axes_command.v0.2",
    "base-0": "base_twist_hold_command.v0.2",
    "gripper-0": "gripper_binary_command.v0.2",
    "torso-0": "normalized_axes_command.v0.2",
  }
  schema_root = ROOT / "contract/foundation/schemas/node"
  descriptors = [
    {
      "id": name,
      "schema": json.loads((schema_root / f"{name}.schema.json").read_text()),
    }
    for name in sorted(set(types.values()))
  ]
  controls = []
  policies = {}
  for entry in pool["settings"]["capabilities"]["controls"]:
    control_id = entry["id"]
    name = "control_primary__" + control_id.replace("-", "_2d")
    controls.append(
      {
        **entry,
        "callable": name,
        "data_type": types[control_id],
        "completion_semantics": "Verify physical effects using current observations.",
      }
    )
    policies[name] = {**entry, "argument_schema": entry["schema"]}
  profile = {
    "profile_raw": {"controls": controls, "data_types": descriptors},
    "legacy_control_policies": policies,
    "profile_markdown": "Full inspection reference with device paths",
  }
  reference = model_reference(profile)

  assert reference.splitlines()[:3] == [
    "Put the control program in the final fenced code block tagged isos-python.",
    "",
    "# Robot controls",
  ]
  assert "`control_primary__arm_2d0(arguments)`" in reference
  assert "`axes` {`dpitch`" in reference
  assert "`dyaw`, `dz` each number [-1, 1]" in reference
  assert "`lease_ms` integer [50, 1000] ms" in reference
  assert "`lease_ms` optional integer [50, 1000] ms" in reference
  assert '`frame_id` `"base_link"`' in reference
  assert '`action` `"open"` or `"close"`' in reference
  assert "Full-scale lift increment is 0.05 m" in reference
  assert reference.count("Verify physical effects using current observations.") == 1
  for raw in ("actuator_min", "joint_names", "eos/hardware/", "Full inspection"):
    assert raw not in reference


def test_reference_preserves_registered_constraints_without_legacy_profile():
  reference = model_reference(
    {
      "profile_raw": {
        "controls": [
          {
            "callable": "control_signal",
            "data_type": "signal",
            "description": "Send a status signal to the configured receiver.",
          }
        ],
        "data_types": [
          {
            "id": "signal",
            "schema": {
              "type": "object",
              "required": ["frequency"],
              "additionalProperties": False,
              "properties": {
                "frequency": {"type": "number", "minimum": 1, "x-unit": "Hz"},
                "retries": {"type": "integer", "maximum": 3},
              },
            },
          }
        ],
      },
    }
  )
  assert "Send a status signal to the configured receiver." in reference
  assert "`frequency` number at least 1 Hz" in reference
  assert "`retries` optional integer at most 3" in reference
  assert "no extra fields" in reference
  legacy = model_reference({"profile_markdown": "legacy"})
  assert legacy.splitlines()[0] == reference.splitlines()[0]
  assert legacy.endswith("\n\nlegacy")
  assert model_reference({}) == ""
