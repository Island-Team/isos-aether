"""Owner binding for the robot session's authored snapshot and EOS command lane."""

from __future__ import annotations

from typing import Any, cast

from ei.core.system.owner_transport import _post_owner
from ei.lib.node.runtime import Runtime
from ei.node.bridge.command.robot import RobotControl
from ei.node.bridge.command.robot_media import read_frame

_POOL_PENDING = frozenset(
  {"pool_snapshot_warming_up", "pool_Stale", "pool_Empty", "pool_NoNewSample"}
)


def bind_robot(
  owner: Any, runtime: Runtime, instance: dict[str, Any], node_path: str
) -> None:
  robot = runtime.node
  if not isinstance(robot, RobotControl):
    return
  links = instance.get("inputs", {}).get("snapshot", {})
  if (
    not isinstance(links, dict)
    or not isinstance(links.get("node"), str)
    or links.get("output") != "snapshot"
  ):
    raise ValueError("robot session requires one authored EOS snapshot source")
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
  timeout = min(robot.settings.stop_timeout_seconds / 2, 2.0)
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

  def command(
    control: dict[str, Any], key: str, payload: dict[str, Any]
  ) -> dict[str, Any]:
    target, dispatcher = control["node"], control["dispatcher"]
    if (
      not isinstance(target, str)
      or not target.startswith("eos/hardware/")
      or len(target.split("/")) != 4
    ):
      raise ValueError("robot command target must be owner-local hardware")
    if (
      not isinstance(dispatcher, str)
      or not dispatcher.startswith("eos/dispatcher/parts/")
      or len(dispatcher.split("/")) != 4
    ):
      raise ValueError("robot command requires explicit owner-local dispatcher")
    status, reply = post(
      path,
      "/v1/command",
      {
        **envelope("command"),
        "node": target,
        "port": control["port"],
        "dispatcher": dispatcher,
        "part_port": control["part_port"],
        "command_id": key,
        "payload": payload,
      },
      timeout=timeout,
    )
    if (
      status != 200
      or reply.get("run_id") != run_id
      or reply.get("revision") != revision
    ):
      raise ValueError("EOS robot command response uncertain; no replay")
    return reply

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
      reply, run_id, revision, image_source, robot.settings.max_image_bytes, timeout
    )

  def stop(control: dict[str, Any]) -> dict[str, Any]:
    status, reply = post(
      path,
      "/v1/stop_dispatcher",
      {**envelope("stop_dispatcher"), "dispatcher": control["dispatcher"]},
      timeout=timeout,
    )
    if (
      status != 200
      or reply.get("run_id") != run_id
      or reply.get("revision") != revision
    ):
      raise ValueError("EOS dispatcher Stop response uncertain")
    return reply

  receipt_link = instance.get("inputs", {}).get("receipt")
  if isinstance(receipt_link, dict) and isinstance(receipt_link.get("node"), str):
    receipt_source = receipt_link["node"]
    receipt_pieces = receipt_source.split("/")
    if len(receipt_pieces) == 5 and len(pieces) == 5 and receipt_pieces[1] == pieces[1]:
      receipt_source = "/".join(["eos", *receipt_pieces[2:]])
    elif len(receipt_pieces) != 4 or len(pieces) != 4:
      raise ValueError("robot receipt must belong to the snapshot EOS owner")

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

    cast(RobotControl, robot)._read_receipt = read_receipt

  goal_link = instance.get("inputs", {}).get("goal")
  if not isinstance(goal_link, dict) or not isinstance(goal_link.get("node"), str):
    raise TypeError("robot requires an authored goal source")
  cast(RobotControl, robot)._owner_node_path = node_path
  cast(RobotControl, robot).bind(read, command, image, stop, goal_link["node"])
  for input_name in ("snapshot", "image", "receipt"):
    link = instance.get("inputs", {}).get(input_name)
    if (
      isinstance(link, dict)
      and isinstance(link.get("node"), str)
      and isinstance(link.get("output"), str)
    ):
      owner.cross_inputs.setdefault((node_path, input_name), set()).add(
        (link["node"], link["output"])
      )


def robot_input(
  request: dict[str, Any], owner: Any, *, status: bool = False
) -> tuple[int, dict[str, Any]]:
  expected = {"schema_version", "core", "op", "run_id", "revision", "node"}
  if not status:
    expected |= {"port", "payload"}
  if set(request) != expected:
    return 400, {"error": "invalid_robot_input"}
  if (
    request.get("run_id") != owner.run_id
    or request.get("revision") != owner.revision
    or owner.data_closed_run == (owner.run_id, owner.revision)
  ):
    return 409, {"error": "run_identity_mismatch"}
  runtime = owner.custom_nodes.get(request.get("node"))
  if not isinstance(runtime, Runtime) or not isinstance(runtime.node, RobotControl):
    return 422, {"error": "robot_node_unavailable"}
  robot = runtime.node
  assert isinstance(robot, RobotControl)
  if not status:
    if request.get("port") not in {"goal", "start", "stop"}:
      return 422, {"error": "robot_input_unavailable"}
    try:
      runtime.input({"port": request["port"], "payload": request["payload"]})
    except (ValueError, TypeError, OSError) as error:
      return 422, {"error": "robot_input_rejected", "reason": str(error)[:512]}
  return 200, {
    "schema_version": 1,
    "core": "ei",
    "ok": True,
    "run_id": owner.run_id,
    "revision": owner.revision,
    "status": cast(RobotControl, robot).status(),
  }
