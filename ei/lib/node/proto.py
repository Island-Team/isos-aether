"""Build package JSON datatype descriptors from typed Protobuf declarations.

Run with ``python -m ei.lib.node.proto --help``. No generated module is imported
at runtime and no capability discovery, authorization or device I/O occurs here.
"""

from __future__ import annotations

import argparse
import importlib
import json
import math
import re
import shutil
import subprocess
import tempfile
from pathlib import Path
from typing import Any

from google.protobuf import descriptor_pb2, descriptor_pool, message_factory


class ContractError(ValueError):
  """The source needs a contract the current JSON carrier cannot express."""


def descriptors(raw: bytes) -> list[dict[str, Any]]:
  """Project a self-contained descriptor set; reject unsupported wire meanings."""
  files = descriptor_pb2.FileDescriptorSet.FromString(raw)
  pool = descriptor_pool.DescriptorPool()
  pending = list(files.file)
  while pending:
    remaining = []
    for file in pending:
      try:
        pool.Add(file)
      except TypeError:
        remaining.append(file)
    if len(remaining) == len(pending):
      raise ContractError("descriptor imports are missing or inconsistent")
    pending = remaining
  try:
    payload_option = pool.FindExtensionByName("island.node.v1.payload")
    rules_option = pool.FindExtensionByName("island.node.v1.rules")
    wire_option = pool.FindExtensionByName("island.node.v1.wire_value")
  except KeyError as error:
    raise ContractError(
      "import options/capability.proto before declaring payloads"
    ) from error

  def option(source: Any, extension: Any) -> Any:
    cls = message_factory.GetMessageClass(extension.containing_type)
    value = cls.FromString(source.SerializeToString())
    return value.Extensions[extension]

  messages: dict[str, Any] = {}
  enums: dict[str, Any] = {}

  def collect(prefix: str, message: Any) -> None:
    name = prefix + "." + message.name
    messages[name] = message
    for nested in message.nested_type:
      collect(name, nested)
    for enum in message.enum_type:
      enums[name + "." + enum.name] = enum

  for file in files.file:
    prefix = "." + file.package if file.package else ""
    for message in file.message_type:
      collect(prefix, message)
    for enum in file.enum_type:
      enums[prefix + "." + enum.name] = enum

  def schema(name: str, stack: tuple[str, ...] = ()) -> dict[str, Any]:
    if name in stack or len(stack) >= 8:
      raise ContractError("recursive or deeply nested payloads are unsupported")
    message = messages[name]
    if len(message.field) > 64:
      raise ContractError("payload objects permit at most 64 fields")
    if message.options.map_entry:
      raise ContractError("maps need an explicit future carrier contract")
    groups = [
      [f for f in message.field if f.HasField("oneof_index") and f.oneof_index == index]
      for index, _ in enumerate(message.oneof_decl)
    ]
    groups = [group for group in groups if not all(f.proto3_optional for f in group)]
    if len(groups) > 1 or any(not 2 <= len(group) <= 32 for group in groups):
      raise ContractError("one finite oneof with 2..32 choices is supported per object")
    properties: dict[str, Any] = {}
    required = []
    for field in message.field:
      rules = option(field.options, rules_option)
      if any(field in group for group in groups) and rules.required:
        raise ContractError("oneof members cannot individually require presence")
      key = field.json_name or field.name
      if key in properties:
        raise ContractError("duplicate JSON field name")
      kind = field.type
      item: dict[str, Any]
      if kind == field.TYPE_MESSAGE:
        item = schema(field.type_name, (*stack, name))
      elif kind == field.TYPE_ENUM:
        choices = []
        for value in enums[field.type_name].value:
          wire = option(value.options, wire_option)
          if not wire and value.number == 0:
            continue
          if not wire or wire in choices or len(wire.encode()) > 1024:
            raise ContractError(
              "enum values require unique explicit wire_value strings"
            )
          choices.append(wire)
        if not 1 <= len(choices) <= 256:
          raise ContractError("enum has no wire choices")
        item = {"type": "string", "enum": choices}
      elif kind == field.TYPE_STRING:
        if not rules.HasField("max_length") or not 1 <= rules.max_length <= 16384:
          raise ContractError("strings require max_length in 1..16384")
        item = {"type": "string"}
      elif kind == field.TYPE_BOOL:
        item = {"type": "boolean"}
      elif kind in {field.TYPE_INT32, field.TYPE_SINT32, field.TYPE_SFIXED32}:
        item = {"type": "integer", "minimum": -(2**31), "maximum": 2**31 - 1}
      elif kind in {field.TYPE_UINT32, field.TYPE_FIXED32}:
        item = {"type": "integer", "minimum": 0, "maximum": 2**32 - 1}
      elif kind in {field.TYPE_DOUBLE, field.TYPE_FLOAT}:
        if not all(rules.HasField(k) for k in ("minimum", "maximum")):
          raise ContractError(
            "floating-point fields require finite minimum and maximum"
          )
        item = {"type": "number"}
      else:
        raise ContractError(
          "bytes and 64-bit integers require an explicit future JSON encoding"
        )
      numeric = item["type"] in {"number", "integer"}
      for rule, target in (
        ("minimum", "minimum"),
        ("maximum", "maximum"),
        ("min_length", "minLength"),
        ("max_length", "maxLength"),
      ):
        if not rules.HasField(rule):
          continue
        value = getattr(rules, rule)
        if (rule in {"minimum", "maximum"} and not numeric) or (
          rule in {"min_length", "max_length"} and kind != field.TYPE_STRING
        ):
          raise ContractError("constraint does not match the field type")
        if not math.isfinite(value):
          raise ContractError("nonfinite constraint")
        if item["type"] == "integer":
          if (
            value != int(value)
            or (target == "minimum" and value < item["minimum"])
            or (target == "maximum" and value > item["maximum"])
          ):
            raise ContractError("integer constraint expands the protobuf range")
          value = int(value)
        item[target] = value
      if item.get("minimum", 0) > item.get("maximum", math.inf) or item.get(
        "minLength", 0
      ) > item.get("maxLength", math.inf):
        raise ContractError("inverted field bounds")
      for rule, target in (
        ("description", "description"),
        ("unit", "x-unit"),
        ("frame", "x-frame"),
        ("positive_direction", "x-positive-direction"),
      ):
        if value := getattr(rules, rule):
          item[target] = value
      if field.label == field.LABEL_REPEATED:
        if not rules.HasField("max_items") or not 1 <= rules.max_items <= 1024:
          raise ContractError("repeated fields require max_items in 1..1024")
        if rules.min_items > rules.max_items:
          raise ContractError("inverted repeated bounds")
        item = {
          "type": "array",
          "items": item,
          "minItems": rules.min_items,
          "maxItems": rules.max_items,
        }
      elif rules.HasField("min_items") or rules.HasField("max_items"):
        raise ContractError("item bounds require a repeated field")
      properties[key] = item
      if rules.required:
        required.append(key)
    result = {
      "type": "object",
      "additionalProperties": False,
      "properties": properties,
      "required": required,
    }
    if groups:
      result["oneOf"] = [{"required": [f.json_name or f.name]} for f in groups[0]]
    return result

  result = []
  identities: set[str] = set()
  for name, message in sorted(messages.items()):
    metadata = option(message.options, payload_option)
    if not metadata.id:
      continue
    from ei.lib.node.datatype import validate_descriptor

    if metadata.id in identities:
      raise ContractError("duplicate payload identity")
    identities.add(metadata.id)
    value = schema(name)

    def depth(node: dict[str, Any], level: int = 0) -> None:
      if level > 8:
        raise ContractError("JSON nesting exceeds eight levels")
      for child in node.get("properties", {}).values():
        depth(child, level + 1)
      if "items" in node:
        depth(node["items"], level + 1)

    depth(value)
    value["$schema"] = "https://json-schema.org/draft/2020-12/schema"
    if metadata.capability:
      if not metadata.stop_semantics or not metadata.completion_semantics:
        raise ContractError("commands require Stop and completion semantics")
      if (
        re.fullmatch(r"[A-Za-z0-9_.-]{1,128}", metadata.capability) is None
        or not 1 <= metadata.max_payload_bytes <= 16384
        or any(
          not text.strip() or len(text.encode()) > 1024
          for text in (
            metadata.description,
            metadata.stop_semantics,
            metadata.completion_semantics,
          )
        )
        or len(metadata.completion_checks) > 8
      ):
        raise ContractError("invalid command metadata or byte bound")
      for check in metadata.completion_checks:
        if (
          not 1 <= len(check.member_id.encode()) <= 128
          or not check.pointer.startswith("/")
          or len(check.pointer.encode()) > 256
          or check.pointer.split("/")[1] in {"sample", "sequence", "timestamp"}
          or re.search(r"~(?![01])", check.pointer)
          or check.argument not in value["required"]
          or value["properties"][check.argument]["type"]
          not in {"string", "number", "integer", "boolean"}
        ):
          raise ContractError("invalid command completion evidence")
      value["x-isos-command"] = {
        "format": "protobuf_command/1",
        "capability": metadata.capability,
        "description": metadata.description,
        "stop_semantics": metadata.stop_semantics,
        "completion_semantics": metadata.completion_semantics,
        "completion_checks": [
          {
            "member_id": check.member_id,
            "pointer": check.pointer,
            "argument": check.argument,
          }
          for check in metadata.completion_checks
        ],
      }
    value = {
      "id": metadata.id,
      "version": metadata.version,
      "purpose": metadata.description,
      "media_type": "application/json",
      "codec": "json_v1",
      "max_payload_bytes": metadata.max_payload_bytes,
      "schema": value,
    }
    validate_descriptor(value)
    result.append(value)
  if not result:
    raise ContractError("no annotated payloads")
  return result


