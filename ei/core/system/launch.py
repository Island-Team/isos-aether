"""EI launch implementation.

Thin composition root: configures logging, resolves external EOS endpoints,
and starts the decision pipeline.
"""

from __future__ import annotations

import argparse
import asyncio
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

from ei.core import launch as launch_core
from ei.core import launch_empty
from ei.core.bridge.operator.northbound import NorthboundBindError
from ei.core.mission.recall import RecallIndex
from ei.core.system.stages import load_stage_runtime
from ei.lib.config import (
  LaunchConfig,
  load_launch_config,
  resolve_etc_root,
)
from ei.lib.contracts import configure as configure_contracts
from ei.lib.contracts import schema_registry
from ei.lib.durable_state import DurableStateError, runtime_lock
from ei.lib.layout import Layout
from ei.lib.observability import events as shared_events
from ei.lib.observability.logging import (
  _safe_exception_summary,
  bind_correlation_id,
  configure_logging,
  get_logger,
)
from ei.lib.observability.paths import diagnostic_directory, prepare_log_files
from ei.lib.resources import configured_resources, require_eos_contracts


def _ei_log_dir(layout: Layout, args: argparse.Namespace | None = None) -> Path:
  """Select the deployment's diagnostic root without changing other EI data."""
  return diagnostic_directory(
    layout, explicit_log_root=bool(getattr(args, "log_root", None))
  )


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
  """Parse launch arguments."""
  public_name = "ei"
  description = "EI decision runtime"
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
    help="run the managed EI process without pipeline or dataflow",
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


def _resolve_docs_corpus(config: LaunchConfig, layout: Layout) -> LaunchConfig:
  """Inject an absolute EI documentation corpus into launch config."""
  raw = config.memory.docs_corpus
  if not raw:
    return config
  corpus = Path(raw).expanduser()
  if not corpus.is_absolute():
    parts = corpus.parts
    if parts[:3] == ("share", "doc", "ei"):
      corpus = Path(*parts[3:])
    elif parts[:1] == ("docs",):
      corpus = Path(*parts[1:])
    corpus = layout.doc / "ei" / corpus
  memory = config.memory.model_copy(update={"docs_corpus": str(corpus.resolve())})
  return config.model_copy(update={"memory": memory})


def build_recall_index(config: LaunchConfig, cache_dir: Path) -> RecallIndex | None:
  """Build the §3.2 sqlite-vec recall index, or ``None`` when unavailable.

  The vector implementation is imported lazily. A missing dependency or
  extension — or ``vector_recall = false`` — degrades to keyword recall with
  one INFO log; startup never depends on sqlite-vec being present.
  """
  log = get_logger("ei.main")
  if not config.launch.memory:
    # [launch] memory = false (§3.2): the master switch is off, so no vec.db
    # is even attempted — the composition root opens no memory stores at all.
    return None
  if not config.memory.vector_recall:
    return None
  try:
    from ei.core.mission.memory import SqliteVecIndex

    return SqliteVecIndex(cache_dir / "memory" / "vec.db")
  except Exception as exc:
    log.info("vector_recall_unavailable", error=str(exc))
    return None


async def _run_unbound(
  args: argparse.Namespace,
  config: LaunchConfig,
  *,
  layout: Layout,
  stage_run_id: str | None = None,
) -> int:
  """Run the decision pipeline with composition-root-resolved mutable paths."""
  log = get_logger("ei.main")
  stage_runtime = (
    load_stage_runtime(Path(args.etc), stage_run_id)
    if getattr(args, "managed", False) and stage_run_id is not None
    else None
  )
  state_dir = layout.component_state("ei")
  cache_dir = layout.component_cache("ei")
  log_dir = _ei_log_dir(layout, args)
  tmp_dir = layout.component_tmp("ei")
  with bind_correlation_id() as cid:
    log.info(
      "ei_launch",
      etc=args.etc,
      state=str(state_dir),
      cache=str(cache_dir),
      log=str(log_dir),
      run=str(layout.component_run("ei")),
      tmp=str(tmp_dir),
      log_level=config.logging.level,
      correlation_id=cid,
    )
    log.info(
      "config_resolved",
      mode=config.mode,
      server=f"{config.server.host}:{config.server.port}",
      gateway=config.gateway.endpoint,
      backend_enabled=config.launch.backend,
      operator_primitives=config.primitives.expose_operator,
    )
    if not config.launch.backend:
      return await launch_empty(config, state_dir=state_dir)
    return await launch_core(
      config,
      stage_runtime=stage_runtime,
      managed=bool(getattr(args, "managed", False)),
      state_dir=state_dir,
      etc=args.etc,
      defaults_root=layout.ei_defaults,
      recall_index=build_recall_index(config, cache_dir),
    )


