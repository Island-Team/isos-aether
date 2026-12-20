"""Project the applied robot profile into a stable model programming reference."""

from __future__ import annotations

from collections import defaultdict
from typing import Any

from ei.node.cognition.model.compact import canonical

_CONTROL_OUTPUT_RULE = (
  "Put the control program in the final fenced code block tagged isos-python."
)

_ANNOTATIONS = {"$schema", "$id", "title", "description", "examples", "$comment"}
_LOWER = {"minimum", "minLength", "minItems", "minProperties"}
_UPPER = {"maximum", "maxLength", "maxItems", "maxProperties"}
_MERGEABLE = (
  _ANNOTATIONS
  | _LOWER
  | _UPPER
  | {
    "type",
    "required",
    "enum",
    "const",
    "properties",
    "additionalProperties",
    "x-unit",
    "x-frame",
    "x-positive-direction",
  }
)


def _code(value: str) -> str:
  return "`" + value.replace("`", "\\u0060").replace("\n", "\\n") + "`"


def _sentence(value: str) -> str:
  text = " ".join(value.split()).replace("<", "&lt;").replace(">", "&gt;")
  return text if not text or text.endswith((".", "!", "?")) else f"{text}."


def _merge(
  registered: dict[str, Any], deployment: dict[str, Any]
) -> dict[str, Any] | None:
  """Combine the common constraints without weakening either validator's rules."""
  merged = registered | deployment
  if merged.keys() - _MERGEABLE:
    return None
  descriptions = dict.fromkeys(
    text for schema in (registered, deployment) if (text := schema.get("description"))
  )
  if descriptions:
    merged["description"] = " ".join(map(_sentence, descriptions))
  for key in (registered.keys() & deployment.keys()) - _ANNOTATIONS:
    left, right = registered[key], deployment[key]
    if left == right:
      continue
    if key in _LOWER:
      merged[key] = max(left, right)
    elif key in _UPPER:
      merged[key] = min(left, right)
    elif key == "required":
      merged[key] = sorted(set(left) | set(right))
    elif key not in {"properties", "additionalProperties"}:
      return None

  left_fields = registered.get("properties", {})
  right_fields = deployment.get("properties", {})
  left_extra = registered.get("additionalProperties", True)
  right_extra = deployment.get("additionalProperties", True)
  if left_extra is False and right_fields.keys() - left_fields.keys():
    return None
  if right_extra is False and left_fields.keys() - right_fields.keys():
    return None
  extra = _merge_extra(left_extra, right_extra)
  if extra is None:
    return None
  if "additionalProperties" in merged:
    merged["additionalProperties"] = extra
  fields = {}
  for name in sorted(left_fields.keys() | right_fields.keys()):
    left = left_fields.get(name, left_extra if isinstance(left_extra, dict) else {})
    right = right_fields.get(name, right_extra if isinstance(right_extra, dict) else {})
    if not isinstance(left, dict) or not isinstance(right, dict):
      return None
    field = _merge(left, right)
    if field is None:
      return None
    fields[name] = field
  if "properties" in merged:
    merged["properties"] = fields
  return merged


def _merge_extra(left: Any, right: Any) -> dict[str, Any] | bool | None:
  if left is False or right is False:
    return False
  if left is True:
    return right
  if right is True:
    return left
  return _merge(left, right)


def _range(schema: dict[str, Any], lower: str, upper: str) -> str:
  if lower in schema and upper in schema:
    return f"[{schema[lower]}, {schema[upper]}]"
  if lower in schema:
    return f"at least {schema[lower]}"
  if upper in schema:
    return f"at most {schema[upper]}"
  return ""


