"""Compatibility exports for the shared bounded IsOS HTTP client."""

from isos_foundation.http import (
  DEFAULT_HTTP_LIMITS,
  HttpCall,
  HttpError,
  HttpLimits,
  HttpResponse,
)

__all__ = ["DEFAULT_HTTP_LIMITS", "HttpCall", "HttpError", "HttpLimits", "HttpResponse"]
