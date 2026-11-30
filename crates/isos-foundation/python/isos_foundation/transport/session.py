"""Generated owner schemas with strict integers and digest negotiation."""

from __future__ import annotations

from typing import Any

from jsonschema import Draft202012Validator, validators

from ._contract import CONTRACT_DIGEST, MEMORY, SCHEMAS, SESSION_VERSION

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
  if name in {"hello", "hello_ack"}:
    if value["contract_digest"] != CONTRACT_DIGEST:
      raise ValueError("transport contract digest mismatch")
    if name == "hello" and value["core"] == value["receiver"]:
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
