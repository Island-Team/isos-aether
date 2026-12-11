"""Python uses the versioned native foundation without a duplicate runtime."""

from __future__ import annotations

import ctypes
import json
import socket
import time
from datetime import UTC
from pathlib import Path

import pytest
from isos_foundation import FoundationError
from isos_foundation._binding import ClockSnapshot, call, load_library, native_library
from isos_foundation.alignment import AlignmentConfig, ClockSample, align_clock
from isos_foundation.clock import SYSTEM_CLOCK, clock_info
from isos_foundation.logging import (
  append_event,
  append_record,
  normalize_event,
  render_event,
  render_record,
  sanitize_value,
)
from isos_foundation.transport.lines import read_line


def _event() -> dict[str, object]:
  return {
    "timestamp": "2026-11-27T00:00:00.000Z",
    "level": "info",
    "source": "ei.test@v1",
    "event_code": "foundation_test",
    "message": "Foundation ready",
    "fields": {
      "token": "private-token",
      "prompt": "private-prompt",
      "detail": "ready",
    },
  }


def test_native_clock_matches_python_host_monotonic_domain() -> None:
  import time

  before = time.monotonic_ns()
  observed = SYSTEM_CLOCK.monotonic_ns()
  after = time.monotonic_ns()
  assert before <= observed <= after
  assert SYSTEM_CLOCK.utc_now().tzinfo == UTC
  assert clock_info()["domain"] == "steady_boot"
  assert str(clock_info()["clock_id"]).startswith("steady_boot:")


def test_native_event_sanitizer_renderer_and_writer_agree(tmp_path: Path) -> None:
  tmp_path.chmod(0o700)
  event = _event()
  expected = normalize_event(event)
  assert expected["fields"]["token"] == "<redacted>"
  assert expected["fields"]["prompt"] == "<excluded>"
  rendered = render_event(expected)
  assert "private-token" not in rendered and "private-prompt" not in rendered
  append_event(tmp_path, "ei", event, policy={})
  assert json.loads((tmp_path / "ei.jsonl").read_text()) == expected
  assert (tmp_path / "ei.log").read_text() == rendered
  assert (tmp_path / "ei.jsonl").stat().st_mode & 0o777 == 0o600


def test_native_input_adapter_bounds_cycles_and_large_python_objects() -> None:
  cyclic: list[object] = []
  cyclic.append(cyclic)
  assert sanitize_value(cyclic) == ["<cycle>"]
  assert sanitize_value("private" * 100_000, key="token") == "<redacted>"
  assert sanitize_value(b"private bytes") == {"type": "bytes", "bytes": 13}


def test_native_alignment_rejects_stale_and_respects_pause_and_reset() -> None:
  config = AlignmentConfig(
    max_sample_age_ns=100, min_rate=0.0, max_rate=10.0, max_uncertainty_ns=100
  )
  samples = [
    ClockSample("sim:test", "steady_boot:test", 1, 0, 0, 100, False, 1),
    ClockSample("sim:test", "steady_boot:test", 1, 1, 20, 110, False, 1),
  ]
  aligned = align_clock(samples, config, now_ns=115)
  assert aligned["epoch"] == 1 and aligned["simulation_ns"] == 30
  paused = align_clock(
    [*samples, ClockSample("sim:test", "steady_boot:test", 1, 2, 20, 120, True, 1)],
    config,
    now_ns=150,
  )
  assert paused["paused"] and paused["simulation_ns"] == 20
  with pytest.raises(FoundationError, match="two active samples"):
    align_clock(
      [
        *samples,
        ClockSample("sim:test", "steady_boot:test", 2, 0, 0, 130, False, 1),
      ],
      config,
      now_ns=130,
    )
  reset = align_clock(
    [
      *samples,
      ClockSample("sim:test", "steady_boot:test", 2, 0, 0, 130, False, 1),
      ClockSample("sim:test", "steady_boot:test", 2, 1, 2, 131, False, 1),
    ],
    config,
    now_ns=131,
  )
  assert reset["epoch"] == 2 and reset["simulation_ns"] == 2
  with pytest.raises(FoundationError):
    align_clock(samples, config, now_ns=1000)


