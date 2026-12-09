#!/usr/bin/env python3
"""Compose a compact model-control graph from a hardware discovery fragment."""

from __future__ import annotations

import argparse
import copy
import json
import math
from pathlib import Path
from typing import Any

if __package__:
    from .graph_requirements import refresh_requirements
else:
    from graph_requirements import refresh_requirements


def motion_profile(
    part: dict[str, Any], control: dict[str, Any]
) -> dict[str, Any] | None:
    """Qualify target execution only from explicit discovered controller semantics."""
    step = part.get("command_step_ms")
    if (
        type(step) not in (int, float)
        or not math.isfinite(step)
        or not 10 <= step <= 100
        or part.get("can_control") is not True
        or part.get("can_observe") is not True
        or part.get("id") != control.get("id")
        or part.get("command_schema") != control.get("schema")
        or part.get("frame") != control.get("frame")
        or part.get("unit") != "normalized"
        or part.get("input_min") != -1
        or part.get("input_max") != 1
    ):
        return None
    result: dict[str, Any] = {"step_seconds": step / 1000, "max_effort": 0.5}
    role = part.get("role")
    semantics = part.get("semantics", "")
    axes = part.get("axes")
    if role == "base":
        if (
            axes != ["x", "y", "yaw"]
            or part.get("frame") != "base_link"
            or semantics
            != "one environment control step; no velocity duration integration"
            or part.get("observation_fields") != ["base_position", "base_rotation"]
        ):
            return None
        return {**result, "kind": "base_relative"}
    if role == "arm":
        if (
            axes != ["dx", "dy", "dz", "droll", "dpitch", "dyaw"]
            or part.get("frame") not in ("robot_base", "world")
            or "Cartesian translation increments and rotation axis-angle vector scaled components"
            not in semantics
            or part.get("output_units") != {"translation": "m", "rotation": "rad"}
            or part.get("observation_fields")
            != ["end_effector_position_relative", "end_effector_rotation_relative"]
        ):
            return None
        kind, count = "arm_relative", 6
    elif role == "torso":
        if (
            axes != ["lift"]
            or part.get("frame") != "joint_local"
            or semantics
            != "one environment control step; no velocity duration integration"
            or part.get("joint_types") != [2]
            or part.get("observation_fields") != ["joint_positions"]
        ):
            return None
        kind, count = "torso_relative", 1
        result["joint_names"] = part.get("joint_names")
    elif role == "gripper":
        names = part.get("joint_names")
        lower, upper = part.get("actuator_min"), part.get("actuator_max")
        if (
            semantics != "binary latch mapped to the gripper controller's signed input"
            or axes != ["close"]
            or part.get("positive_directions") != {"close": "1 closes; 0 opens"}
            or part.get("observation_fields") != ["gripper_qpos"]
            or part.get("joint_types") != [2, 2]
            or not isinstance(names, list)
            or len(names) != 2
            or not all(isinstance(name, str) and name for name in names)
            or not isinstance(lower, list)
            or not isinstance(upper, list)
            or len(lower) != 2
            or len(upper) != 2
            or not all(
                type(value) in (int, float) and math.isfinite(value)
                for value in lower + upper
            )
            or not (lower[0] == 0 < upper[0] and lower[1] < upper[1] == 0)
        ):
            return None
        return {
            **result,
            "kind": "gripper",
            "joint_names": names,
            "open_positions": [upper[0], lower[1]],
            "closed_positions": [0, 0],
        }
    else:
        return None
    lower, upper = part.get("output_min"), part.get("output_max")
    if (
        part.get("mapping") != "controller output_min/output_max scaling"
        or not isinstance(lower, list)
        or not isinstance(upper, list)
        or len(lower) != count
        or len(upper) != count
        or not all(
            type(value) in (int, float) and math.isfinite(value)
            for value in lower + upper
        )
        or not all(
            high > 0 and low == -high for low, high in zip(lower, upper, strict=True)
        )
    ):
        return None
    if kind == "torso_relative" and (
        not isinstance(result["joint_names"], list)
        or len(result["joint_names"]) != 1
        or not isinstance(result["joint_names"][0], str)
        or not result["joint_names"][0]
    ):
        return None
    return {**result, "kind": kind, "scales": upper}


