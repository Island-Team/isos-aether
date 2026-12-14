"""Camera role routing and node-setting preservation in robot graph composition."""

from __future__ import annotations

import copy
import json
import unittest
from pathlib import Path

from scripts.robot_graph import (
    add_pool_ingest,
    compose,
    motion_capabilities,
    motion_profile,
)


def fragment() -> dict:
    result = {
        "nodes": {},
        "members": [],
        "capabilities": {
            "controls": [
                {
                    "dispatcher": "eos/dispatcher/parts/control",
                    "part_port": "torso",
                    "node": "eos/hardware/torso/lift",
                    "port": "command",
                }
            ]
        },
    }
    body = "eos/primary/hardware/torso/lift"
    result["nodes"][body] = {
        "node_type": "eos.hardware.torso.normalized_axes@v0.2",
        "inputs": {
            "command": {
                "node": "eos/primary/dispatcher/parts/control",
                "output": "torso",
            }
        },
    }
    result["nodes"]["eos/primary/dispatcher/parts/control"] = {
        "node_type": "eos.dispatcher.parts.control_event@v0.2",
        "settings": {
            "parts": [
                {"port": "torso", "hardware_node": body, "hardware_input": "command"}
            ]
        },
    }
    result["members"].append(
        {
            "id": "torso",
            "node": body,
            "port": "observation",
            "type_id": "joint_channels@v0.1",
        }
    )
    for name, role in [("left", "agent"), ("right", "agent"), ("free", "spectator")]:
        path = f"eos/primary/hardware/camera/{name}"
        result["nodes"][path] = {
            "node_type": "eos.hardware.camera.device@v0.2",
            "settings": {
                "camera_width": 960,
                "camera_height": 540,
                "jpeg_quality": 65,
                "capture_frequency_hz": 12,
            },
            "observation": {"max_payload_bytes": 1024 * 1024},
        }
        result["members"].append(
            {
                "id": f"camera/{name}",
                "node": path,
                "port": "frame",
                "type_id": "image_frame@v0.2",
                "view_role": role,
            }
        )
    return result


