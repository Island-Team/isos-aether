"""Persist bounded section-change counters independently of prompt assembly."""

from __future__ import annotations

import json
from pathlib import Path

from ei.lib.observability.logging import get_logger


class ChangeOrder:
  """Keep lifetime ordering counters while rendered text remains process-local."""

  def __init__(self, path: Path | None) -> None:
    self._change_frequency_path = path
    self._log = get_logger("ei.core.cognition.context")
    self._change_stats = self._load()
    self._runtime_values: dict[str, str] = {}

  def observe(self, kind: str, rendered: str) -> float:
    """Return the persisted lifetime change rate for one dynamic section.

    The first sample in each process establishes a fresh baseline, so prompt
    edits made before startup do not count as runtime changes. Only counts are
    persisted; rendered prompt or observation text is never written here.
    """
    samples, changes = self._change_stats.get(kind, (0, 0))
    prior_text = self._runtime_values.get(kind)
    self._runtime_values[kind] = rendered
    if prior_text is None:
      return changes / samples if samples else 0.0
    samples += 1
    changes += int(prior_text != rendered)
    self._change_stats[kind] = (samples, changes)
    return changes / samples

  def _load(self) -> dict[str, tuple[int, int]]:
    """Load lifetime ordering counters; malformed state degrades to defaults."""
    path = self._change_frequency_path
    if path is None or not path.exists():
      return {}
    try:
      document = json.loads(path.read_text(encoding="utf-8"))
      raw_sections = document.get("sections", {})
      if document.get("version") != 1 or not isinstance(raw_sections, dict):
        raise ValueError("unsupported context-order state")
      loaded: dict[str, tuple[int, int]] = {}
      for kind, raw in raw_sections.items():
        if not isinstance(kind, str) or not isinstance(raw, dict):
          continue
        samples = int(raw.get("samples", 0))
        changes = int(raw.get("changes", 0))
        if samples >= 0 and 0 <= changes <= samples:
          loaded[kind] = (samples, changes)
      return loaded
    except (OSError, ValueError, TypeError, json.JSONDecodeError) as exc:
      self._log.warning("context_order_state_ignored", path=str(path), reason=str(exc))
      return {}

  def save(self) -> None:
    """Atomically persist lifetime counters below the configured state root."""
    path = self._change_frequency_path
    if path is None:
      return
    document = {
      "version": 1,
      "sections": {
        kind: {"samples": samples, "changes": changes}
        for kind, (samples, changes) in sorted(self._change_stats.items())
      },
    }
    temporary = path.with_suffix(path.suffix + ".tmp")
    try:
      path.parent.mkdir(parents=True, exist_ok=True)
      temporary.write_text(
        json.dumps(document, ensure_ascii=False, sort_keys=True) + "\n",
        encoding="utf-8",
      )
      temporary.replace(path)
    except OSError as exc:
      temporary.unlink(missing_ok=True)
      self._log.warning(
        "context_order_state_write_failed", path=str(path), reason=str(exc)
      )
