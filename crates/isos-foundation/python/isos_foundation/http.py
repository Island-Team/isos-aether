"""Bounded HTTP(S) calls with explicit lifetime, cancellation and no domain imports.

A call may perform several sequential exchanges under one monotonic deadline.
It follows neither redirects nor environment proxies and never retries. The
caller owns status interpretation, JSON/SSE decoding and any domain identity.
"""

from __future__ import annotations

import http.client
import math
import socket
import threading
from collections.abc import Iterator, Mapping
from dataclasses import dataclass
from typing import Self
from urllib.parse import urlsplit

from .clock import SYSTEM_CLOCK, Clock


class HttpError(Exception):
  """A bounded transport failure; code never contains URLs, headers or bodies."""

  def __init__(self, code: str) -> None:
    super().__init__(code)
    self.code = code


@dataclass(frozen=True)
class HttpLimits:
  timeout_seconds: float = 60.0
  connect_timeout_seconds: float = 2.0
  max_request_bytes: int = 16 * 1024 * 1024
  max_response_bytes: int = 16 * 1024 * 1024
  max_line_bytes: int = 1024 * 1024

  def __post_init__(self) -> None:
    for value in (self.timeout_seconds, self.connect_timeout_seconds):
      if type(value) not in (int, float) or not math.isfinite(value) or value <= 0:
        raise ValueError("HTTP timeouts must be finite positive numbers")
    for value in (self.max_request_bytes, self.max_response_bytes, self.max_line_bytes):
      if type(value) is not int or value <= 0:
        raise ValueError("HTTP byte limits must be positive integers")


DEFAULT_HTTP_LIMITS = HttpLimits()