def motion_capabilities(fragment: dict[str, Any]) -> dict[str, Any]:
    """Retain raw controls, adding profiles only for qualified manifest entries."""
    capabilities = copy.deepcopy(fragment["capabilities"])
    manifest = fragment.get("robot_manifest", {})
    parts = manifest.get("parts", []) if isinstance(manifest, dict) else []
    for control in capabilities.get("controls", []):
        control.pop("motion", None)
        matches = [
            part
            for part in parts
            if isinstance(part, dict) and part.get("id") == control.get("id")
        ]
        if (
            len(matches) == 1
            and (profile := motion_profile(matches[0], control)) is not None
        ):
            control["motion"] = profile
    return capabilities


def add_pool_ingest(graph: dict[str, Any]) -> None:
    """Make publication visible using the existing descriptor-preserving writer."""
    nodes = graph["nodes"]
    for instance, config in graph["eos_instances"].items():
        for name, pool in config.get("pools", {}).items():
            source = pool["source_node"]
            if nodes[source]["node_type"] == "eos.pool.ingest.writer@v0.2":
                continue
            writer = f"eos/{instance}/pool/ingest/{name}"
            if writer in nodes:
                raise ValueError(f"pool writer placement already exists: {writer}")
            nodes[writer] = {
                "node_type": "eos.pool.ingest.writer@v0.2",
                "label": f"Ingest {name}",
                "description": "Preserve the producer payload and source timestamp",
                "inputs": {"data": {"node": source, "output": pool["source_port"]}},
            }
            pool["source_node"] = writer
            pool["source_port"] = "data"


