"""Validate bounded node extensions before owner readiness."""

from __future__ import annotations

import json
import re
from typing import Any


def validate_extensions(
  node: dict[str, Any], values: dict[str, Any] | None = None
) -> None:
  """Reject unsupported requirements and validate defaults and effective values."""
  extensions = node.get("extensions", [])
  if not isinstance(extensions, list) or len(extensions) > 32:
    raise ValueError("node extensions must be a bounded array")
  fields = {field["name"]: field for field in node.get("settings", [])}
  seen: set[str] = set()
  for extension in extensions:
    if not isinstance(extension, dict) or set(extension) != {
      "id",
      "version",
      "kind",
      "required",
      "config",
    }:
      raise ValueError("invalid node extension fields")
    identifier = extension["id"]
    config = extension["config"]
    if (
      not isinstance(identifier, str)
      or not re.fullmatch(r"[a-z][a-z0-9_]*(?:\.[a-z][a-z0-9_]*)+", identifier)
      or len(identifier) > 128
      or identifier in seen
      or not isinstance(extension["version"], str)
      or not extension["version"].strip()
      or len(extension["version"]) > 32
      or extension["kind"] not in {"presentation", "validation"}
      or type(extension["required"]) is not bool
      or not isinstance(config, dict)
      or len(json.dumps(config, ensure_ascii=False, separators=(",", ":")).encode())
      > 65536
    ):
      raise ValueError("invalid node extension")
    seen.add(identifier)
    presentation = identifier == "isos.node.presentation"
    constraints = identifier == "isos.node.string_constraints"
    if not presentation and not constraints:
      if extension["kind"] != "presentation" or extension["required"]:
        raise ValueError("unsupported required node extension")
      continue
    if (
      extension["version"] != "1"
      or extension["kind"] != ("presentation" if presentation else "validation")
      or extension["required"] != constraints
      or set(config) != {"settings"}
      or not isinstance(config["settings"], dict)
      or not 1 <= len(config["settings"]) <= 64
    ):
      raise ValueError("invalid known node extension")
    for name, rule in config["settings"].items():
      field = fields.get(name)
      if not field or field.get("data_type") != "string" or not isinstance(rule, dict):
        raise ValueError("node extension requires a declared string setting")
      if presentation:
        widget = rule.get("widget")
        if (
          field.get("selector") is not None
          or field.get("choices")
          or field.get("options")
          or widget not in {"text", "multiline"}
          or set(rule) - {"widget", "placeholder", "rows"}
          or (
            "placeholder" in rule
            and (
              not isinstance(rule["placeholder"], str) or len(rule["placeholder"]) > 256
            )
          )
          or (
            "rows" in rule
            and (
              widget != "multiline"
              or type(rule["rows"]) is not int
              or not 2 <= rule["rows"] <= 20
            )
          )
        ):
          raise ValueError("invalid setting presentation")
      else:
        if (
          not rule
          or set(rule) - {"min_length", "max_length"}
          or any(
            type(bound) is not int or not 0 <= bound <= 1048576
            for bound in rule.values()
          )
          or rule.get("min_length", 0) > rule.get("max_length", 1048576)
        ):
          raise ValueError("invalid string constraints")
        candidates = [field["default"]] if "default" in field else []
        if values is not None and name in values:
          candidates.append(values[name])
        for value in candidates:
          if not isinstance(value, str) or not rule.get("min_length", 0) <= len(
            value
          ) <= rule.get("max_length", float("inf")):
            raise ValueError(f"setting {name} violates string constraints")
