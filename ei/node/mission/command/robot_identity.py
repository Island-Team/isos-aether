"""Derive one command identity per admitted action from its Environment request."""

from isos_foundation import FoundationError
from isos_foundation.identity import child_id


def motion_id(request: str, step: int) -> str:
  try:
    return child_id(request, step + 1)
  except FoundationError as error:
    raise ValueError("invalid command identity") from error