def compose(
    fragment: dict[str, Any],
    *,
    model_camera: str | None = None,
    model_port: int | None = None,
    pool_budget_bytes: int | None = None,
) -> dict[str, Any]:
    nodes = copy.deepcopy(fragment["nodes"])
    pools: dict[str, Any] = {}
    resources: dict[str, Any] = {}
    cameras = []
    for member in fragment["members"]:
        if member["node"] not in nodes:
            raise ValueError("discovery member references absent hardware")
        if member["type_id"] == "image_frame@v0.2":
            cameras.append(member)
            continue
        pool = "state_" + str(len(resources))
        pools[pool] = {
            "kind": "status",
            "source_node": member["node"],
            "source_port": member["port"],
            "type_id": member["type_id"],
            "max_sample_bytes": 4096,
            "capacity_bytes": 16384,
            "max_age_ms": 5000,
        }
        resources[member["id"]] = {
            "pool": pool,
            "access": "copy",
            "max_copy_bytes": 131072,
            "max_borrowed_bytes": 4096,
            "max_age_ms": 5000,
        }
    if not resources or not cameras:
        raise ValueError("the robot graph requires real status and cameras")
    agents = sorted(
        (camera for camera in cameras if camera.get("view_role") == "agent"),
        key=lambda camera: camera["id"],
    )
    spectators = sorted(
        (camera for camera in cameras if camera.get("view_role") == "spectator"),
        key=lambda camera: camera["id"],
    )
    if len(agents) + len(spectators) != len(cameras):
        raise ValueError("camera discovery must declare agent or spectator view_role")
    if not agents or not spectators:
        raise ValueError(
            "the robot graph requires an agent camera and a free spectator camera"
        )
    selected = agents[0]
    if model_camera is not None:
        matches = [
            camera
            for camera in agents
            if model_camera in (camera["id"], camera["node"])
        ]
        if len(matches) != 1:
            raise ValueError("model camera must select one declared agent camera")
        selected = matches[0]
    # This first graph intentionally selects one EOS owner. Cross-robot fusion
    # needs explicit authority and is not implied by shared payload schemas.
    prefixes = {
        "/".join(member["node"].split("/")[:2]) for member in fragment["members"]
    }
    if len(prefixes) != 1:
        raise ValueError("discovery fragment must belong to one EOS instance")
    prefix = prefixes.pop()
    instance = prefix.split("/")[1]
    snapshot = prefix + "/interface/egress/status"
    image = prefix + "/interface/egress/model_image"
    context = "ei/cognition/context/robot"
    llama = "ei/cognition/model/llama"
    bridge = "ei/bridge/command/dispatch"
    ingress = prefix + "/interface/ingress/command"
    goal = "isos/ui/text/command"
    dispatchers = {
        control["dispatcher"]
        for control in fragment["capabilities"].get("controls", [])
    }
    if len(dispatchers) != 1:
        raise ValueError("the robot graph requires one discovered Dispatcher")
    dispatcher_local = dispatchers.pop()
    dispatcher = prefix + "/" + dispatcher_local.removeprefix("eos/")
    dispatcher_node = nodes.get(dispatcher)
    if (
        dispatcher_node is None
        or dispatcher_node["node_type"] not in (
            "eos.dispatcher.parts.control@v0.2",
            "eos.dispatcher.parts.control_event@v0.2",
        )
    ):
        raise ValueError("discovered Dispatcher must exist in the hardware fragment")
    dispatcher_node["node_type"] = "eos.dispatcher.parts.control_event@v0.2"
    dispatcher_node.setdefault("inputs", {})["request"] = {
        "node": ingress,
        "output": "command",
    }
    # Retain every agent view as its own pool. The image interface's resource
    # selects one; operators can rebind it without changing camera settings.
    image_resources = {}
    for index, camera in enumerate(agents):
        source = nodes[camera["node"]]
        bound = source.get("observation", {}).get("max_payload_bytes")
        if type(bound) is not int or bound <= 0:
            raise ValueError(
                "camera node must declare a positive observation payload bound"
            )
        pool = f"agent_image_{index}"
        pools[pool] = {
            "kind": "vision",
            "source_node": camera["node"],
            "source_port": camera["port"],
            "type_id": camera["type_id"],
            "max_sample_bytes": bound,
            "capacity_bytes": 2 * bound,
            "max_age_ms": 5000,
        }
        image_resources[camera["id"]] = {
            "pool": pool,
            "access": "copy",
            "max_copy_bytes": 4 * bound,
            "max_borrowed_bytes": bound,
            "max_age_ms": 5000,
        }
    nodes[snapshot] = {
        "node_type": "eos.interface.egress.status_snapshot@v0.2",
        "label": "Available robot snapshot",
        "settings": {
            "min_members": 1,
            "warmup": {"required_members": sorted(resources), "timeout_ms": 3000},
            "capabilities": motion_capabilities(fragment),
        },
        "resources": resources,
    }
    nodes[image] = {
        "node_type": "eos.interface.egress.image_snapshot@v0.2",
        "resources": {"data": image_resources[selected["id"]]},
    }
    nodes[goal] = {"node_type": "isos.ui.text.input@v0.2", "label": "Robot goal"}
    nodes[context] = {
        "node_type": "ei.cognition.context.robot_event@v0.2",
        "label": "Robot context and session",
        "settings": {"target_control": True},
        "inputs": {
            "goal": {"node": goal, "output": "text"},
            "snapshot": {"node": snapshot, "output": "snapshot"},
            "image": {"node": image, "output": "frame"},
            "receipt": {"node": dispatcher, "output": "receipt"},
            "feedback": {"node": bridge, "output": "feedback"},
        },
    }
    nodes[llama] = {
        "node_type": "ei.cognition.model.llama@v0.2",
        "label": "Llama inference",
        "settings": {} if model_port is None else {"port": model_port},
        "inputs": {
            "text": {"node": context, "output": "text"},
            "image": {"node": context, "output": "image"},
            "cancel": {"node": context, "output": "cancel"},
        },
    }
    transfer = "ei/bridge/output/model_monitor"
    nodes[transfer] = {
        "node_type": "ei.bridge.output.model_monitor@v0.2",
        "label": "Inference monitor transfer",
        "inputs": {
            port: {"node": llama, "output": port} for port in ("result", "info")
        },
    }
    nodes["isos/ui/model/monitor"] = {
        "node_type": "isos.ui.model.monitor@v0.2",
        "label": "Model output",
        "inputs": {
            port: {"node": transfer, "output": port} for port in ("result", "info")
        },
    }
    nodes[bridge] = {
        "node_type": "ei.bridge.command.dispatch_event@v0.2",
        "label": "Text to typed robot command",
        "settings": {"target_control": True, "retained_commands": 4096},
        "inputs": {
            "text": {"node": llama, "output": "text"},
            "context": {"node": context, "output": "text"},
            "intent": {"node": context, "output": "intent"},
            "snapshot": {"node": context, "output": "snapshot"},
            "stop": {"node": context, "output": "cancel"},
            "motion": {"node": context, "output": "motion"},
        },
    }
    nodes[ingress] = {
        "node_type": "eos.interface.ingress.command_event@v0.2",
        "label": "Dispatcher command ingress",
        "settings": {"dispatcher": dispatcher_local},
        "inputs": {"command": {"node": bridge, "output": "command"}},
    }
    for index, camera in enumerate(spectators):
        control = f"isos/ui/control/camera_{index}"
        camera_ingress = prefix + f"/interface/ingress/camera_{index}"
        nodes[control] = {
            "node_type": "isos.ui.control.camera@v0.2",
            "label": "Free camera control",
        }
        nodes[camera_ingress] = {
            "node_type": "eos.interface.ingress.camera_control@v0.2",
            "label": "Free camera control transfer",
            "inputs": {"control": {"node": control, "output": "control"}},
        }
        nodes[camera["node"]].setdefault("inputs", {})["control"] = {
            "node": camera_ingress,
            "output": "control",
        }
        flow = prefix + f"/interface/egress/camera_{index}"
        nodes[flow] = {
            "node_type": "eos.interface.egress.camera_flow@v0.2",
            "inputs": {"frame": {"node": camera["node"], "output": camera["port"]}},
        }
        nodes[f"isos/ui/monitor/camera_{index}"] = {
            "node_type": "isos.ui.monitor.camera@v0.2",
            "label": "Free camera"
            if len(spectators) == 1
            else camera["id"].split("/")[-1],
            "inputs": {"frame": {"node": flow, "output": "frame"}},
        }
    for path, node in nodes.items():
        node.setdefault("label", path.split("/")[-1])
        node.setdefault("description", "")
    graph = {
        "version": "0.2.1",
        "robots": {"default": {"name": "Model controlled simulated robot"}},
        "eos_instances": {
            instance: {
                "robot_id": "default",
                **(
                    {"pool_budget_bytes": pool_budget_bytes}
                    if pool_budget_bytes is not None
                    else {}
                ),
                "pools": pools,
            }
        },
        "nodes": nodes,
    }
    add_pool_ingest(graph)
    refresh_requirements(graph)
    return graph


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fragment", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument(
        "--model-camera",
        help="Agent camera device ID or node path; defaults to the first sorted agent view",
    )
    parser.add_argument(
        "--model-port",
        type=int,
        help="Explicit model endpoint override; otherwise use the node default",
    )
    parser.add_argument(
        "--pool-budget-bytes",
        type=int,
        help="Explicit EOS budget override; otherwise use the owner default",
    )
    args = parser.parse_args()
    if args.model_port is not None and not 1 <= args.model_port <= 65535:
        parser.error("model port must be 1–65535")
    if args.pool_budget_bytes is not None and args.pool_budget_bytes <= 0:
        parser.error("pool budget must be positive")
    graph = compose(
        json.loads(args.fragment.read_text()),
        model_camera=args.model_camera,
        model_port=args.model_port,
        pool_budget_bytes=args.pool_budget_bytes,
    )
    args.output.write_text(json.dumps(graph, indent=2, allow_nan=False) + "\n")


if __name__ == "__main__":
    main()
