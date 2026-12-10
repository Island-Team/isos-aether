"""Sustained, bounded CPU-buffer streaming smoke cases over the node harness.

Synthetic payload generation is outside measurement. Both methods use three
in-flight slots and an independent acknowledgement reader; shared slots cannot
be reused until the consumer finishes checksum validation. No runtime route,
actuator authority, neural inference or GPU transfer is implemented here.
"""

from __future__ import annotations

import argparse
import json
import multiprocessing as mp
import os
import resource
import socket
import struct
import threading
import time
import zlib
from multiprocessing.shared_memory import SharedMemory
from pathlib import Path

from tests.ei.benchmarks.harness import Lane, distribution, environment, measure

_HEADER = struct.Struct("!IQQ")  # payload bytes, sequence, slot
_ACK = struct.Struct("!QQI")  # sequence, receiver completion time, CRC
_MAX_PAYLOAD = 16 << 20


def read_buffer(peer: socket.socket, size: int) -> bytearray:
  data = bytearray(size)
  view = memoryview(data)
  offset = 0
  while offset < size:
    count = peer.recv_into(view[offset:])
    if not count:
      raise EOFError("stream peer disconnected")
    offset += count
  return data


def workload(name: str) -> tuple[bytes, int, dict]:
  """Valid numeric/raw-image layouts; constant synthetic samples, no codec."""
  if name == "control":
    return (
      struct.pack("<6d", *([0.25] * 6)),
      1000,
      {
        "shape": [6],
        "dtype": "float64",
        "deadline_us": 2000,
      },
    )
  if name == "tensor":
    return (
      struct.pack("<f", 0.25) * (1 << 20),
      60,
      {
        "shape": [1, 64, 128, 128],
        "dtype": "float32",
        "deadline_us": 16667,
      },
    )
  if name == "cloud":
    return (
      struct.pack("<4f", 1, 2, 3, 0.5) * 100000,
      30,
      {
        "shape": [100000, 4],
        "dtype": "float32 XYZI",
        "deadline_us": 33333,
      },
    )
  if name == "image":
    return (
      bytes((37, 83, 149)) * (1920 * 1080),
      30,
      {
        "shape": [1080, 1920, 3],
        "dtype": "uint8 RGB",
        "deadline_us": 33333,
      },
    )
  raise ValueError(f"unknown workload {name}")


def stream_worker(
  peer: socket.socket,
  name: str | None,
  size: int,
  slots: int,
  checksum: int,
  delay_s: float,
  report,
) -> None:
  region = SharedMemory(name=name) if name else None
  peer.settimeout(10)
  previous = -1
  count = 0
  cpu = time.process_time()
  started = time.monotonic_ns()
  try:
    while True:
      length, sequence, slot = _HEADER.unpack(read_buffer(peer, _HEADER.size))
      if length == 0:
        break
      if length != size or slot >= slots or sequence <= previous:
        raise ValueError("invalid size, slot or stream identity")
      if delay_s:
        time.sleep(delay_s)
      if region is not None:
        buffer = region.buf
        if buffer is None:
          raise RuntimeError("shared region closed before consumption")
        data = buffer[slot * size : (slot + 1) * size]
        try:
          if struct.unpack("!Q", data[:8])[0] != sequence:
            raise ValueError("shared slot overwritten before acknowledgement")
          actual = zlib.crc32(data[8:])
        finally:
          data.release()
      else:
        data = read_buffer(peer, size)
        if struct.unpack("!Q", data[:8])[0] != sequence:
          raise ValueError("wrong payload sequence")
        actual = zlib.crc32(memoryview(data)[8:])
      if actual != checksum:
        raise ValueError("stream payload corruption")
      previous = sequence
      count += 1
      peer.sendall(_ACK.pack(sequence, time.monotonic_ns(), actual))
    report.send(
      {
        "completed": count,
        "cpu_s": time.process_time() - cpu,
        "elapsed_s": (time.monotonic_ns() - started) / 1e9,
        "peak_rss_kib": resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
      }
    )
  finally:
    if region is not None:
      region.close()
    peer.close()
    report.close()


