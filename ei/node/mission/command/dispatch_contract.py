"""Canonical EOS command and receipt port identities."""

COMMAND_CONTRACT = {"owner": "eos", "id": "robot_command@v0.2", "version": "0.2"}
RECEIPT_CONTRACT = {
  "owner": "eos",
  "id": "command_receipt@v0.2",
  "version": "0.2",
}


def receipt_identity(value: dict[str, object]) -> str | None:
  """Read the admitted graph receipt identity."""
  identifier = value.get("event_id")
  return identifier if isinstance(identifier, str) else None
