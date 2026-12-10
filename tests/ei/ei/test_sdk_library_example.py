"""Exercise the SDK example over its real local HTTP listener."""

from __future__ import annotations

import runpy
import socket
from datetime import UTC, datetime
from types import SimpleNamespace
from urllib.parse import urlsplit

import pytest
from ei.lib.http import HttpError, HttpLimits
from ei.lib.observability.context import bind_correlation_id, current_context


@pytest.fixture
def library(sdk_example_path):
  return SimpleNamespace(**runpy.run_path(str(sdk_example_path("library_usage"))))


class ExampleClock:
  def __init__(self) -> None:
    self.elapsed_ns = 100_000_000_000

  def utc_now(self) -> datetime:
    return datetime(2026, 11, 21, 12, 30, tzinfo=UTC)

  def monotonic(self) -> float:
    return self.elapsed_ns / 1e9

  def monotonic_ns(self) -> int:
    value = self.elapsed_ns
    self.elapsed_ns += 5_000_000
    return value


def _assert_listener_closed(endpoint: str) -> None:
  parsed = urlsplit(endpoint)
  assert parsed.port is not None
  with socket.socket() as peer:
    peer.settimeout(1)
    assert peer.connect_ex(("127.0.0.1", parsed.port)) != 0


def test_example_preserves_clock_and_correlation_then_closes_listener(library):
  before = current_context()
  with library.local_health_service() as endpoint:
    with bind_correlation_id("sdk-example-test"):
      result = library.fetch_health(endpoint, clock=ExampleClock())
    assert current_context() == before
  assert result["health"] == {"ready": True, "service": "sdk-example"}
  assert result["elapsed_ns"] == 5_000_000
  assert result["timestamp"] == "2026-11-21T12:30:00.000Z"
  assert result["context"]["correlation_id"] == "sdk-example-test"
  _assert_listener_closed(endpoint)


def test_example_budget_failure_still_closes_listener_and_context(library):
  before = current_context()
  with (
    pytest.raises(HttpError, match="response_too_large"),
    bind_correlation_id("sdk-example-rejected"),
    library.local_health_service() as endpoint,
  ):
    library.fetch_health(endpoint, limits=HttpLimits(max_response_bytes=8))
  assert current_context() == before
  _assert_listener_closed(endpoint)