def _shape(schema: Any) -> str:
  if isinstance(schema, bool):
    return "any value" if schema else "no value allowed"
  fields = schema.get("properties", {})
  required = set(schema.get("required", []))
  extra = schema.get("additionalProperties", True)
  kind = schema.get("type", "object" if fields else "")
  ignored = _ANNOTATIONS | {"type", "x-unit", "x-frame", "x-positive-direction"}
  details = []
  if "const" in schema:
    details.append(_code(canonical(schema["const"])))
    ignored |= {"const", "minLength", "maxLength"}
  elif "enum" in schema:
    details.append(" or ".join(_code(canonical(value)) for value in schema["enum"]))
    ignored.add("enum")
  elif kind and kind != "object":
    details.append(kind if isinstance(kind, str) else " or ".join(kind))

  if fields or kind == "object":
    groups: dict[tuple[bool, str], list[str]] = defaultdict(list)
    for name in sorted(fields.keys() | required):
      groups[(name in required, _shape(fields.get(name, extra)))].append(_code(name))
    members = []
    for (is_required, shape), names in groups.items():
      label = ", ".join(names)
      cardinal = "" if is_required else " optional"
      each = " each" if len(names) > 1 else ""
      members.append(f"{label}{cardinal}{each} {shape}")
    if extra is False:
      members.append("no extra fields")
    elif isinstance(extra, dict):
      members.append(f"other fields {_shape(extra)}")
    details.append("{" + ", ".join(members) + "}" if members else "object")
    if extra is not False or not (
      schema.get("minProperties", 0) <= len(required)
      and schema.get("maxProperties", len(fields)) >= len(fields)
    ):
      count = _range(schema, "minProperties", "maxProperties")
      if count:
        details.append(f"{count} fields")
    ignored |= {
      "properties",
      "required",
      "additionalProperties",
      "minProperties",
      "maxProperties",
    }
  if "items" in schema:
    details.append(f"items {_shape(schema['items'])}")
    ignored.add("items")
  for lo, hi, noun in (
    ("minimum", "maximum", ""),
    ("minLength", "maxLength", "characters"),
    ("minItems", "maxItems", "items"),
  ):
    if lo not in ignored:
      span = _range(schema, lo, hi)
      if span:
        details.append(f"{span} {noun}".rstrip())
    ignored.update((lo, hi))
  for key in ("x-unit", "x-frame", "x-positive-direction", "description"):
    if value := schema.get(key):
      details.append(" ".join(value.split()))
  if extra_rules := {key: schema[key] for key in schema.keys() - ignored}:
    details.append(f"constraints {_code(canonical(extra_rules))}")
  return " ".join(details) or "any value"


def _control_meaning(control: dict[str, Any], policy: dict[str, Any]) -> str:
  description = control.get("description", "")
  motion = policy.get("motion", {})
  kind = motion.get("kind")
  if kind in {"arm_relative", "torso_relative", "gripper"}:
    description = description.split("; controller output_min/output_max scaling", 1)[0]
  if description == (
    "one environment control step; no velocity duration integration; Cartesian "
    "translation increments and rotation axis-angle vector scaled components, "
    "not absolute position or Euler angle targets"
  ):
    description = "Apply one relative Cartesian step using translation and an axis-angle rotation increment."
  elif description == "one environment control step; no velocity duration integration":
    description = "Apply one displacement step per command."
  elif description == "binary latch mapped to the gripper controller's signed input":
    description = "Open or close the gripper latch."
  if kind == "base_twist" and policy.get("stop_payload"):
    description = description.removesuffix(" Use a zero twist to stop.")
  details = [_sentence(description)]
  if kind == "arm_relative":
    scales = motion.get("scales", [])
    if (
      len(scales) == 6
      and scales[:3].count(scales[0]) == 3
      and scales[3:].count(scales[3]) == 3
    ):
      details.append(
        f"Full-scale increments are {scales[0]:g} m per translation axis and "
        f"{scales[3]:g} rad per rotation axis."
      )
  elif kind == "torso_relative" and len(scales := motion.get("scales", [])) == 1:
    details.append(f"Full-scale lift increment is {scales[0]:g} m.")
  if frame := policy.get("frame"):
    details.append(f"Frame {_code(frame)}.")
  if (units := policy.get("units")) and kind != "base_twist":
    details.append(
      f"Inputs are {units}." if units == "normalized" else f"Units {units}."
    )
  directions = policy.get("positive_directions", {})
  if kind == "torso_relative" and directions == {
    "lift": "positive joint displacement along local axis [0.0, 0.0, 1.0]"
  }:
    details.append("Positive lift moves along local +Z.")
  elif directions and directions != {"close": "1 closes; 0 opens"}:
    mapping = ", ".join(
      f"{_code(axis)} {meaning}" for axis, meaning in sorted(directions.items())
    )
    details.append(f"Positive directions are {mapping}.")
  if prerequisites := control.get("prerequisites", []):
    labels = ", ".join(_code(part) for part in prerequisites)
    details.append(f"Requires current observations for {labels}.")
  if stop := policy.get("stop_payload"):
    axes = stop.get("axes", {})
    fields = policy.get("argument_schema", {}).get("properties", {})
    if (
      kind in {"arm_relative", "torso_relative"}
      and axes
      and axes.keys() == set(fields.get("axes", {}).get("required", []))
      and all(value == 0 for value in axes.values())
      and stop.keys() == {"axes", "lease_ms"}
    ):
      details.append(f"Stop with all axes zero and a {stop['lease_ms']} ms lease.")
    elif kind == "base_twist" and stop == {
      "frame_id": policy.get("frame"),
      "vx_m_s": 0,
      "vy_m_s": 0,
      "yaw_rate_rad_s": 0,
    }:
      details.append("Stop with zero linear velocity and zero yaw rate.")
    else:
      details.append(f"Stop with {_code(canonical(stop))}.")
  return " ".join(detail for detail in details if detail)