class RobotGraphTest(unittest.TestCase):
    def test_system2_rejects_empty_model(self):
        with self.assertRaisesRegex(ValueError, "model alias"):
            compose(fragment(), system2_model=" ")

    def test_composition_emits_canonical_single_robot_graph(self):
        graph = compose(fragment(), system2_model="test")
        self.assertEqual(graph["version"], "0.2.2")
        self.assertEqual(
            graph["robot"],
            {"id": "default", "name": "Model controlled simulated robot"},
        )
        self.assertEqual(
            set(graph), {"version", "robot", "eos_instances", "nodes", "requirements"}
        )
        self.assertNotIn("robot_id", graph["eos_instances"]["primary"])

    def test_system2_composition_preserves_selected_service_and_model(self):
        other = json.loads(json.dumps(fragment()).replace("eos/primary/", "eos/other/"))
        nodes = compose(other, system2_model="local-model", model_port=1234)["nodes"]
        self.assertEqual(
            nodes["ei/cognition/model/llama"]["settings"],
            {"input_protocol": "model_input/1", "model": "local-model", "port": 1234},
        )
        self.assertNotIn("eos/primary/", json.dumps(nodes))
        self.assertEqual(
            nodes["isos/ui/text/hear_text"]["inputs"]["text"]["node"],
            "ei/bridge/output/speak",
        )
        self.assertEqual(
            nodes["ei/mission/decision/system2"]["inputs"]["result"]["output"], "result"
        )
        self.assertNotIn("answer", nodes["ei/cognition/context/environment"]["inputs"])

    def test_target_wiring_and_demo_profiles_preserve_all_dispatcher_routes(self):
        generated = compose(fragment(), system2_model="test")["nodes"]
        demo = json.loads(
            (
                Path(__file__).resolve().parents[1]
                / "config/graph-pool/demo-mujoco.nodes.json"
            ).read_text()
        )["nodes"]
        from graphlib import TopologicalSorter

        context = "ei/cognition/context/environment"
        model = "ei/cognition/model/llama"
        parser = "ei/bridge/command/parse"
        mission = "ei/mission/decision/system2"
        self.assertEqual(
            set(demo[context]["inputs"]), {"snapshot", "image", "hear_text"}
        )
        for nodes in (demo, generated):
            dependencies = {
                path: {link["node"] for link in node.get("inputs", {}).values()}
                for path, node in nodes.items()
            }
            self.assertEqual(
                set(TopologicalSorter(dependencies).static_order()), set(nodes)
            )
            self.assertEqual(
                {p for p, sources in dependencies.items() if context in sources},
                {model},
            )
            self.assertEqual(
                {
                    p
                    for p, n in nodes.items()
                    if {"node": model, "output": "result"}
                    in n.get("inputs", {}).values()
                },
                {mission, parser},
            )
            self.assertEqual(dependencies["ei/mission/decision/history"], {mission})
            self.assertEqual(dependencies["ei/bridge/output/speak"], {parser})
            self.assertEqual(
                dependencies["eos/primary/interface/ingress/command"],
                {"ei/bridge/command/execute"},
            )
        snapshot = demo["eos/primary/interface/egress/status"]
        members = snapshot["resources"]
        self.assertEqual(
            set(snapshot["settings"]["warmup"]["required_members"]), set(members)
        )
        for member in members:
            self.assertRegex(member, r"^[A-Za-z][A-Za-z0-9_]*$")
        controls = snapshot["settings"]["capabilities"]["controls"]
        self.assertEqual(
            {control["motion"]["kind"] for control in controls},
            {"base_twist", "arm_relative", "torso_relative", "gripper"},
        )
        dispatcher = "eos/primary/dispatcher/parts/control"
        for control in controls:
            hardware = "eos/primary/" + control["node"].removeprefix("eos/")
            self.assertEqual(
                demo[hardware]["inputs"][control["port"]],
                {"node": dispatcher, "output": control["part_port"]},
            )
            self.assertEqual(demo[hardware]["debug_endpoints"], [control["port"]])
            self.assertEqual(
                control["prerequisites"], [control["part"].replace("-", "_")]
            )
            self.assertIn(control["prerequisites"][0], members)
            if control["motion"]["kind"] != "base_twist":
                self.assertIn(
                    control["motion"]["source_member"], control["prerequisites"]
                )
                self.assertEqual(control["motion"]["step_seconds"], 0.05)
                self.assertEqual(control["motion"]["max_effort"], 0.5)

    def test_profiles_require_explicit_manifest_and_symmetric_physical_scales(self):
        control = {
            "id": "test/torso",
            "frame": "joint_local",
            "schema": {"type": "object"},
        }
        part = {
            "id": control["id"],
            "frame": control["frame"],
            "command_schema": control["schema"],
            "role": "torso",
            "can_control": True,
            "can_observe": True,
            "command_step_ms": 50,
            "unit": "normalized",
            "input_min": -1,
            "input_max": 1,
            "axes": ["lift"],
            "semantics": "one environment control step; no velocity duration integration",
            "joint_types": [2],
            "joint_names": ["lift_joint"],
            "observation_fields": ["joint_positions"],
            "mapping": "controller output_min/output_max scaling",
            "output_min": [-0.02],
            "output_max": [0.02],
        }
        source = {
            "capabilities": {"controls": [control]},
            "robot_manifest": {"parts": [part]},
        }
        before = copy.deepcopy(source)
        admitted = motion_capabilities(source)
        self.assertEqual(
            admitted["controls"][0]["motion"],
            {
                "kind": "torso_relative",
                "step_seconds": 0.05,
                "max_effort": 0.5,
                "scales": [0.02],
                "joint_names": ["lift_joint"],
            },
        )
        self.assertEqual(source, before)
        for key, value in (
            ("output_min", [-0.01]),
            ("command_step_ms", float("nan")),
            ("joint_types", [3]),
            ("command_schema", {}),
        ):
            invalid = {**part, key: value}
            self.assertIsNone(motion_profile(invalid, control))
        source.pop("robot_manifest")
        control["motion"] = {"kind": "torso_relative"}
        self.assertNotIn("motion", motion_capabilities(source)["controls"][0])

    def test_model_monitor_receives_result_from_parse_and_info_from_llama(self):
        graph = compose(fragment(), system2_model="test")
        nodes = graph["nodes"]
        transfer = nodes["ei/bridge/output/model_monitor"]
        self.assertEqual(set(transfer["inputs"]), {"result", "info"})
        for port in ("result", "info"):
            link = transfer["inputs"][port]
            self.assertEqual(link["output"], port)
            self.assertEqual(
                link["node"],
                "ei/cognition/model/llama"
                if port == "info"
                else "ei/bridge/command/parse",
            )
            self.assertEqual(
                nodes["isos/ui/model/monitor"]["inputs"][port],
                {"node": "ei/bridge/output/model_monitor", "output": port},
            )

    def test_routes_only_free_view_to_ui_and_retains_each_agent_vision_pool(self):
        source = fragment()
        before = copy.deepcopy(source)
        graph = compose(source, system2_model="test", model_camera="camera/right")
        pools = graph["eos_instances"]["primary"]["pools"]
        images = {
            name: pool for name, pool in pools.items() if pool["kind"] == "vision"
        }
        self.assertEqual(
            {
                graph["nodes"][pool["source_node"]]["inputs"]["data"]["node"].rsplit(
                    "/", 1
                )[-1]
                for pool in images.values()
            },
            {"left", "right"},
        )
        image = graph["nodes"]["eos/primary/interface/egress/model_image"]
        selected = pools[image["resources"]["data"]["pool"]]
        writer = graph["nodes"][selected["source_node"]]
        self.assertTrue(writer["inputs"]["data"]["node"].endswith("/right"))
        flows = [
            node
            for node in graph["nodes"].values()
            if node["node_type"] == "eos.interface.egress.standard_vision_flow@v0.2"
        ]
        self.assertIn("eos/primary/interface/egress/camera_0", graph["nodes"])
        self.assertIn("isos/ui/monitor/camera_0", graph["nodes"])
        self.assertEqual(len(flows), 1)
        self.assertTrue(flows[0]["inputs"]["frame"]["node"].endswith("/free"))
        self.assertEqual(
            len(
                [
                    node
                    for node in graph["nodes"].values()
                    if node["node_type"] == "isos.ui.monitor.camera@v0.2"
                ]
            ),
            1,
        )
        self.assertEqual(source, before)

    def test_committed_demo_selects_standard_vision_flow(self):
        nodes = json.loads(
            (
                Path(__file__).resolve().parents[1]
                / "config/graph-pool/demo-mujoco.nodes.json"
            ).read_text()
        )["nodes"]
        transfer = "eos/primary/interface/egress/camera_0"
        monitor = nodes["isos/ui/monitor/camera_0"]
        self.assertEqual(
            nodes[transfer]["node_type"], "eos.interface.egress.standard_vision_flow@v0.2"
        )
        self.assertEqual(monitor["node_type"], "isos.ui.monitor.camera@v0.2")
        self.assertEqual(
            monitor["inputs"]["frame"], {"node": transfer, "output": "frame"}
        )
        self.assertFalse(
            any(
                node["node_type"]
                in {
                    "eos.interface.egress.vision_flow@v0.2",
                    "isos.ui.vision.monitor@v0.2",
                }
                for node in nodes.values()
            )
        )

    def test_free_camera_control_has_explicit_source_carrier_and_camera_edges(self):
        generated = compose(fragment(), system2_model="test")["nodes"]
        demo = json.loads(
            (
                Path(__file__).resolve().parents[1]
                / "config/graph-pool/demo-mujoco.nodes.json"
            ).read_text()
        )["nodes"]
        for nodes, source, ingress in (
            (
                generated,
                "isos/ui/control/camera_0",
                "eos/primary/interface/ingress/camera_0",
            ),
            (
                demo,
                "isos/ui/control/free_camera",
                "eos/primary/interface/ingress/free_camera",
            ),
        ):
            self.assertEqual(nodes[source]["node_type"], "isos.ui.control.camera@v0.2")
            self.assertEqual(
                nodes[ingress]["node_type"], "eos.interface.ingress.camera_control@v0.2"
            )
            self.assertEqual(
                nodes[ingress]["inputs"]["control"],
                {"node": source, "output": "control"},
            )
            self.assertEqual(
                nodes["eos/primary/hardware/camera/free"]["inputs"]["control"],
                {"node": ingress, "output": "control"},
            )
        for name in ("left", "right"):
            self.assertNotIn(
                "control",
                generated[f"eos/primary/hardware/camera/{name}"].get("inputs", {}),
            )

    def test_each_pool_uses_existing_exact_type_ingest_without_changing_limits(self):
        graph = compose(fragment(), system2_model="test")
        pools = graph["eos_instances"]["primary"]["pools"]
        for name, pool in pools.items():
            self.assertEqual(pool["source_node"], f"eos/primary/pool/ingest/{name}")
            self.assertEqual(pool["source_port"], "data")
            writer = graph["nodes"][pool["source_node"]]
            self.assertEqual(writer["node_type"], "eos.pool.ingest.writer@v0.2")
            self.assertEqual(
                writer["inputs"]["data"]["output"],
                "observation" if pool["kind"] == "status" else "frame",
            )
            self.assertNotIn("settings", writer)
        before = copy.deepcopy(graph)
        add_pool_ingest(graph)
        self.assertEqual(graph, before)

    def test_preserves_operator_settings_and_sizes_pools_from_admitted_node_bound(self):
        source = fragment()
        graph = compose(source, system2_model="test")
        for path, node in source["nodes"].items():
            if "/camera/" in path:
                self.assertEqual(graph["nodes"][path]["settings"], node["settings"])
        pool = graph["eos_instances"]["primary"]["pools"]["agent_image_0"]
        self.assertEqual(pool["max_sample_bytes"], 1024 * 1024)
        self.assertEqual(pool["capacity_bytes"], 2 * 1024 * 1024)
        self.assertNotIn("pool_budget_bytes", graph["eos_instances"]["primary"])
        self.assertEqual(
            graph["nodes"]["ei/cognition/model/llama"]["settings"],
            {"model": "test", "input_protocol": "model_input/1"},
        )
        overrides = compose(
            source,
            system2_model="test",
            model_port=18011,
            pool_budget_bytes=2 * 1024**3,
        )
        self.assertEqual(
            overrides["nodes"]["ei/cognition/model/llama"]["settings"],
            {"model": "test", "input_protocol": "model_input/1", "port": 18011},
        )
        self.assertEqual(
            overrides["eos_instances"]["primary"]["pool_budget_bytes"], 2 * 1024**3
        )

    def test_explicit_inference_bridge_and_admission_use_authored_edges(self):
        graph = compose(fragment(), system2_model="test")
        nodes = graph["nodes"]
        context = "ei/cognition/context/environment"
        llama = "ei/cognition/model/llama"
        bridge = "ei/bridge/command/execute"
        ingress = "eos/primary/interface/ingress/command"
        dispatcher = "eos/primary/dispatcher/parts/control"
        self.assertEqual(
            nodes[llama]["inputs"]["request"], {"node": context, "output": "request"}
        )
        self.assertEqual(
            nodes[bridge]["inputs"]["result"],
            {"node": "ei/bridge/command/parse", "output": "decision"},
        )
        self.assertEqual(
            nodes[ingress]["inputs"]["command"], {"node": bridge, "output": "command"}
        )
        self.assertEqual(
            nodes[dispatcher]["inputs"]["request"],
            {"node": ingress, "output": "command"},
        )
        self.assertEqual(
            nodes[context]["inputs"]["snapshot"],
            {"node": "ei/cognition/context/observations", "output": "snapshot"},
        )
        self.assertEqual(
            nodes["eos/primary/hardware/torso/lift"]["inputs"]["command"],
            {"node": dispatcher, "output": "torso"},
        )
        source = fragment()
        source["capabilities"]["controls"] = []
        with self.assertRaisesRegex(ValueError, "one discovered Dispatcher"):
            compose(source, system2_model="test")

    def test_rejects_absent_or_wrong_discovered_dispatcher(self):
        source = fragment()
        source["nodes"].pop("eos/primary/dispatcher/parts/control")
        with self.assertRaisesRegex(ValueError, "Dispatcher must exist"):
            compose(source, system2_model="test")
        source = fragment()
        source["nodes"]["eos/primary/dispatcher/parts/control"]["node_type"] = (
            "eos.pool.ingest.writer@v0.2"
        )
        with self.assertRaisesRegex(ValueError, "Dispatcher must exist"):
            compose(source, system2_model="test")

    def test_rejects_ambiguous_camera_roles_and_never_falls_back_to_wrong_view(self):
        source = fragment()
        with self.assertRaisesRegex(ValueError, "agent camera"):
            compose(source, system2_model="test", model_camera="camera/free")
        with self.assertRaisesRegex(ValueError, "agent camera"):
            compose(source, system2_model="test", model_camera="missing")
        source["members"][-1].pop("view_role")
        with self.assertRaisesRegex(ValueError, "view_role"):
            compose(source, system2_model="test")
        source = fragment()
        source["members"] = [
            member
            for member in source["members"]
            if member.get("view_role") != "spectator"
        ]
        with self.assertRaisesRegex(ValueError, "free spectator"):
            compose(source, system2_model="test")
        source = fragment()
        source["nodes"]["eos/primary/hardware/camera/left"]["observation"][
            "max_payload_bytes"
        ] = 0
        with self.assertRaisesRegex(ValueError, "payload bound"):
            compose(source, system2_model="test")


if __name__ == "__main__":
    unittest.main()
