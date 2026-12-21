"""Generated owner schemas with strict integers and digest negotiation."""

from __future__ import annotations

from collections.abc import Collection
from typing import Any

from jsonschema import Draft202012Validator, validators

from ._contract import (
  CONTRACT_DIGEST,
  MEMORY,
  PEER_SESSION_VERSION,
  OWNER_PEER_SESSION_VERSION,
  SCHEMAS,
  SESSION_VERSION,
)

_TYPES = Draft202012Validator.TYPE_CHECKER.redefine(
  "integer", lambda _, value: type(value) is int
)
_VALIDATOR = validators.extend(Draft202012Validator, type_checker=_TYPES)
_VALIDATORS = {name: _VALIDATOR(schema) for name, schema in SCHEMAS.items()}


def validate(name: str, value: Any) -> None:
  """Raise ValueError for malformed messages or an incompatible compiled contract."""
  validator = _VALIDATORS.get(name)
  if validator is None or not validator.is_valid(value):
    raise ValueError("invalid transport message")
  if name in {"hello", "hello_ack", "hello_session", "hello_ack_session", "owner_hello", "owner_hello_ack"}:
    if value["contract_digest"] != CONTRACT_DIGEST:
      raise ValueError("transport contract digest mismatch")
    if name in {"hello", "hello_session", "owner_hello"} and value["core"] == value["receiver"]:
      raise ValueError("transport peer identity mismatch")


def hello(core: str, receiver: str, run_id: str, revision: str) -> dict[str, Any]:
  return {
    "schema_version": SESSION_VERSION,
    "contract_digest": CONTRACT_DIGEST,
    "core": core,
    "receiver": receiver,
    "run_id": run_id,
    "revision": revision,
  }


def hello_ack(core: str, run_id: str, revision: str) -> dict[str, Any]:
  return {
    "schema_version": SESSION_VERSION,
    "contract_digest": CONTRACT_DIGEST,
    "core": core,
    "run_id": run_id,
    "revision": revision,
    "memory": list(MEMORY),
  }


def peer_pair(source: Any, target: Any) -> tuple[str, str] | None:
  """Validate the exact source and target core lifecycle identities."""
  from isos_foundation import FoundationError
  from isos_foundation.identity import parse_id

  if source is None and target is None:
    return None
  if not isinstance(source, str) or not isinstance(target, str) or source == target:
    raise ValueError("invalid bridge peer sessions")
  try:
    parse_id(source)
    parse_id(target)
  except FoundationError as error:
    raise ValueError("invalid bridge peer session") from error
  return source, target


def read_peer_pair(name: str, metadata: dict[str, Any]) -> tuple[str, str] | None:
  version = metadata.get("schema_version")
  schema = (
    f"owner_{name}"
    if version == OWNER_PEER_SESSION_VERSION and name in {"hello", "hello_ack"}
    else f"{name}_session"
    if version == PEER_SESSION_VERSION
    else name
  )
  validate(schema, metadata)
  return peer_pair(metadata.get("source_session_id"), metadata.get("target_session_id"))


def with_peer_pair(
  metadata: dict[str, Any], pair: tuple[str, str] | None
) -> dict[str, Any]:
  if pair is not None:
    metadata.update(
      schema_version=PEER_SESSION_VERSION,
      source_session_id=pair[0],
      target_session_id=pair[1],
    )
  return metadata


def with_owner_peer_pair(
  metadata: dict[str, Any], pair: tuple[str, str]
) -> dict[str, Any]:
  """Attach the generic owner role handshake and its exact session pair."""
  metadata = with_peer_pair(metadata, pair)
  metadata["schema_version"] = OWNER_PEER_SESSION_VERSION
  return metadata


def reverse_pair(pair: tuple[str, str] | None) -> tuple[str, str] | None:
  return None if pair is None else (pair[1], pair[0])


def matches_peer(
  pair: tuple[str, str] | None, local: str | None, sources: Collection[str]
) -> bool:
  if pair is None:
    return not sources
  return pair[1] == local and pair[0] in sources
