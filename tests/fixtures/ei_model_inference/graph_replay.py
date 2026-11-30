"""Check SDK graph-node ports against an already running model service."""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import queue
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT))

from ei.lib.node import NodeContext, Runtime, compile_node
from ei.node.cognition.model.llama import LlamaInference
from ei.node.cognition.model.openai import OpenAIInference

SOURCE = "ei/cognition/context/fixture"


def main() -> None:
  parser = argparse.ArgumentParser(description=__doc__)
  providers = {
    "llama": LlamaInference,
    "openai": OpenAIInference,
  }
  parser.add_argument("--provider", choices=providers, required=True)
  parser.add_argument("--address", default=None)
  parser.add_argument("--port", type=int)
  parser.add_argument("--model")
  parser.add_argument("--scheme", choices=("http", "https"))
  parser.add_argument("--api-key-env")
  parser.add_argument("--output-dir", type=Path, required=True)
  args = parser.parse_args()
  if args.port is None:
    parser.error("--port is required for llama and openai")
  cls = providers[args.provider]
  spec = compile_node(cls)
  instance = {
    "node_type": spec.id,
    "settings": {
      **{
        key: value
        for key, value in (
          ("address", args.address),
          ("port", args.port),
          ("model", args.model),
          ("scheme", args.scheme),
          ("api_key_env", args.api_key_env),
        )
        if value is not None
      },
      "input_protocol": "model_input/1",
    },
    "inputs": {"image": {"node": SOURCE, "output": "image"}},
  }
  revision = hashlib.sha256(json.dumps(instance, sort_keys=True).encode()).hexdigest()
  run_id = "graph-inference-replay"
  events: queue.Queue = queue.Queue(maxsize=32)
  raw = (ROOT / "ei/tests/fixtures/media/camera-1280x720.jpg").read_bytes()
  sample = {
    "source_time_ns": 1,
    "clock": "simulation",
    "sequence": 1,
    "frame_id": "test",
  }
  frame = {
    "data": base64.b64encode(raw).decode(),
    "encoding": "jpeg",
    "width_px": 1280,
    "height_px": 720,
    "sample": sample,
  }
  ref = {
    **sample,
    "source_node": SOURCE,
    "data_sha256": hashlib.sha256(raw).hexdigest(),
  }
  results = {}
  runtime = Runtime(
    cls, spec, NodeContext(instance, run_id, revision), events.put_nowait
  ).start()
  try:
    for sequence, (key, prompt, image_ref) in enumerate(
      (
        ("arithmetic", "What is 17 plus 8 minus 6? Reply with only the number.", None),
        ("image", "Describe this image briefly. Reply with a few words.", ref),
      ),
      1,
    ):
      if image_ref is not None:
        runtime.input({"port": "image", "payload": frame})
      runtime.input(
        {
          "port": "text",
          "payload": {
            "message_id": key,
            "source_time": "2026-11-23T00:00:00Z",
            "source_id": SOURCE,
            "sequence": sequence,
            "text": json.dumps(
              {
                "protocol": "model_input/1",
                "request_id": key,
                "image_ref": image_ref,
                "messages": [{"role": "user", "content": prompt}],
              }
            ),
          },
        }
      )
      deadline = time.monotonic() + 65
      while True:
        item = events.get(timeout=max(0, deadline - time.monotonic()))
        payload = item["payload"]
        if item["port"] == "result":
          assert (payload["request_id"], payload["run_id"], payload["revision"]) == (
            key,
            run_id,
            revision,
          )
          if payload["status"] != "running":
            assert payload["status"] == "completed", {
              "case": key,
              **{
                field: payload.get(field)
                for field in ("status", "error_code", "http_status", "finish_reason")
              },
            }
            results[key] = {**payload, "model": "<configured-model>"}
        if item["port"] == "text":
          assert key in results and payload["message_id"] == key
          assert payload["text"] == results[key]["text"]
          assert payload["text"].strip()
          if key == "arithmetic":
            assert "19" in payload["text"], payload["text"]
          break
  finally:
    runtime.stop()
  args.output_dir.mkdir(parents=True, exist_ok=True)
  evidence = {"node_type": spec.id, "cases": results, "stopped": not runtime.ready()}
  report = json.dumps(evidence, ensure_ascii=False, indent=2)
  (args.output_dir / "graph-live.json").write_text(report + "\n")
  print(report)


if __name__ == "__main__":
  main()
