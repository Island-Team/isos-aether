from ei.core.bridge.observations.admission import Admission
from ei.core.cognition.context import ContextBuilder, ModeState
from ei.lib.config import load_prompt_config


def test_mode_is_rendered_and_switch_rebuilds_prompt(etc_root) -> None:
  prompts = load_prompt_config(etc_root)
  state = ModeState()
  builder = ContextBuilder(Admission(capacity=4), prompts, mode_state=state)

  assert "LIVE" in builder.build().prompt
  assert "LIVE" in builder.switch_mode("live").prompt


def test_mode_switch_rejects_unknown_mode(etc_root) -> None:
  state = ModeState()
  prompts = load_prompt_config(etc_root)
  builder = ContextBuilder(Admission(capacity=4), prompts, mode_state=state)

  try:
    builder.switch_mode("other")
  except ValueError as exc:
    assert "unsupported backend mode" in str(exc)
  else:
    raise AssertionError("unknown mode was accepted")


def test_retired_sandbox_mode_cannot_be_selected():
  import pytest

  with pytest.raises(ValueError, match="unsupported backend mode"):
    ModeState("sandbox")  # type: ignore[arg-type]