def test_native_abi_checks_output_capacity_before_side_effects(tmp_path: Path) -> None:
  request = json.dumps(
    {
      "op": "append_event",
      "directory": str(tmp_path),
      "stem": "ei",
      "event": _event(),
      "max_bytes": 65536,
      "backups": 1,
    }
  ).encode()
  source = ctypes.create_string_buffer(request)
  output = ctypes.create_string_buffer(8)
  written = ctypes.c_size_t()
  result = native_library().isos_foundation_call(
    source, len(request), output, len(output), ctypes.byref(written)
  )
  assert result == 2 and written.value == 65536
  assert not (tmp_path / "ei.jsonl").exists()
  assert call({"op": "limits"})["abi_version"] == 1
  snapshot = ClockSnapshot()
  assert native_library().isos_foundation_clock_read(ctypes.byref(snapshot)) == 0


def test_missing_native_library_fails_explicitly(tmp_path: Path) -> None:
  with pytest.raises(FoundationError, match="native foundation is missing"):
    load_library(tmp_path / "missing.so")


def test_diagnostic_write_failure_does_not_escape_or_print_raw_record(
  monkeypatch, capsys, tmp_path: Path
) -> None:
  import logging

  from ei.lib.observability import logging as diagnostics

  def failed(*args: object, **kwargs: object) -> None:
    raise FoundationError("native write failed")

  monkeypatch.setattr(diagnostics, "append_record", failed)
  handler = diagnostics._CoreFileHandler(tmp_path, diagnostics.diagnostic_settings())
  handler.setFormatter(
    logging.Formatter('{"message":"private-provider-payload"}', validate=False)
  )
  handler.emit(
    logging.LogRecord(
      "ei.test", logging.ERROR, __file__, 1, "private-provider-payload", (), None
    )
  )
  assert handler.write_failures == 1
  assert "private-provider-payload" not in capsys.readouterr().err


def test_owner_diagnostic_failure_does_not_change_lifecycle_result(monkeypatch) -> None:
  from ei.core.system import owner_logs

  def failed(*args: object, **kwargs: object) -> None:
    raise FoundationError("native write failed")

  monkeypatch.setattr(owner_logs, "_write_core_log", failed)
  assert owner_logs._core_log("info", "Owner started") is None


_CONFORMANCE = json.loads(
  (
    Path(__file__).resolve().parents[3]
    / "contract/fixtures/foundation/conformance.json"
  ).read_text()
)["cases"]


@pytest.mark.parametrize("case", _CONFORMANCE, ids=lambda case: case["name"])
def test_shared_native_python_conformance_cases(case: dict) -> None:
  if "error_contains" in case:
    with pytest.raises(FoundationError, match=case["error_contains"]):
      call(case["request"])
  else:
    assert call(case["request"]) == case["value"]


def test_packaged_binding_loads_its_library_without_checkout(tmp_path: Path) -> None:
  import os
  import shutil
  import subprocess
  import sys

  package = (
    Path(__file__).resolve().parents[3]
    / "crates/island-foundation/python/isos_foundation"
  )
  installed = tmp_path / "pkg/isos_foundation"
  shutil.copytree(
    package, installed, ignore=shutil.ignore_patterns("__pycache__", "_native")
  )
  native = Path(native_library()._name)
  (installed / "_native").mkdir()
  shutil.copy2(native, installed / "_native/libisos_foundation.so")
  result = subprocess.run(
    [
      sys.executable,
      "-c",
      "from isos_foundation import SYSTEM_CLOCK; from isos_foundation._binding import library_candidates; assert len(library_candidates()) == 1; assert SYSTEM_CLOCK.monotonic_ns() > 0",
    ],
    cwd=tmp_path,
    env={**os.environ, "PYTHONPATH": str(tmp_path / "pkg")},
    capture_output=True,
    text=True,
    check=False,
  )
  assert result.returncode == 0, result.stderr


def test_admitted_owner_records_preserve_large_messages_and_typed_fields(
  tmp_path: Path,
) -> None:
  tmp_path.chmod(0o700)
  event = _event()
  event["message"] = "valid-owner-message " * 600
  event["fields"] = {
    "payload_sequence": 2**63,
    "raw_status": "not a private provider payload",
  }
  append_record(tmp_path, "ei", event, policy={})
  assert json.loads((tmp_path / "ei.jsonl").read_text()) == event
  assert "payload_sequence=" not in render_record(event)
  invalid = {**event, "fields": {"not_json": object()}}
  with pytest.raises(TypeError, match="only JSON"):
    append_record(tmp_path, "ei", invalid, policy={})
  assert len((tmp_path / "ei.jsonl").read_text().splitlines()) == 1


