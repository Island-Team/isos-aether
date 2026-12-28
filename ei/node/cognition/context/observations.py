"""Read and cache the authored EOS observations for Environment."""

from __future__ import annotations

import base64
import copy
import threading
import time
from typing import Any

from pydantic import Field

from ei.lib.node import Node, Reject, Settings, Setup, node, shared_payload
from ei.node.cognition.context.context import IMAGE_CONTRACT, SNAPSHOT_CONTRACT
from ei.node.observation_routes import observation_routes


class ObservationSettings(Settings):
  poll_interval_seconds: float = Field(default=1.0, ge=0.05, le=60)
  refresh_snapshot_each_poll: bool = False
  max_snapshot_age_ms: int = Field(default=5000, ge=1, le=60000)
  stop_timeout_seconds: float = Field(default=5.0, ge=0.1, le=30)
  max_image_bytes: int = Field(default=2097152, ge=1, le=4194304)


@node(
  "ei.cognition.context.observations@v0.2",
  settings=ObservationSettings,
  documentation="ei/cognition/context.mdx",
  stop_timeout="stop_timeout_seconds",
)
class Observations(Node[ObservationSettings]):
  """Read images and state snapshots from the configured EOS pools for Environment."""

  def setup(self, setup: Setup) -> None:
    snapshot = shared_payload("robot_snapshot@v0.1")
    image = shared_payload("image_frame@v0.2")
    setup.input(
      "snapshot",
      snapshot,
      self.on_snapshot,
      contract=SNAPSHOT_CONTRACT,
      transport="unix_socket",
      data_class="observation",
      cardinality="one",
    )
    setup.ingress("snapshot", "eos.pool.status.status_snapshot@v0.2", "snapshot")
    setup.input(
      "image",
      image,
      self.on_image,
      required=False,
      contract=IMAGE_CONTRACT,
      transport="unix_socket",
      data_class="image",
      cardinality="one",
    )
    setup.ingress("image", "eos.pool.vision.image_snapshot@v0.2", "frame")
    self.snapshot = setup.output(
      "snapshot", snapshot, contract=SNAPSHOT_CONTRACT, data_class="observation"
    )
    self.image = setup.output(
      "image", image, contract=IMAGE_CONTRACT, data_class="image"
    )

  def _bind_owner(
    self, owner: Any, runtime: Any, instance: dict[str, Any], node_path: str
  ) -> None:
    self._read, self._read_image, *_ = observation_routes(
      owner, instance, self.settings
    )
    for port in ("snapshot", "image"):
      if link := instance.get("inputs", {}).get(port):
        owner.cross_inputs.setdefault((node_path, port), set()).add(
          (link["node"], link["output"])
        )

  def on_start(self) -> None:
    self._lock = threading.RLock()
    self._latest: dict[str, Any] | None = None
    self._frame: dict[str, Any] | None = None
    self.spawn("observations", self._run)

  def on_snapshot(self, value: dict[str, Any]) -> None:
    if (
      value["run_id"] != self.context.run_id
      or value["revision"] != self.context.revision
    ):
      raise Reject("observation run identity mismatch")
    with self._lock:
      self._latest = copy.deepcopy(value)
      self._received = time.monotonic()

  def on_image(self, value: dict[str, Any]) -> None:
    try:
      size = len(base64.b64decode(value["data"], validate=True))
    except ValueError as error:
      raise Reject("invalid observation image data") from error
    if value["encoding"] != "jpeg" or size > self.settings.max_image_bytes:
      raise Reject("invalid observation JPEG")
    with self._lock:
      self._frame = copy.deepcopy(value)
      self._frame_at = time.monotonic()

  def _fresh(self) -> bool:
    if self._latest is None:
      return False
    elapsed = (time.monotonic() - self._received) * 1000
    return elapsed <= self.settings.max_snapshot_age_ms and all(
      m["received_age_ms"] + elapsed <= self.settings.max_snapshot_age_ms
      for m in self._latest["members"]
    )

  def _poll(self, stopped: threading.Event) -> None:
    if stopped.is_set():
      return
    with self._lock:
      previous = self._latest
      refresh = self.settings.refresh_snapshot_each_poll or not self._fresh()
    if refresh and hasattr(self, "_read"):
      sample = self._read()
      with self._lock:
        # A pushed snapshot can arrive while the owner read is in flight.
        if self._latest is previous:
          self.on_snapshot(sample)
    with self._lock:
      if not self._fresh() or stopped.is_set():
        return
      previous_frame = self._frame
    if hasattr(self, "_read_image"):
      try:
        image = self._read_image()
        with self._lock:
          if image and self._frame is previous_frame:
            self.on_image(image)
      except (OSError, ValueError):
        pass
    with self._lock:
      if not self._fresh() or stopped.is_set():
        return
      snapshot = self._latest
      frame = self._frame
      if (
        frame
        and (time.monotonic() - self._frame_at) * 1000
        > self.settings.max_snapshot_age_ms
      ):
        frame = None
    # A fresh snapshot closes each batch so text also advances on unchanged evidence.
    if frame:
      self.image.publish(frame)
    self.snapshot.publish(snapshot)

  def _run(self, stopped: threading.Event) -> None:
    while not stopped.is_set():
      try:
        self._poll(stopped)
      except BlockingIOError:
        pass
      except (ValueError, KeyError, TypeError, OSError) as error:
        self.logger.warning("observations_unavailable", error_type=type(error).__name__)
      stopped.wait(self.settings.poll_interval_seconds)
