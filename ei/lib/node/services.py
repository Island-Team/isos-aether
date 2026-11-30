"""Existing leaf services for node authors; ownership remains with the caller.

These names are direct imports, not alternate transports, clocks or logging
implementations. Application entry points configure logging once. Each worker
owns and closes its HttpCall; its supervisor cancels and joins it before Stop.
"""

from ei.lib.clock import SYSTEM_CLOCK, Clock, SystemClock, utc_timestamp
from ei.lib.http import (
  DEFAULT_HTTP_LIMITS,
  HttpCall,
  HttpError,
  HttpLimits,
  HttpResponse,
)
from ei.lib.observability.context import (
  bind_correlation_id,
  bind_log_context,
  current_context,
)
from ei.lib.observability.logging import configure_logging, get_logger, log_once

__all__ = [
  "DEFAULT_HTTP_LIMITS",
  "SYSTEM_CLOCK",
  "Clock",
  "HttpCall",
  "HttpError",
  "HttpLimits",
  "HttpResponse",
  "SystemClock",
  "bind_correlation_id",
  "bind_log_context",
  "configure_logging",
  "current_context",
  "get_logger",
  "log_once",
  "utc_timestamp",
]