class StreamProbe:
  """Pipelined sender. Handler completion is send completion, not receipt."""

  def __init__(self, payload: bytes, method: str, slots: int = 3, delay_s: float = 0):
    if not 0 < len(payload) <= _MAX_PAYLOAD or slots < 1:
      raise ValueError("invalid payload or slot bound")
    if method not in {"socket", "shared"}:
      raise ValueError("invalid stream method")
    self.payload = payload
    self.wire_size = len(payload) + 8
    self.checksum = zlib.crc32(payload)
    self.slots = slots
    self.available = threading.Semaphore(slots)
    self.region = (
      SharedMemory(create=True, size=self.wire_size * slots)
      if method == "shared"
      else None
    )
    self.peer, child = socket.socketpair()
    self.peer.settimeout(10)
    context = mp.get_context("spawn")
    self.report, remote_report = context.Pipe(duplex=False)
    self.worker = context.Process(
      target=stream_worker,
      args=(
        child,
        self.region.name if self.region else None,
        self.wire_size,
        slots,
        self.checksum,
        delay_s,
        remote_report,
      ),
    )
    self.worker.start()
    child.close()
    remote_report.close()
    self.receipts: list[tuple[int, int]] = []
    self.reader_error: str | None = None
    self.inflight = 0
    self.max_inflight = 0
    self.condition = threading.Condition()
    self.reader = threading.Thread(target=self._read_ack, daemon=True)
    self.reader.start()

  def _read_ack(self) -> None:
    try:
      while True:
        sequence, completed, checksum = _ACK.unpack(read_buffer(self.peer, _ACK.size))
        if checksum != self.checksum:
          raise ValueError("invalid checksum acknowledgement")
        with self.condition:
          self.receipts.append((sequence, completed))
          self.inflight -= 1
          self.condition.notify_all()
        self.available.release()
    except (EOFError, OSError, ValueError) as exc:
      self.reader_error = f"{type(exc).__name__}: {exc}"

  def __call__(self, sequence: int) -> None:
    if not self.available.acquire(timeout=10):
      raise TimeoutError("stream in-flight window exhausted")
    # Slots follow actual sends, not offered sequence: latest replacement can
    # skip sequence values, so sequence modulo slots would overwrite live data.
    with self.condition:
      slot = getattr(self, "sent", 0) % self.slots
      self.sent = getattr(self, "sent", 0) + 1
      self.inflight += 1
      self.max_inflight = max(self.max_inflight, self.inflight)
    if self.region is not None:
      start = slot * self.wire_size
      buffer = self.region.buf
      if buffer is None:
        raise RuntimeError("shared region closed before publication")
      buffer[start : start + 8] = struct.pack("!Q", sequence)
      buffer[start + 8 : start + self.wire_size] = self.payload
    self.peer.sendall(_HEADER.pack(self.wire_size, sequence, slot))
    if self.region is None:
      self.peer.sendall(struct.pack("!Q", sequence))
      self.peer.sendall(self.payload)

  def finish(self) -> dict:
    """Drain receipts and prove peer exit before reclaiming shared storage."""
    try:
      with self.condition:
        if not self.condition.wait_for(lambda: self.inflight == 0, timeout=10):
          raise TimeoutError(f"missing stream receipt: {self.reader_error}")
      self.peer.sendall(_HEADER.pack(0, 0, 0))
      if not self.report.poll(10):
        raise TimeoutError("missing worker report")
      result = self.report.recv()
      self.worker.join(10)
      if self.worker.is_alive() or self.worker.exitcode != 0:
        raise RuntimeError("stream worker failed to exit")
      self.reader.join(10)
      if self.reader.is_alive():
        raise TimeoutError("ack reader did not exit")
      return result
    finally:
      if self.worker.is_alive():
        self.worker.terminate()
        self.worker.join(10)
      self.peer.close()
      self.reader.join(10)
      self.report.close()
      if self.region is not None:
        self.region.close()
        self.region.unlink()


def rss_bytes(pid: int | None) -> int:
  if pid is None:
    return 0
  try:
    fields = Path(f"/proc/{pid}/statm").read_text().split()
    return int(fields[1]) * os.sysconf("SC_PAGE_SIZE")
  except (FileNotFoundError, ProcessLookupError):
    return 0


