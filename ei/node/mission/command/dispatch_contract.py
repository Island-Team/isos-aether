"""Canonical EOS step and receipt port identities."""

STEP_CONTRACT = {"owner": "eos", "id": "robot_step@v0.1", "version": "0.1"}
STEP_RECEIPT_CONTRACT = {
  "owner": "eos",
  "id": "robot_step_receipt@v0.1",
  "version": "0.1",
}


def receipt_identity(value: dict[str, object]) -> str | None:
  """Read the admitted graph receipt identity."""
  identifier = value.get("event_id")
  return identifier if isinstance(identifier, str) else None
