"""Project selected, annotation-free package messages onto bounded graph payloads."""

from __future__ import annotations

import hashlib
import json
import re
from typing import Any

from google.protobuf import descriptor_pb2

from ei.lib.node.datatype import validate_descriptor

FORMAT = "isos.proto.closed-json@v1"
MAX_DEPTH = 8
MAX_BYTES = 4096
MAX_PROJECTED_FIELDS = 4096


def project(
  raw: bytes,
  sources: list[str],
  package_uuid: str,
  exports: list[str],
  *,
  discover: bool = False,
) -> dict[str, Any]:
  files = descriptor_pb2.FileDescriptorSet.FromString(raw).file
  messages: dict[str, tuple[descriptor_pb2.DescriptorProto, str]] = {}
  roots: set[str] = set()

  def collect(name: str, message: descriptor_pb2.DescriptorProto, syntax: str) -> None:
    messages[name] = (message, syntax)
    for nested in message.nested_type:
      collect(f"{name}.{nested.name}", nested, syntax)

  for file in files:
    prefix = f"{file.package}." if file.package else ""
    for message in file.message_type:
      name = prefix + message.name
      collect(name, message, file.syntax)
      if file.name in sources:
        roots.add(name)

  def shape(
    name: str, visited: tuple[str, ...], wire: dict[str, Any], budget: list[int]
  ) -> dict[str, Any]:
    if name in visited or len(visited) >= MAX_DEPTH:
      raise ValueError(f"{name}: recursive or deeply nested graph payload")
    message, syntax = messages[name]
    if (
      syntax != "proto3"
      or message.options.SerializeToString()
      or len(message.field) > 64
    ):
      raise ValueError(
        f"{name}: expected an ordinary proto3 record with up to 64 fields"
      )
    budget[0] -= len(message.field)
    if budget[0] < 0:
      raise ValueError(f"{name}: payload projection exceeds the field budget")
    properties = {}
    required = []
    for field in message.field:
      if (
        field.label == field.LABEL_REPEATED
        or (field.HasField("oneof_index") and not field.proto3_optional)
        or field.options.SerializeToString()
      ):
        raise ValueError(f"{name}.{field.name}: unsupported plain Protobuf field")
      if field.type == field.TYPE_INT32:
        value = {"type": "integer", "minimum": -(2**31), "maximum": 2**31 - 1}
      elif field.type == field.TYPE_BOOL:
        value = {"type": "boolean"}
      elif field.type == field.TYPE_MESSAGE:
        value = shape(field.type_name.lstrip("."), (*visited, name), wire, budget)
      else:
        raise ValueError(
          f"{name}.{field.name}: expected int32, bool, or a nested record"
        )
      key = field.json_name
      if key in properties:
        raise ValueError(f"{name}: duplicate JSON key {key}")
      properties[key] = value
      if not field.proto3_optional:
        required.append(key)
    wire[name] = [
      [f.name, f.number, f.type, f.type_name, f.json_name, f.proto3_optional]
      for f in sorted(message.field, key=lambda field: field.number)
    ]
    return {
      "type": "object",
      "properties": properties,
      "required": sorted(required),
      "additionalProperties": False,
    }

  versions = {}
  for selection in sorted(exports):
    match = re.fullmatch(
      r"([A-Za-z_]\w*(?:\.[A-Za-z_]\w*)*)(?:@v((?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)))?",
      selection,
      re.ASCII,
    )
    if match is None:
      raise ValueError(f"invalid Protobuf export: {selection}")
    name, version = match[1], match[2] or "1.0"
    if (name not in roots and not discover) or name in versions:
      raise ValueError(f"export must name a unique local top-level message: {name}")
    versions[name] = version

  catalog = {}
  rejected = {}
  names = roots if discover else versions.keys()
  if len(names) > 128:
    raise ValueError("Protobuf projection accepts at most 128 top-level candidates")
  for name in sorted(names):
    version = versions.get(name, "1.0")
    wire: dict[str, Any] = {}
    try:
      schema = shape(name, (), wire, [MAX_PROJECTED_FIELDS])
    except ValueError as error:
      if not discover:
        raise
      rejected[name] = str(error)
      continue
    identifier = f"pkg.p{package_uuid.replace('-', '')}.{name}@v{version}"
    schema["$schema"] = "https://json-schema.org/draft/2020-12/schema"
    schema["$id"] = f"urn:isos:type:{identifier}"
    descriptor = validate_descriptor(
      {
        "id": identifier,
        "version": version,
        "purpose": f"Payload for {name}",
        "media_type": "application/json",
        "codec": "json_v1",
        "max_payload_bytes": MAX_BYTES,
        "schema": schema,
      }
    )
    catalog[name] = {
      "descriptor": descriptor,
      "wire_sha256": hashlib.sha256(
        json.dumps(wire, sort_keys=True, separators=(",", ":")).encode()
      ).hexdigest(),
    }
  return {
    "policy": FORMAT,
    "files": sorted(file.name for file in files),
    "exports": catalog,
    "rejected": rejected,
  }
