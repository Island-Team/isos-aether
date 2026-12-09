# EI HTTP inference replay

[中文][doc:tests.fixtures.ei-model-inference:zh] · [Node contract][doc:nodes.ei.cognition.model]

Run against an existing llama.cpp HTTP server; supply its address and port at invocation. Add optional `--model "$LLAMA_MODEL"` only to select an exact runtime alias; otherwise exactly one loaded model is discovered. No model identity, weights or machine configuration is checked in. The fixture starts a temporary real EI owner and its health worker, uses run-fenced owner HTTP over Unix sockets and cleans up its worker and socket. It does not start or stop the external model server.

```sh
PYTHONPATH=. ei/.venv/bin/python tests/fixtures/ei_model_inference/replay.py \
  --address "$LLAMA_ADDRESS" --port "$LLAMA_PORT" \
  --output-dir data/test/ei-model-infer/live
```

The text case expects `19`; the generated inline image case expects `red`. Each case uses the thinking toggle and checks final completion, retained duplicate lookup and owner Status responsiveness. The replay also checks stale revision rejection, explicit cancellation and Stop with pending inference. Output evidence redacts model identity before writing or printing. The deterministic HTTP stub tests own unavailable service, malformed/oversized replies, deadline, conflict, capacity and cancellation failure boundaries; a live answer alone is not a general reasoning benchmark.

For the graph-facing C2 ports, run the separate SDK replay against each real backend. It uses a local SDK node instance, exercises `text` and `image`, and saves terminal results. Select `--provider llama` for llama.cpp or `--provider openai` for an OpenAI-compatible server. Use the server's actual port and add `--model` when alias discovery is ambiguous.

```sh
ei/.venv/bin/python tests/fixtures/ei_model_inference/graph_replay.py \
  --provider openai --port 18011 --model qwen3.5-4b \
  --output-dir data/test/ei-model-infer/qwen-c2
```

The `ei.cognition.model.anthropic@v0.2` node is a reserved placeholder. It accepts the shared C2 inputs but returns `backend_unavailable` without reading credentials or making a network request. It is not included in the live replay options.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Contributing][doc:contributing]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:contributing]: <../../../docs/contributing.md>
[doc:nodes.ei.cognition.model]: <../../../docs/specs/node/ei/cognition/model.md>
[doc:project]: <../../../README.md>
[doc:tests.fixtures.ei-model-inference:zh]: <README_cn.md>
<!-- doc-links:end -->
