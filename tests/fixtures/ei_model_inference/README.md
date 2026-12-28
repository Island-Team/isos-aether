# EI HTTP inference replay

[中文][doc:tests.fixtures.ei-model-inference:zh] | [Contributing][doc:contributing] > EI HTTP inference replay

Use a running OpenAI-compatible service to exercise the local SDK node’s text and image inputs. Omit `--model` for a single loaded model. The replay checks an arithmetic answer and a nonempty image description and saves terminal results and Stop status to `graph-live.json`.

```sh
ei/.venv/bin/python tests/fixtures/ei_model_inference/graph_replay.py \
  --base-url http://127.0.0.1:18011/v1 --model qwen3.5-4b \
  --output-dir data/test/ei-model-infer/qwen-c2
```

The `ei.cognition.model.anthropic@v0.2` node is a reserved placeholder. It accepts the shared C2 inputs but returns `backend_unavailable` without reading credentials or making a network request. It is not included in the live replay options.

<!-- doc-links:start -->
[doc:contributing]: <../../../docs/contributing.mdx>
[doc:tests.fixtures.ei-model-inference:zh]: <README_cn.md>
<!-- doc-links:end -->
