"""Launch only external EOS endpoints or the explicit empty runtime."""

from types import SimpleNamespace

import ei.main as main_module
import pytest
from ei.lib.layout import Layout


@pytest.mark.asyncio
@pytest.mark.parametrize("backend", [True, False])
async def test_launch_uses_only_the_selected_external_route(
  monkeypatch, tmp_path, etc_root, launch_config, backend
) -> None:
  calls = []

  async def core(config, **kwargs):
    calls.append("external")
    assert config.endpoints() == launch_config.endpoints()
    assert "session_handoff" not in kwargs
    return 12

  async def empty(config, **kwargs):
    calls.append("empty")
    assert not config.launch.backend
    return 11

  monkeypatch.setattr(main_module, "launch_core", core)
  monkeypatch.setattr(main_module, "launch_empty", empty)
  config = launch_config.model_copy(
    update={
      "launch": launch_config.launch.model_copy(
        update={"backend": backend, "memory": False}
      )
    }
  )
  result = await main_module.run(
    SimpleNamespace(etc=str(etc_root)),
    config,
    layout=Layout.resolve(prefix=tmp_path, mode="source", environ={}),
  )
  assert result == (12 if backend else 11)
  assert calls == (["external"] if backend else ["empty"])
