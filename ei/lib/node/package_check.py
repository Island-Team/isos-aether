"""Serve the IsOS one-shot checker protocol using only the Python standard library."""

from __future__ import annotations

import json
import re
import sys
from collections.abc import Callable
from copy import deepcopy
from dataclasses import dataclass
from typing import BinaryIO, Literal

PROTOCOL = "isos.package-check@v1"
PROTOCOL_WITH_INPUTS = "isos.package-check@v2"
MAX_REQUEST = 1_048_576
MAX_REPLY = 8192
MAX_INPUTS = 16

_INPUT_ID = re.compile(r"[a-z0-9_-]{1,64}")
_SHA256 = re.compile(r"[a-f0-9]{64}")
_UUID = re.compile(
  r"[a-f0-9]{8}-[a-f0-9]{4}-4[a-f0-9]{3}-[89ab][a-f0-9]{3}-[a-f0-9]{12}"
)
_ARRAY_INDEX = re.compile(r"0|[1-9][0-9]*")


class ProtocolError(ValueError):
  """The exchange cannot produce a valid package Check result."""


@dataclass(frozen=True)
class Pin:
  id: str
  version: str
  uuid: str | None = None


@dataclass(frozen=True)
class InputFile:
  path: str
  sha256: str


@dataclass(frozen=True)
class Request:
  protocol: str
  package: Pin
  scope: Literal["draft", "selection"]
  services: tuple[str, ...]
  config: dict[str, object]
  inputs: dict[str, InputFile] | None = None


@dataclass(frozen=True)
class Reply:
  status: Literal["ok", "error"]
  message: str
  path: str | None = None


def _unique_object(pairs: list[tuple[str, object]]) -> dict[str, object]:
  result: dict[str, object] = {}
  for key, value in pairs:
    if key in result:
      raise ProtocolError("duplicate package checker request field")
    result[key] = value
  return result


def _reject_constant(_: str) -> object:
  raise ProtocolError("invalid package checker JSON number")


def _parse_float(value: str) -> float:
  number = float(value)
  if number in (float("-inf"), float("inf")):
    raise ProtocolError("invalid package checker JSON number")
  return number


def _read_request(source: BinaryIO) -> Request:
  data = bytearray()
  while len(data) <= MAX_REQUEST:
    chunk = source.read(MAX_REQUEST + 1 - len(data))
    if not chunk:
      break
    data.extend(chunk)
  if len(data) > MAX_REQUEST:
    raise ProtocolError("package checker request is too large")
  try:
    wire = json.loads(
      data.decode("utf-8"),
      object_pairs_hook=_unique_object,
      parse_constant=_reject_constant,
      parse_float=_parse_float,
    )
  except (ValueError, RecursionError) as error:
    raise ProtocolError("invalid package checker request JSON") from error

  if not isinstance(wire, dict):
    raise ProtocolError("invalid package checker request")
  protocol = wire.get("protocol")
  required = {"protocol", "package", "scope", "services", "config"}
  if protocol == PROTOCOL_WITH_INPUTS:
    required.add("inputs")
  elif protocol != PROTOCOL:
    raise ProtocolError("invalid package checker request protocol fields")
  if wire.keys() != required:
    raise ProtocolError("invalid package checker request protocol fields")
  pin = wire["package"]
  scope = wire["scope"]
  services = wire["services"]
  config = wire["config"]
  if (
    scope not in ("draft", "selection")
    or not isinstance(services, list)
    or not all(isinstance(service, str) for service in services)
    or (scope == "draft" and services)
    or not isinstance(config, dict)
    or not isinstance(pin, dict)
    or not isinstance(pin.get("id"), str)
    or not isinstance(pin.get("version"), str)
  ):
    raise ProtocolError("invalid package checker request")

  pin_keys = {"id", "version"}
  uuid = None
  inputs = None
  if protocol == PROTOCOL_WITH_INPUTS:
    inputs = _input_files(wire["inputs"])
    if "uuid" in pin:
      pin_keys.add("uuid")
      uuid = pin["uuid"]
      if not isinstance(uuid, str) or not _UUID.fullmatch(uuid):
        raise ProtocolError("invalid package checker package UUID")
  if pin.keys() != pin_keys:
    raise ProtocolError("invalid package checker package identity fields")
  return Request(
    protocol,
    Pin(pin["id"], pin["version"], uuid),
    scope,
    tuple(services),
    config,
    inputs,
  )


def _input_files(wire: object) -> dict[str, InputFile]:
  if not isinstance(wire, dict) or len(wire) > MAX_INPUTS:
    raise ProtocolError("invalid package checker input metadata")
  inputs = {}
  for name, file in wire.items():
    if (
      not _INPUT_ID.fullmatch(name)
      or not isinstance(file, dict)
      or file.keys() != {"path", "sha256"}
      or file["path"] != f"/inputs/{name}"
      or not isinstance(file["sha256"], str)
      or not _SHA256.fullmatch(file["sha256"])
    ):
      raise ProtocolError("invalid package checker input metadata")
    inputs[name] = InputFile(file["path"], file["sha256"])
  return inputs


def _pointer_exists(config: dict[str, object], path: str) -> bool:
  value: object = config
  for part in path[1:].split("/"):
    key = part.replace("~1", "/").replace("~0", "~")
    if isinstance(value, dict) and key in value:
      value = value[key]
    elif (
      isinstance(value, list) and _ARRAY_INDEX.fullmatch(key) and int(key) < len(value)
    ):
      value = value[int(key)]
    else:
      return False
  return True


def _encode_reply(reply: Reply, config: dict[str, object]) -> bytes:
  if reply.status not in ("ok", "error"):
    raise ProtocolError("invalid package checker status")
  if (
    not isinstance(reply.message, str)
    or not reply.message.strip()
    or len(reply.message.encode("utf-8")) > 2048
    or any(ord(char) < 32 or 127 <= ord(char) <= 159 for char in reply.message)
  ):
    raise ProtocolError("invalid package checker message")
  wire = {"status": reply.status, "message": reply.message}
  if reply.path is not None:
    path = reply.path
    if (
      not isinstance(path, str)
      or not path.startswith("/")
      or len(path.encode("utf-8")) > 1024
      or not _pointer_exists(config, path)
    ):
      raise ProtocolError(
        "package checker result points outside the submitted configuration"
      )
    wire["path"] = path
  result = json.dumps(wire, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
  if len(result) > MAX_REPLY:
    raise ProtocolError("package checker result is too large")
  return result


def serve(
  source: BinaryIO, output: BinaryIO, check: Callable[[Request], Reply]
) -> None:
  """Read one request to EOF and write one result after the callback completes."""
  request = _read_request(source)
  submitted_config = deepcopy(request.config)
  remaining = memoryview(_encode_reply(check(request), submitted_config))
  while remaining:
    written = output.write(remaining)
    if not written:
      raise OSError("could not write package checker result")
    remaining = remaining[written:]
  output.flush()


def serve_stdio(check: Callable[[Request], Reply]) -> None:
  """Serve a checker on the process's binary standard input and output."""
  serve(sys.stdin.buffer, sys.stdout.buffer, check)
