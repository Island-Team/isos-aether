"""Managed EI liveness entrypoint; graph execution belongs to the owner."""

from __future__ import annotations

import argparse
import json
import os
import signal
import sys
import threading
from datetime import UTC, datetime
from pathlib import Path

_SRC = Path(__file__).resolve().parents[3]
if str(_SRC) not in sys.path:
  sys.path.insert(0, str(_SRC))

from ei.lib.layout import Layout
from ei.lib.observability import events as shared_events
from ei.lib.observability.logging import (
  _safe_exception_summary,
)
from ei.lib.observability.paths import diagnostic_directory, prepare_log_files


def _ei_log_dir(layout: Layout, args: argparse.Namespace | None = None) -> Path:
  """Select the deployment's diagnostic root without changing other EI data."""
  return diagnostic_directory(
    layout, explicit_log_root=bool(getattr(args, "log_root", None))
  )


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
  """Parse launch arguments."""
  public_name = "ei"
  description = "EI managed graph runtime"
  parser = argparse.ArgumentParser(prog=public_name, description=description)
  parser.add_argument(
    "--etc",
    default=None,
    help="EI configuration root (default: EI_ETC, then root config/ in source mode)",
  )
  parser.add_argument(
    "--island-config",
    default=None,
    help="product configuration selecting shared resources (default: island.toml)",
  )
  parser.add_argument(
    "--state-root",
    default=None,
    help="durable state root containing component namespaces",
  )
  parser.add_argument(
    "--cache-root",
    default=None,
    help="rebuildable cache root containing component namespaces",
  )
  parser.add_argument(
    "--log-root",
    default=None,
    help="diagnostic log root containing component namespaces",
  )
  parser.add_argument("--run-root", default=None, help="process-lifetime runtime root")
  parser.add_argument("--tmp-root", default=None, help="disposable scratch root")
  parser.add_argument(
    "--log-level",
    default=None,
    choices=["DEBUG", "INFO", "WARNING", "ERROR"],
    help="minimum log level (default: [logging] level in config/ei.toml)",
  )
  parser.add_argument(
    "--mode",
    default=None,
    help="launch mode from combined config/ei.toml (legacy modes.toml overrides supported)",
  )
  parser.add_argument(
    "--no-tui",
    action="store_true",
    help="run without the operator console (accepted here for pass-through)",
  )
  parser.add_argument(
    "--health-only",
    action="store_true",
    help="run the owner-supervised liveness child",
  )
  parser.add_argument(
    "--managed",
    action="store_true",
    help="run under IsOS ownership",
  )
  parser.add_argument(
    "--use-proxy",
    action="store_true",
    help=(
      "honor HTTP_PROXY/HTTPS_PROXY/ALL_PROXY from the environment "
      "(default: proxy vars are stripped — see strip_proxy_env)"
    ),
  )
  return parser.parse_args(argv)


_PROXY_VARS = (
  "HTTP_PROXY",
  "HTTPS_PROXY",
  "ALL_PROXY",
  "http_proxy",
  "https_proxy",
  "all_proxy",
)


def strip_proxy_env() -> None:
  """Remove proxy env vars so loopback clients never route through them.

  Local EOS and model endpoints must not inherit a desktop HTTP proxy. EI
  therefore strips common proxy variables by default; pass ``--use-proxy``
  when remote model endpoints require them.
  """
  for name in _PROXY_VARS:
    os.environ.pop(name, None)


def load_dotenv(etc: str | None, layout: Layout) -> list[tuple[Path, list[str]]]:
  """Source the product ``.env`` before loading EI TOML configuration.

  The file is a fallback — variables already exported in the environment win
  (see :mod:`ei.lib.dotenv`). Returns only variable names, so the caller can
  report structured post-configuration diagnostics without printing secrets or
  raw stderr lines into the TUI.
  """
  from ei.lib.dotenv import load_env_file

  candidate = (
    layout.prefix.parent if layout.is_source_ei_checkout else layout.prefix
  ) / ".env"
  loaded = load_env_file(candidate)
  return [(candidate, sorted(loaded))] if loaded else []


def main(argv: list[str] | None = None) -> int:
  """Run only the liveness child of the graph-owning EI service."""
  args = parse_args(argv)
  if not args.managed:
    sys.stderr.write(
      "EI Agent runs through IsOS: Check and Apply the graph, then Run.\n"
    )
    return 2
  if not args.health_only:
    try:
      shared_events.select_run_id(True, os.environ.get("ISOS_RUN_ID"))
    except ValueError:
      sys.stderr.write("EI run binding invalid\n")
      return 2
    sys.stderr.write("EI graph execution requires the owner service.\n")
    return 2
  stopped = threading.Event()
  signal.signal(signal.SIGINT, lambda _signum, _frame: stopped.set())
  signal.signal(signal.SIGTERM, lambda _signum, _frame: stopped.set())
  stopped.wait()
  return 0


def _write_bootstrap_error(path: Path) -> None:
  """Persist an exception raised before structured logging is available."""
  prepare_log_files(path.parent, path.stem)
  with path.open("a", encoding="utf-8") as stream:
    cause = _safe_exception_summary(sys.exc_info()[1])
    record = {
      "timestamp": datetime.now(UTC)
      .isoformat(timespec="milliseconds")
      .replace("+00:00", "Z"),
      "level": "error",
      "source": "ei.main.py@aether-v0.2.3",
      "message": "EI startup failed",
      "event_code": "ei_start_failed",
      "fields": {"cause": cause},
    }
    stream.write(json.dumps(record, ensure_ascii=False) + "\n")
  with path.with_suffix(".log").open("a", encoding="utf-8") as stream:
    stream.write(
      f"ei.main.py@IsOS-aether-v0.2.3[ERROR][{record['timestamp']}]: "
      f"EI startup failed: {cause.replace(chr(13), ' ').replace(chr(10), ' ')}\n"
    )


if __name__ == "__main__":
  raise SystemExit(main())
