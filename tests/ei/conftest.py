"""Shared fixtures for EI tests."""

from __future__ import annotations

import re
import shutil
from pathlib import Path

import pytest
from ei.lib.config import GatewayConfig, LaunchConfig, load_launch_config
from tests.ei.ei.stub.gateway import StubGateway, start_stub_gateway, stop_stub_gateway

PROJECT_ROOT = Path(__file__).resolve().parents[2] / "ei"
ETC_ROOT = PROJECT_ROOT.parent / "config"


@pytest.fixture
def etc_root() -> Path:
  return ETC_ROOT


@pytest.fixture
def mission_test_root(etc_root: Path, tmp_path: Path) -> Path:
  """Load the competition catalog only in tests that explicitly request it."""
  root = tmp_path / "mission-config"
  shutil.copytree(etc_root, root)
  catalog = ETC_ROOT.parent / "tests/ei/fixtures/mission_templates/missions.toml"
  shutil.copy2(catalog, root / "missions.toml")
  return root


@pytest.fixture
def launch_config(etc_root: Path) -> LaunchConfig:
  return load_launch_config(etc=str(etc_root), mode="live")


@pytest.fixture
async def stub_gateway() -> StubGateway:
  stub = await start_stub_gateway()
  yield stub
  await stop_stub_gateway(stub)


@pytest.fixture
def stub_launch_config(
  stub_gateway: StubGateway, launch_config: LaunchConfig
) -> LaunchConfig:
  return launch_config.model_copy(
    update={
      "gateway": GatewayConfig(
        host=stub_gateway.host,
        grpc_port=stub_gateway.port,
      ),
      "extension": None,
    }
  )


@pytest.fixture
def sdk_example_path(tmp_path: Path, monkeypatch):
  """Execute the published Markdown examples and keep translations identical."""
  root = Path(__file__).resolve().parents[2]
  folder = root / "ei/examples"
  sources = []
  for name in ("README.md", "README_cn.md"):
    blocks = re.findall(
      r"```python\n(.*?)\n```", (folder / name).read_text(), re.DOTALL
    )
    sources.append(
      dict(zip(("single_file", "context_chain", "library_usage"), blocks, strict=True))
    )
  assert sources[0] == sources[1], "English and Chinese example code differs"
  monkeypatch.chdir(root)

  def materialize(name: str) -> Path:
    output = tmp_path / f"{name}.py"
    output.write_text(sources[0][name] + "\n")
    return output

  return materialize
