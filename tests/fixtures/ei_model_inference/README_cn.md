# EI HTTP 推理回放

[English][doc:tests.fixtures.ei-model-inference:en] · [节点契约][doc:nodes.ei.cognition.model]

对已运行的 llama.cpp HTTP 服务执行回放，在命令行提供地址和端口；仅在需要精确指定运行时别名时添加可选 `--model "$LLAMA_MODEL"`，否则发现唯一已加载模型。仓库不保存具体模型身份、权重或机器配置。夹具启动临时真实 EI owner 与健康工作进程，通过 Unix socket 上带运行隔离的 HTTP 调用，并清理工作进程和 socket。不启动或停止外部模型服务。

```sh
PYTHONPATH=. ei/.venv/bin/python tests/fixtures/ei_model_inference/replay.py \
  --address "$LLAMA_ADDRESS" --port "$LLAMA_PORT" \
  --output-dir data/test/ei-model-infer/live
```

文本用例期望 `19`，动态生成的内联图像期望 `red`。两者启用思考开关并检查最终完成、保留 ID 重复读取与 owner Status 响应。另检查旧修订拒绝、显式取消和推理待处理时 Stop。证据在落盘或输出前脱敏模型身份。确定性 HTTP 桩测试拥有服务不可用、响应错误/超限、截止时间、冲突、容量和取消边界；一次实时正确回答不代表通用推理基准。

验证 C2 图节点端口时，分别对每个真实后端运行 SDK 回放。脚本启动本地 SDK 节点实例，验证 `text` 和 `image` 端口并保存终态结果。llama.cpp 用 `--provider llama`，OpenAI 兼容服务用 `--provider openai`。使用服务实际端口，有多个模型别名时添加 `--model`。

```sh
ei/.venv/bin/python tests/fixtures/ei_model_inference/graph_replay.py \
  --provider openai --port 18011 --model qwen3.5-4b \
  --output-dir data/test/ei-model-infer/qwen-c2
```

`ei.cognition.model.anthropic@v0.2` 目前是预留占位节点。它接受通用 C2 输入，但会返回 `backend_unavailable`，不会读取凭据或发起网络请求。实时回放脚本暂不提供此选项。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [贡献指南][doc:contributing]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:contributing]: <../../../docs_cn/contributing_cn.md>
[doc:nodes.ei.cognition.model]: <../../../docs_cn/specs/node/ei/cognition/model_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:tests.fixtures.ei-model-inference:en]: <README.md>
<!-- doc-links:end -->
