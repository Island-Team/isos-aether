"""Native/Python policy conformance for bounded local diagnostic files."""

from __future__ import annotations

import json
import tempfile
import unittest
from pathlib import Path

from isos_foundation import FoundationError
from isos_foundation.logging import (
  EventStream,
  append_event,
  append_record,
  render_record,
)


class LoggingPolicyTests(unittest.TestCase):
  def setUp(self) -> None:
    self.temporary = tempfile.TemporaryDirectory()
    self.addCleanup(self.temporary.cleanup)
    self.directory = Path(self.temporary.name)

  def event(self, level: str = "info", kind: str = "status") -> dict[str, object]:
    return {
      "timestamp": "2026-11-29T00:00:00.000Z",
      "level": level,
      "source": "ei.runtime@aether-v0.2.3",
      "event_code": "stream_state",
      "message": "Stream ready",
      "fields": {"log_kind": kind, "sequence": 42},
    }

  def test_plain_header_and_typed_details_are_separate(self) -> None:
    event = self.event()
    append_record(self.directory, "ei", event, policy={})
    self.assertEqual(
      render_record(event),
      "ei.runtime@IsOS-aether-v0.2.3[INFO][2026-11-29T00:00:00.000Z]: Stream ready\n",
    )
    self.assertEqual((self.directory / "ei.log").read_text(), render_record(event))
    self.assertEqual(json.loads((self.directory / "ei.jsonl").read_text()), event)

  def test_debug_requires_explicit_policy_and_stream_keeps_configuration(self) -> None:
    event = self.event("debug")
    append_event(self.directory, "ei", event, policy={})
    self.assertFalse((self.directory / "ei.jsonl").exists())
    stream = EventStream(
      self.directory,
      "ei",
      max_bytes=4096,
      backups=1,
      policy={"level": "debug", "detail": "verbose", "flow_interval_ms": 100},
    )
    line = json.dumps(event) + "\n"
    self.assertEqual(stream.write(line), len(line))
    self.assertIn("[DEBUG]", (self.directory / "ei.log").read_text())
    self.assertEqual(json.loads((self.directory / "ei.jsonl").read_text()), event)

  def test_standard_samples_high_frequency_flow_without_readable_noise(self) -> None:
    event = self.event(kind="flow")
    for _ in range(100):
      append_record(self.directory, "ei", event, policy={"flow_interval_ms": 60_000})
    lines = (self.directory / "ei.jsonl").read_text().splitlines()
    self.assertEqual(len(lines), 1)
    self.assertFalse((self.directory / "ei.log").exists())

  def test_minimal_omits_data_but_retains_diagnostic_errors(self) -> None:
    append_record(
      self.directory, "ei", self.event(kind="detail"), policy={"detail": "minimal"}
    )
    self.assertFalse((self.directory / "ei.jsonl").exists())
    append_record(
      self.directory,
      "ei",
      self.event("error", "detail"),
      policy={"detail": "minimal"},
    )
    self.assertFalse((self.directory / "ei.log").exists())
    self.assertEqual(
      json.loads((self.directory / "ei.jsonl").read_text())["level"], "error"
    )
    append_record(self.directory, "ei", self.event("error"), policy={})
    self.assertIn("[ERROR]", (self.directory / "ei.log").read_text())

  def test_explicit_policy_and_canonical_event_identity_are_required(self) -> None:
    with self.assertRaises(TypeError):
      append_record(self.directory, "ei", self.event())  # type: ignore[call-arg]
    with self.assertRaises(TypeError):
      EventStream(self.directory, "ei")  # type: ignore[call-arg]
    missing_identity = self.event()
    del missing_identity["event_code"]
    with self.assertRaises(FoundationError):
      render_record(missing_identity)
    self.assertFalse((self.directory / "ei.jsonl").exists())

  def test_invalid_policy_is_rejected_before_writing(self) -> None:
    for policy in (
      {"detail": "all"},
      {"level": "all"},
      {"flow_interval_ms": 99},
      {"typo": True},
    ):
      with self.assertRaises(FoundationError):
        append_record(self.directory, "ei", self.event(), policy=policy)
    self.assertFalse((self.directory / "ei.jsonl").exists())


if __name__ == "__main__":
  unittest.main()