class HttpCall:
  """One locally cancellable deadline, with at most one active HTTP response.

  Use literals when bounded resolver lifetime is required: stdlib hostname
  resolution cannot be interrupted by socket shutdown. Cancellation proves local
  I/O cleanup only after the caller joins its worker; it cannot stop remote work.
  """

  def __init__(
    self, limits: HttpLimits = DEFAULT_HTTP_LIMITS, *, clock: Clock = SYSTEM_CLOCK
  ) -> None:
    self.limits = limits
    self._clock = clock
    self._deadline = clock.monotonic() + limits.timeout_seconds
    self._lock = threading.RLock()
    self._reason: str | None = None
    self._closed = False
    self._connection: http.client.HTTPConnection | None = None
    self._socket: socket.socket | None = None
    self._response: HttpResponse | None = None
    self._timer: threading.Timer | None = None

  @property
  def reason(self) -> str | None:
    with self._lock:
      return self._reason

  def __enter__(self) -> Self:
    with self._lock:
      if self._timer is not None or self._closed:
        raise HttpError("call_already_used")
      self._timer = threading.Timer(
        max(0, self._deadline - self._clock.monotonic()), self.cancel, args=("timeout",)
      )
      self._timer.daemon = True
      self._timer.start()
    return self

  def __exit__(self, *_args: object) -> None:
    self.close()

  def cancel(self, reason: str = "cancelled") -> None:
    if reason not in {"cancelled", "timeout"}:
      raise ValueError("unsupported HTTP cancellation reason")
    with self._lock:
      if self._closed:
        return
      if self._reason is None:
        self._reason = reason
      if self._socket is not None:
        try:
          self._socket.shutdown(socket.SHUT_RDWR)
        except OSError:
          pass

  def _check(self) -> None:
    if self._clock.monotonic() >= self._deadline:
      self.cancel("timeout")
    with self._lock:
      if self._reason is not None:
        raise HttpError(self._reason)
      if self._closed:
        raise HttpError("call_closed")

  def open(
    self,
    url: str,
    *,
    method: str = "GET",
    body: bytes | None = None,
    headers: Mapping[str, str] | None = None,
  ) -> HttpResponse:
    self._check()
    if self._timer is None:
      raise HttpError("call_not_started")
    if body is not None and len(body) > self.limits.max_request_bytes:
      raise HttpError("request_too_large")
    try:
      parts = urlsplit(url)
      if (
        parts.scheme not in {"http", "https"}
        or not parts.hostname
        or parts.username is not None
        or parts.password is not None
        or parts.fragment
      ):
        raise HttpError("invalid_url")
      port = parts.port
      host = parts.hostname
    except ValueError:
      raise HttpError("invalid_url") from None
    if self._response is not None:
      self._response.close()
    if self._connection is not None:
      self._connection.close()
    connection_type = (
      http.client.HTTPSConnection
      if parts.scheme == "https"
      else http.client.HTTPConnection
    )
    try:
      connection = connection_type(
        host,
        port,
        timeout=min(
          self.limits.connect_timeout_seconds,
          max(0.001, self._deadline - self._clock.monotonic()),
        ),
      )
    except (ValueError, http.client.InvalidURL):
      raise HttpError("invalid_url") from None
    with self._lock:
      self._connection = connection
      self._socket = None
    try:
      self._check()
      connection.connect()
      with self._lock:
        self._socket = connection.sock
      self._check()
      assert connection.sock is not None
      connection.sock.settimeout(max(0.001, self._deadline - self._clock.monotonic()))
      path = parts.path or "/"
      if parts.query:
        path += "?" + parts.query
      connection.request(method, path, body, dict(headers or {}))
      raw = connection.getresponse()
      self._check()
      response = HttpResponse(self, raw)
      self._response = response
      return response
    except TimeoutError:
      self.cancel("timeout")
      self._check()
      raise HttpError("timeout") from None
    except (ValueError, http.client.InvalidURL):
      self._check()
      raise HttpError("invalid_request") from None
    except (OSError, http.client.HTTPException):
      self._check()
      raise HttpError("transport_unavailable") from None

  def close(self) -> None:
    with self._lock:
      if self._closed:
        return
      # Interrupt a reader before closing buffered response objects.
      if self._socket is not None:
        try:
          self._socket.shutdown(socket.SHUT_RDWR)
        except OSError:
          pass
      self._closed = True
      timer = self._timer
      if timer is not None:
        timer.cancel()
    if timer is not None:
      timer.join()
    if self._response is not None:
      self._response.close()
    if self._connection is not None:
      self._connection.close()
    with self._lock:
      self._socket = None


class HttpResponse:
  """A response whose reads and line iteration share one cumulative byte budget."""

  def __init__(self, call: HttpCall, raw: http.client.HTTPResponse) -> None:
    self._call, self._raw = call, raw
    self._count = 0
    self.status = raw.status
    self.headers = raw.headers

  def __enter__(self) -> Self:
    return self

  def __exit__(self, *_args: object) -> None:
    self.close()

  def read(self, size: int = -1) -> bytes:
    return self._read(size, line=False)

  def _read(self, size: int, *, line: bool) -> bytes:
    self._call._check()
    remaining = self._call.limits.max_response_bytes - self._count
    bound = min(remaining, self._call.limits.max_line_bytes) if line else remaining
    count = bound + 1 if size < 0 else min(size, bound + 1)
    try:
      data = self._raw.readline(count) if line else self._raw.read(count)
    except TimeoutError:
      self._call.cancel("timeout")
      self._call._check()
      raise HttpError("timeout") from None
    except (OSError, http.client.HTTPException):
      self._call._check()
      raise HttpError("transport_unavailable") from None
    self._call._check()
    self._count += len(data)
    if self._count > self._call.limits.max_response_bytes:
      raise HttpError("response_too_large")
    if line and len(data) > self._call.limits.max_line_bytes:
      raise HttpError("line_too_large")
    return data

  def __iter__(self) -> Iterator[bytes]:
    while line := self._read(-1, line=True):
      yield line

  def close(self) -> None:
    self._raw.close()