def run_stream(
  name: str,
  method: str,
  seconds: float,
  *,
  rate: int | None = None,
  policy: str = "latest",
  delay_s: float = 0,
  slots: int = 3,
) -> dict:
  payload, default_rate, metadata = workload(name)
  rate = default_rate if rate is None else rate
  if seconds <= 0 or rate < 1:
    raise ValueError("positive duration and rate required")
  probe = StreamProbe(payload, method, slots=slots, delay_s=delay_s)
  memory: list[dict] = []
  stop_monitor = threading.Event()

  def monitor() -> None:
    while not stop_monitor.is_set():
      memory.append(
        {
          "at_ns": time.monotonic_ns(),
          "parent": rss_bytes(os.getpid()),
          "peer": rss_bytes(probe.worker.pid),
        }
      )
      stop_monitor.wait(0.1)

  monitor_thread = threading.Thread(target=monitor, daemon=True)
  monitor_thread.start()
  shutdown_start = 0
  try:
    # Warm receiver and map pages; discard warm-up identities/receipts.
    probe(0)
    with probe.condition:
      if not probe.condition.wait_for(lambda: probe.inflight == 0, timeout=10):
        raise TimeoutError("warm-up did not complete")
      probe.receipts.clear()
    # Production sequence must remain strictly increasing after warm-up.
    lane = Lane(
      lambda sequence: probe(sequence + 1),
      capacity=1 if policy == "latest" else 64,
      policy=policy,
    )
    result = measure(
      lane,
      items=max(1, int(rate * seconds)),
      rate_hz=rate,
      deadline_us=metadata["deadline_us"],
      raw=True,
    )
    shutdown_start = time.monotonic_ns()
  finally:
    try:
      worker = probe.finish()
    finally:
      stop_monitor.set()
      monitor_thread.join(2)
  shutdown_s = (time.monotonic_ns() - shutdown_start) / 1e9
  offers = {row["sequence"]: row for row in result.pop("offers")}
  sent = result.pop("receipts")
  expected = [row["sequence"] for row in sent if row["error"] is None]
  identities = [sequence - 1 for sequence, _ in probe.receipts]
  if identities != expected or worker["completed"] != len(identities) + 1:
    raise RuntimeError("lost, duplicate, reordered or foreign stream receipt")
  receiver_latency = [
    stamp - offers[sequence - 1]["offered_ns"] for sequence, stamp in probe.receipts
  ]
  receiver_age = [
    stamp - offers[sequence - 1]["scheduled_ns"] for sequence, stamp in probe.receipts
  ]
  deadline_misses = sum(age > metadata["deadline_us"] * 1000 for age in receiver_age)
  steady_memory = [row for row in memory[len(memory) // 3 :] if row["peer"] > 0]
  return {
    "case": name,
    "method": method,
    "requested_seconds": seconds,
    "rate_hz": rate,
    "policy": policy,
    "receiver_delay_s": delay_s,
    "payload_bytes": len(payload),
    "wire_payload_bytes": probe.wire_size,
    "metadata": metadata,
    "payload_crc32": probe.checksum,
    "sender": result,
    "receiver_completed": len(identities),
    "receiver_from_offer": distribution(receiver_latency),
    "receiver_from_schedule": distribution(receiver_age),
    "receiver_deadline_misses": deadline_misses,
    "unsatisfied": len(offers) - len(identities) + deadline_misses,
    "payload_mib_per_s": len(identities)
    * len(payload)
    / result["elapsed_s"]
    / (1 << 20),
    "max_inflight": probe.max_inflight,
    "slot_budget_bytes": probe.wire_size * probe.slots if method == "shared" else 0,
    "worker": worker,
    "shutdown_s": shutdown_s,
    "rss_samples": memory,
    "steady_rss_span_bytes": {
      key: max(row[key] for row in steady_memory)
      - min(row[key] for row in steady_memory)
      for key in ("parent", "peer")
    }
    if steady_memory
    else {},
    "limits": [
      "synthetic CPU buffers, Python peers, checksum scan included; no compression/inference/GPU",
      "shared writer copies once into ring; receiver scans mapped bytes without payload copy",
      "socket receiver allocates one bytearray per frame; kernel transfer adds copying",
      "parent RSS includes harness offer/receipt retention; not a constant-memory soak harness",
      "worker report includes one warm-up frame; timings use the common host monotonic clock",
      "receipt times are checksum completion, not EOS admission or physical completion",
    ],
  }


def main() -> None:
  parser = argparse.ArgumentParser(__doc__)
  parser.add_argument("--output", type=Path, required=True)
  parser.add_argument("--seconds", type=float, default=30)
  parser.add_argument(
    "--cases",
    nargs="+",
    choices=("control", "tensor", "cloud", "image"),
    default=["control", "tensor", "cloud", "image"],
  )
  parser.add_argument(
    "--methods", nargs="+", choices=("socket", "shared"), default=["socket", "shared"]
  )
  parser.add_argument("--rate", type=int)
  parser.add_argument("--slots", type=int, default=3)
  parser.add_argument("--policy", choices=("fifo", "latest"), default="latest")
  parser.add_argument("--receiver-delay-ms", type=float, default=0)
  args = parser.parse_args()
  if args.seconds <= 0 or args.receiver_delay_ms < 0 or args.slots < 1:
    parser.error("positive seconds and nonnegative delay required")
  args.output.parent.mkdir(parents=True, exist_ok=True)
  rows = []
  for case in args.cases:
    for method in args.methods:
      row = run_stream(
        case,
        method,
        args.seconds,
        rate=args.rate,
        policy=args.policy,
        delay_s=args.receiver_delay_ms / 1000,
        slots=args.slots,
      )
      rows.append(row)
      args.output.write_text(
        json.dumps({"environment": environment(), "results": rows}, indent=2) + "\n"
      )
      print(
        json.dumps(
          {
            key: value
            for key, value in row.items()
            if key not in {"rss_samples", "sender", "limits"}
          }
        ),
        flush=True,
      )


if __name__ == "__main__":
  main()