def test_missing_utc_drops_logging_without_fabricating_time_or_failing_owner_work(
  monkeypatch, tmp_path: Path
) -> None:
  import io
  import logging

  import structlog
  from ei.lib.observability import logging as diagnostics

  class MissingUtc:
    def utc_now(self):
      raise FoundationError("UTC clock unavailable")

  monkeypatch.setattr(diagnostics, "_clock", MissingUtc())
  with pytest.raises(structlog.DropEvent):
    diagnostics._timestamp(None, "info", {})
  formatter = structlog.stdlib.ProcessorFormatter(
    foreign_pre_chain=[diagnostics._timestamp],
    processor=diagnostics._render_diagnostic_json,
  )
  native_handler = diagnostics._CoreFileHandler(
    tmp_path, diagnostics.diagnostic_settings()
  )
  native_handler.setFormatter(formatter)
  stream = io.StringIO()
  console_handler = diagnostics._SafeStreamHandler(stream)
  console_handler.setFormatter(formatter)
  record = logging.LogRecord(
    "ei.test", logging.INFO, __file__, 1, "private input", (), None
  )
  native_handler.emit(record)
  console_handler.emit(record)
  assert native_handler.write_failures == 1
  assert not stream.getvalue()
  assert not (tmp_path / "ei.jsonl").exists()


def test_admitted_records_reject_deep_data_without_rewriting() -> None:
  event = _event()
  nested: object = 1
  for _ in range(70):
    nested = [nested]
  event["fields"] = {"nested": nested}
  with pytest.raises(ValueError, match="nesting"):
    render_record(event)


def test_c_client_uses_the_canonical_foundation_header(tmp_path: Path) -> None:
  import shutil
  import subprocess

  root = Path(__file__).resolve().parents[3]
  source = tmp_path / "foundation_client.c"
  source.write_text("""#include "isos_foundation.h"
#include <assert.h>
#include <stddef.h>
#include <string.h>
_Static_assert(sizeof(IsosClockSnapshot) == 24, "clock ABI size");
_Static_assert(offsetof(IsosClockSnapshot, unix_timestamp_ns) == 8, "clock ABI offset");
int main(void) {
  assert(isos_foundation_abi_version() == ISOS_FOUNDATION_ABI_VERSION);
  IsosClockSnapshot snapshot = {0};
  assert(isos_foundation_clock_read(&snapshot) == 0);
  assert(snapshot.monotonic_ns > 0 && snapshot.reserved == 0);
  const char request[] = "{\\\"op\\\":\\\"clock_info\\\"}";
  unsigned char response[ISOS_FOUNDATION_BUFFER_BYTES] = {0};
  size_t length = 0;
  assert(isos_foundation_call((const unsigned char *)request, sizeof(request)-1,
    response, sizeof(response), &length) == 0);
  assert(length < sizeof(response));
  assert(strstr((const char *)response, "\\\"ok\\\":true") != NULL);
  return 0;
}
""")
  compiler = shutil.which("cc")
  assert compiler is not None, "the documented C compiler prerequisite is required"
  library = Path(str(native_library()._name))
  executable = tmp_path / "foundation_client"
  subprocess.run(
    [
      compiler,
      "-std=c11",
      "-I",
      str(root / "contract/foundation"),
      str(source),
      str(library),
      f"-Wl,-rpath,{library.parent}",
      "-o",
      str(executable),
    ],
    check=True,
    capture_output=True,
    text=True,
  )
  subprocess.run([str(executable)], check=True, capture_output=True, text=True)


@pytest.mark.parametrize(
  ("frame", "limit"),
  [(b"x" * 4096 + b"\n", 4096), (b"truncated", 32), (b"one\ntwo\n", 32)],
)
def test_stream_line_rejects_invalid_framing(frame, limit):
  receiver, sender = socket.socketpair()
  with receiver, sender:
    sender.sendall(frame)
    sender.shutdown(socket.SHUT_WR)
    with pytest.raises(ValueError):
      read_line(receiver, limit, time.monotonic() + 1)


def test_stream_line_enforces_deadline_and_accepts_exact_limit():
  receiver, sender = socket.socketpair()
  with receiver, sender:
    frame = b"x" * 4096 + b"\n"
    sender.sendall(frame)
    with pytest.raises(TimeoutError):
      read_line(receiver, len(frame), time.monotonic() - 1)
    assert read_line(receiver, len(frame), time.monotonic() + 1) == frame