def compiler() -> tuple[str | None, Path]:
  try:
    grpc_tools = importlib.import_module("grpc_tools")
  except ModuleNotFoundError as error:
    if error.name != "grpc_tools":
      raise
    executable = shutil.which("protoc")
    if executable is None:
      raise ContractError(
        "Protobuf authoring requires protoc or the prepared grpcio-tools SDK"
      ) from None
    executable = Path(executable).resolve()
    return str(executable), executable.parent.parent / "include"
  return None, Path(grpc_tools.__path__[0]).resolve() / "_proto"


def build(
  proto_root: Path, sources: list[str], includes: list[Path], *, staged: bool = False
) -> bytes:
  """Compile sources at Build time; package output needs no protoc at Run."""
  command, bundled = compiler()
  with tempfile.TemporaryDirectory(prefix="isos-proto-") as temporary:
    output = Path(temporary) / "contracts.pb"
    arguments = [f"-I{proto_root.resolve()}"]
    if not staged:
      arguments.append(f"-I{bundled}")
    arguments.extend(f"-I{path.resolve()}" for path in includes)
    arguments.extend([f"--descriptor_set_out={output}", "--include_imports", *sources])
    if command is not None:
      result = subprocess.run([command, *arguments], check=False).returncode
    else:
      protoc = importlib.import_module("grpc_tools.protoc")
      result = protoc.main(["protoc", *arguments])
    if result:
      raise ContractError("protoc failed")
    return output.read_bytes()


