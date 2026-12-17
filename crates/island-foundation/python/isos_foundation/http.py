"""Bounded HTTP(S) calls with explicit lifetime, cancellation and no domain imports.

A call may perform several sequential exchanges under one monotonic deadline.
It follows neither redirects nor environment proxies and never retries. The
caller owns status interpretation, JSON/SSE decoding and any domain identity.
"""

from __future__ import annotations

import errno
import http.client
import math
import select
import socket
import ssl
import threading
from collections.abc import Iterator, Mapping
from dataclasses import dataclass
from urllib.parse import urlsplit

from typing_extensions import Self

from .clock import SYSTEM_CLOCK, Clock


class HttpError(Exception):
  """A bounded transport failure; code never contains URLs, headers or bodies."""

  def __init__(self, code: str) -> None:
    super().__init__(code)
    self.code = code


@dataclass(frozen=True)
class HttpLimits:
  timeout_seconds: float | None = 60.0
  connect_timeout_seconds: float | None = 2.0
  max_request_bytes: int | None = 16 * 1024 * 1024
  max_response_bytes: int | None = 16 * 1024 * 1024
  max_line_bytes: int | None = 1024 * 1024

  def __post_init__(self) -> None:
    for value in (self.timeout_seconds, self.connect_timeout_seconds):
      if value is not None and (
        type(value) not in (int, float) or not math.isfinite(value) or value <= 0
      ):
        raise ValueError("HTTP timeouts must be finite positive numbers")
    for value in (self.max_request_bytes, self.max_response_bytes, self.max_line_bytes):
      if value is not None and (type(value) is not int or value <= 0):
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
    self._deadline = (
      None
      if limits.timeout_seconds is None
      else clock.monotonic() + limits.timeout_seconds
    )
    self._started = False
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
      if self._started or self._closed:
        raise HttpError("call_already_used")
      self._started = True
      if self._deadline is not None:
        self._timer = threading.Timer(
          max(0, self._deadline - self._clock.monotonic()),
          self.cancel,
          args=("timeout",),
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
    if self._deadline is not None and self._clock.monotonic() >= self._deadline:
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
    if not self._started:
      raise HttpError("call_not_started")
    if (
      body is not None
      and self.limits.max_request_bytes is not None
      and len(body) > self.limits.max_request_bytes
    ):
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
    connect_timeout = self.limits.connect_timeout_seconds
    remaining = self._remaining()
    if remaining is not None:
      connect_timeout = (
        remaining if connect_timeout is None else min(connect_timeout, remaining)
      )
    tls = parts.scheme == "https"
    connection_type = http.client.HTTPSConnection if tls else http.client.HTTPConnection
    try:
      connection = connection_type(host, port, timeout=connect_timeout)
    except (ValueError, http.client.InvalidURL):
      raise HttpError("invalid_url") from None
    with self._lock:
      self._connection = connection
      self._socket = None
    try:
      self._check()
      if self.limits.connect_timeout_seconds is None:
        connection.sock = self._connect(
          host, port if port is not None else connection.default_port, tls
        )
      else:
        connection.connect()
        with self._lock:
          self._socket = connection.sock
      self._check()
      assert connection.sock is not None
      connection.sock.settimeout(self._remaining())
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

  def _remaining(self) -> float | None:
    if self._deadline is None:
      return None
    return max(0.001, self._deadline - self._clock.monotonic())

  def _connect(self, host: str, port: int, tls: bool) -> socket.socket:
    """Attach the socket before TCP and TLS complete so Stop can interrupt I/O."""
    last_error: OSError | None = None
    for family, kind, proto, _, address in socket.getaddrinfo(
      host, port, type=socket.SOCK_STREAM
    ):
      self._check()
      sock = socket.socket(family, kind, proto)
      try:
        with self._lock:
          self._socket = sock
        sock.setblocking(False)
        status = sock.connect_ex(address)
        if status in {
          errno.EINPROGRESS,
          errno.EALREADY,
          errno.EWOULDBLOCK,
          errno.EINTR,
        }:
          while True:
            self._check()
            if select.select([], [sock], [], 0.1)[1]:
              status = sock.getsockopt(socket.SOL_SOCKET, socket.SO_ERROR)
              break
        if status:
          raise OSError(status, "HTTP connection failed")
        self._check()
        sock.settimeout(self._remaining())
        if tls:
          context = ssl.create_default_context()
          context.set_alpn_protocols(["http/1.1"])
          with self._lock:
            self._check()
            sock = context.wrap_socket(
              sock, server_hostname=host, do_handshake_on_connect=False
            )
            self._socket = sock
          sock.do_handshake()
        return sock
      except TimeoutError:
        sock.close()
        raise
      except OSError as error:
        sock.close()
        last_error = error
      except BaseException:
        sock.close()
        raise
    if last_error is not None:
      raise last_error
    raise OSError("HTTP host has no addresses")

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
    total = self._call.limits.max_response_bytes
    line_limit = self._call.limits.max_line_bytes if line else None
    bounds = [
      limit
      for limit in (None if total is None else total - self._count, line_limit)
      if limit is not None
    ]
    count = size
    if bounds:
      maximum = min(bounds) + 1
      count = maximum if size < 0 else min(size, maximum)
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
    if total is not None and self._count > total:
      raise HttpError("response_too_large")
    if line_limit is not None and len(data) > line_limit:
      raise HttpError("line_too_large")
    return data

  def __iter__(self) -> Iterator[bytes]:
    while line := self._read(-1, line=True):
      yield line

  def close(self) -> None:
    self._raw.close()