def model_reference(profile: dict[str, Any]) -> str:
  """Render callable semantics from the applied profile without altering its artifact."""
  raw = profile.get("profile_raw", {})
  if "controls" not in raw:
    reference = profile.get("profile_markdown", "")
    return f"{_CONTROL_OUTPUT_RULE}\n\n{reference}" if reference else ""
  lines = [_CONTROL_OUTPUT_RULE, "", "# Robot controls", ""]
  controls = raw["controls"]
  if not controls:
    lines.append("No callable controls are selected.")
    return "\n".join(lines)
  policies = profile.get("legacy_control_policies", {})
  schemas = {item["id"]: item["schema"] for item in raw["data_types"]}
  devices = {item["id"]: item["label"] for item in raw.get("devices", [])}
  completion = {control.get("completion_semantics", "") for control in controls}
  stops = {control.get("stop_semantics", "") for control in controls}
  for field in (completion, stops):
    if len(field) == 1 and (shared := _sentence(next(iter(field)))):
      lines.extend((shared, ""))
  lines.extend(
    ("Pass one argument dictionary. Fields are required unless marked optional.", "")
  )
  for control in sorted(controls, key=lambda row: row["callable"]):
    name = control["callable"]
    registered = schemas[control["data_type"]]
    policy = policies.get(name, {})
    deployment = policy.get("argument_schema")
    combined = _merge(registered, deployment) if deployment is not None else registered
    meaning = [_control_meaning(control, policy)]
    if target := control.get("node"):
      meaning.insert(
        0, f"Target {_code(devices.get(target) or target.rsplit('/', 1)[-1])}."
      )
    for key, values in (
      ("completion_semantics", completion),
      ("stop_semantics", stops),
    ):
      if len(values) > 1 and (text := _sentence(control.get(key, ""))):
        meaning.append(text)
    lines.append(f"- {_code(name + '(arguments)')} " + " ".join(filter(None, meaning)))
    if combined is None:
      lines.append(f"  - Registered arguments {_shape(registered)}.")
      lines.append(f"  - Additional deployment constraints {_shape(deployment)}.")
    else:
      lines.append(f"  - Arguments are {_shape(combined)}.")
  return "\n".join(lines)


def snapshot_reference(capabilities: dict[str, Any]) -> str:
  """Summarize advertised capabilities when there is no applied robot reference."""
  lines = [f"## Robot {_code(capabilities['robot_id'])}"]
  for control in capabilities["capabilities"]["controls"]:
    schema = control.get("schema")
    text = _control_meaning(control, {**control, "argument_schema": schema or {}})
    field_text = f" Arguments are {_shape(schema)}." if isinstance(schema, dict) else ""
    lines.append(f"- {_code(control['id'])} {text}{field_text}".rstrip())
  return "\n".join(lines)