def main() -> None:
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("--proto-root", type=Path)
  parser.add_argument("--print-compiler-include", action="store_true")
  parser.add_argument("--staged", action="store_true")
  parser.add_argument("--package-uuid")
  parser.add_argument("--export", action="append", default=[])
  parser.add_argument("--discover", action="store_true")
  parser.add_argument("--include", type=Path, action="append", default=[])
  parser.add_argument("--output", type=Path)
  parser.add_argument("--check", action="store_true")
  parser.add_argument("sources", nargs="*")
  args = parser.parse_args()
  try:
    if args.print_compiler_include:
      print(compiler()[1])
      return
    if args.proto_root is None or args.output is None or not args.sources:
      parser.error("--proto-root, --output and source files are required")
    if args.staged and args.include:
      parser.error("--staged uses only --proto-root")
    raw = build(args.proto_root, args.sources, args.include, staged=args.staged)
    if args.package_uuid:
      from ei.lib.node.proto_plain import project

      if not args.export and not args.discover:
        parser.error("select at least one plain Protobuf export")
      name, result = (
        "plain_types.json",
        project(
          raw, args.sources, args.package_uuid, args.export, discover=args.discover
        ),
      )
    else:
      name, result = "data_types.json", descriptors(raw)
    outputs = {
      "contracts.pb": raw,
      name: (
        json.dumps(
          result, ensure_ascii=False, sort_keys=True, indent=2, allow_nan=False
        )
        + "\n"
      ).encode(),
    }
    for name, value in outputs.items():
      path = args.output / name
      if args.check:
        if not path.is_file() or path.read_bytes() != value:
          raise ContractError(f"stale generated artifact: {path}")
      else:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(value)
  except (OSError, ValueError) as error:
    parser.exit(1, f"protobuf contracts: {error}\n")


if __name__ == "__main__":
  main()