async def run(
  args: argparse.Namespace,
  config: LaunchConfig,
  *,
  layout: Layout,
  stage_run_id: str | None = None,
) -> int:
  """Launch the stage pipeline."""
  return await _run_unbound(
    args,
    config,
    layout=layout,
    stage_run_id=stage_run_id,
  )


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
  """Entry point: resolve config, configure logging, run the async pipeline."""
  args = parse_args(argv)
  layout = Layout.resolve(
    state=args.state_root,
    cache=args.cache_root,
    log=args.log_root,
    run=args.run_root,
    tmp=args.tmp_root,
  )
  if args.health_only:
    if not args.managed:
      raise ValueError("health-only mode requires managed ownership")
    # Owner-side graph data pass has no worker operation state. A deployment's
    # liveness child must not contend with another deployment's runtime lock.
    stopped = threading.Event()
    signal.signal(signal.SIGINT, lambda _signum, _frame: stopped.set())
    signal.signal(signal.SIGTERM, lambda _signum, _frame: stopped.set())
    stopped.wait()
    return 0
  try:
    with runtime_lock(layout.component_state("ei")):
      return _run_locked(args, layout)
  except DurableStateError:
    sys.stderr.write("EI runtime state unavailable or runtime already active\n")
    return 1


def _run_locked(args: argparse.Namespace, layout: Layout) -> int:
  """Hold the durable owner lock from bootstrap through terminal event."""
  try:
    run_id = shared_events.select_run_id(args.managed, os.environ.get("ISOS_RUN_ID"))
  except ValueError:
    # Before the event sink exists there is no authenticated deployment run.
    diagnostic = _ei_log_dir(layout, args) / "ei.jsonl"
    diagnostic.parent.mkdir(parents=True, exist_ok=True)
    with diagnostic.open("a", encoding="utf-8") as stream:
      stream.write(
        json.dumps(
          {
            "timestamp": datetime.now(UTC)
            .isoformat(timespec="milliseconds")
            .replace("+00:00", "Z"),
            "level": "error",
            "source": "ei.main.py@aether-v0.2.3",
            "message": "Invalid run binding",
          }
        )
        + "\n"
      )
    sys.stderr.write("EI run binding invalid\n")
    return 2
  log_dir = _ei_log_dir(layout, args)
  try:
    if args.island_config is not None:
      selected_product_config = Path(args.island_config).expanduser()
      if not selected_product_config.is_absolute():
        selected_product_config = layout.prefix / selected_product_config
      os.environ["ISLAND_CONFIG"] = str(selected_product_config.resolve())
    shared = configured_resources(layout, args.island_config)
    require_eos_contracts(shared)
    configure_contracts(shared)
    schema_registry()
    dotenv_files = load_dotenv(args.etc, layout)
    args.etc = str(resolve_etc_root(args.etc, layout=layout))
    if not args.use_proxy:
      strip_proxy_env()
    config = _resolve_docs_corpus(
      load_launch_config(
        etc=args.etc,
        mode=args.mode,
        defaults=layout.ei_defaults,
      ),
      layout,
    )
    level = args.log_level or config.logging.level
    configure_logging(
      log_dir=log_dir,
      config=config.logging,
      level=level,
      run_id=run_id,
      managed=args.managed,
    )
  except Exception:
    _write_bootstrap_error(log_dir / "ei.jsonl")
    if args.managed:
      return 1
    raise
  log = get_logger("ei.main")
  shared_events.emit("ei_starting")
  for path, variables in dotenv_files:
    log.info("dotenv_loaded", path=str(path), variables=variables)

  try:
    result = asyncio.run(
      run(
        args,
        config,
        layout=layout,
        stage_run_id=run_id,
      )
    )
    shared_events.flush()
    if result == 0:
      shared_events.emit(
        "ei_stopped",
        fields={
          "state": "stop_unconfirmed" if shared_events.stop_unconfirmed() else "stopped"
        },
      )
    elif not shared_events.ready_emitted():
      shared_events.emit("ei_start_failed", fields={"reason_code": "internal"})
    return result
  except NorthboundBindError as exc:
    shared_events.flush()
    if not shared_events.ready_emitted():
      shared_events.emit(
        "ei_start_failed", fields={"reason_code": "listener_unavailable"}
      )
    log.error(
      "northbound_listener_unavailable",
      host=exc.host,
      port=exc.port,
      reason="address_in_use",
    )
    return 1
  except Exception:
    shared_events.flush()
    if not shared_events.ready_emitted():
      shared_events.emit("ei_start_failed", fields={"reason_code": "internal"})
    log.exception("ei_unhandled_error")
    if args.managed:
      return 1
    raise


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
