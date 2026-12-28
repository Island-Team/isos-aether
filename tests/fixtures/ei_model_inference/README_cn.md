# EI HTTP 推理回放

[English][doc:tests.fixtures.ei-model-inference:en] | [贡献指南][doc:contributing] > EI HTTP 推理回放

使用已运行的 OpenAI 兼容服务验证本地 SDK 节点的文本和图像输入。若服务仅加载一个模型，可省略 `--model`。脚本检查算术答案和图像描述，将终态和停止状态写入 `graph-live.json`。

```sh
ei/.venv/bin/python tests/fixtures/ei_model_inference/graph_replay.py \
  --base-url http://127.0.0.1:18011/v1 --model qwen3.5-4b \
  --output-dir data/test/ei-model-infer/qwen-c2
```

`ei.cognition.model.anthropic@v0.2` 目前是预留占位节点。它接受通用 C2 输入，但会返回 `backend_unavailable`，不会读取凭据或发起网络请求。实时回放脚本暂不提供此选项。

<!-- doc-links:start -->
[doc:contributing]: <../../../docs_cn/contributing_cn.mdx>
[doc:tests.fixtures.ei-model-inference:en]: <README.md>
<!-- doc-links:end -->
