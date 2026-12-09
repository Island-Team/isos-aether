"""Canonical EOS command and receipt port identities."""

COMMAND_CONTRACT = {"owner": "eos", "id": "robot_command@v0.1", "version": "0.1"}
RECEIPT_CONTRACT = {"owner": "eos", "id": "command_receipt@v0.1", "version": "0.1"}


EVENT_COMMAND_CONTRACT = {"owner": "eos", "id": "robot_command@v0.2", "version": "0.2"}
EVENT_RECEIPT_CONTRACT = {
  "owner": "eos",
  "id": "command_receipt@v0.2",
  "version": "0.2",
}


def receipt_identity(value: dict[str, object]) -> str | None:
  """Read either admitted receipt identity without rewriting the receipt."""
  identifier = value.get("event_id", value.get("command_id"))
  return identifier if isinstance(identifier, str) else None
