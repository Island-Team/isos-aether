"""Read graph-bound EOS snapshots, frames and dispatcher receipts."""

from __future__ import annotations

from typing import Any

from ei.core.system.owner_transport import _post_owner
from ei.node.media import read_frame

_POOL_PENDING = frozenset(
  {"pool_snapshot_warming_up", "pool_Stale", "pool_Empty", "pool_NoNewSample"}
)


def observation_routes(
  owner: Any, instance: dict[str, Any], settings: Any
) -> tuple[Any, ...]:
  """Resolve the exact snapshot and optional image from the same EOS owner."""
  links = instance.get("inputs", {}).get("snapshot", {})
  if (
    not isinstance(links, dict)
    or not isinstance(links.get("node"), str)
    or links.get("output") != "snapshot"
  ):
    raise ValueError("observation requires one authored EOS snapshot source")
  source = links["node"]
  pieces = source.split("/")
  if len(pieces) == 5 and pieces[0] == "eos":
    path = owner.eos_owner_paths.get(pieces[1])
    source = "/".join(["eos", *pieces[2:]])
  elif len(pieces) == 4 and pieces[0] == "eos":
    path = owner.eos_owner_path
  else:
    raise ValueError("robot snapshot source must belong to EOS")
  if path is None:
    raise ValueError("robot snapshot owner is unavailable")
  run_id, revision = owner.run_id, owner.revision
  timeout = min(settings.stop_timeout_seconds / 2, 2.0)
  post = getattr(owner, "post_eos_owner", _post_owner)

  def envelope(op: str) -> dict[str, Any]:
    if (
      owner.run_id != run_id
      or owner.revision != revision
      or owner.data_closed_run == (run_id, revision)
    ):
      raise ValueError("robot owner run is fenced")
    return {
      "schema_version": 1,
      "core": "eos",
      "op": op,
      "run_id": run_id,
      "revision": revision,
    }

  def read() -> dict[str, Any]:
    status, reply = post(
      path, "/v1/observe", {**envelope("observe"), "node": source}, timeout=timeout
    )
    if (
      reply.get("error") in _POOL_PENDING
      and reply.get("run_id") == run_id
      and reply.get("revision") == revision
    ):
      raise BlockingIOError("EOS robot snapshot is not ready")
    if (
      status != 200
      or reply.get("ok") is not True
      or reply.get("run_id") != run_id
      or reply.get("revision") != revision
    ):
      raise ValueError("EOS robot snapshot read failed")
    for output in reply.get("outputs", []):
      sample = output.get("output", {})
      if (
        output.get("node") == source
        and sample.get("port") == "snapshot"
        and isinstance(sample.get("payload"), dict)
      ):
        return sample["payload"]
    raise ValueError("EOS robot snapshot output unavailable")

  image_link = instance.get("inputs", {}).get("image")

  def image() -> dict[str, Any] | None:
    if image_link is None:
      return None
    if not isinstance(image_link, dict) or not isinstance(image_link.get("node"), str):
      raise TypeError("invalid robot image source")
    image_source = image_link["node"]
    image_pieces = image_source.split("/")
    if len(image_pieces) == 5 and image_pieces[1] == pieces[1]:
      image_source = "/".join(["eos", *image_pieces[2:]])
    elif len(image_pieces) != 4 or len(pieces) != 4:
      raise ValueError("robot image must belong to the snapshot EOS owner")
    status, reply = post(
      path,
      "/v1/vision_subscribe",
      {
        **envelope("vision_subscribe"),
        "transfer_path": image_source,
        "source_path": image_source,
      },
      timeout=timeout,
    )
    if (
      status != 200
      or reply.get("ok") is not True
      or reply.get("run_id") != run_id
      or reply.get("revision") != revision
    ):
      raise ValueError("robot image ticket rejected")
    return read_frame(
      reply, run_id, revision, image_source, settings.max_image_bytes, timeout
    )

  return read, image, post, path, timeout, envelope, pieces


def receipt_reader(
  receipt_source: str,
  post: Any,
  path: Any,
  timeout: float,
  envelope: Any,
  run_id: str,
  revision: str,
) -> Any:
  """Observe only the selected owner and Dispatcher under the bound Run."""

  def read_receipt() -> dict[str, Any] | None:
    status, reply = post(
      path,
      "/v1/observe",
      {**envelope("observe"), "node": receipt_source},
      timeout=timeout,
    )
    if reply.get("error") == "observer_not_declared":
      return None  # No command has settled at this authored ingress yet.
    if (
      status != 200
      or reply.get("run_id") != run_id
      or reply.get("revision") != revision
    ):
      raise ValueError("EOS command receipt read failed")
    for output in reply.get("outputs", []):
      sample = output.get("output", {})
      if (
        output.get("node") == receipt_source
        and sample.get("port") == "receipt"
        and isinstance(sample.get("payload"), dict)
      ):
        return sample["payload"]
    return None

  return read_receipt
