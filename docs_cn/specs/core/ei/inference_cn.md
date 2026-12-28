<a id="ei-模型推理运行时"></a>

# 模型客户端与推理生命周期

[English][doc:design.ei.cognition.model:en] | [上下文、推理与任务执行][doc:design.ei] > 模型客户端与推理生命周期

Cognition 的 HTTP 推理节点调用外部 OpenAI-compatible 服务。System 注册并验证节点，再为一次已准入的运行构建节点实例。外部服务选择并持有模型权重。规划器保留独立的提供方绑定，共享模型管理器工厂仍不可用。

**运行范围。** 本页描述可复用领域机制。当前图 owner 及其显式节点组合见[运行时监督][doc:design.ei.runtime.runtime]；已退役的独立 Agent 不再自动启动这些服务。

`node/cognition/model/openai.py` 声明图节点及其提供方设置。各提供方的声明复用 `graph.py` 中的图端口，以及 `graph_runtime.py` 和 `graph_input.py` 中的图适配逻辑。`model.py` 拥有组内共享的请求、控制与结果值，`node/cognition/model/infer/runtime.py` 拥有准入、保留结果和受监督工作线程生命周期，`node/cognition/model/infer/client.py` 拥有同步 OpenAI-compatible 请求与响应协议，`core/cognition/model/client.py` 保留可复用异步 `VLMClient`，`lib/http.py` 拥有有界 HTTP I/O。System setup 发布可执行结构与设置，owner 工厂将快照接入带运行身份校验的 node-input 交换。推理节点与规划器异步 `VLMClient` 现在共享有界 HTTP 基础，取消会中断并等待本地线程退出。传输接口见[基础库 SDK][doc:sdk.ei.library.foundation]，描述符发现与延迟构造见[内置 SDK][doc:sdk.ei.authoring.compiled-definitions]。

图适配器在 HTTP 前检查文本和图像绑定。工作线程一次只执行一个请求，繁忙时适配器只保留最新的等待观测。完成任务读取已保留的状态，发布匹配的终态结果及元数据。

启用的整个调用期限使用单调时钟。监控线程通过关闭套接字中断本地 HTTP。Stop 中断并等待本地线程退出，但无法强制服务停止远端计算。迟到的回复不能覆盖取消或超时状态。

上下文长度由服务提供方校验。[模型节点][doc:nodes.ei.cognition.model]负责响应上限、请求准入、超时及取消。错误只含有界代码，不回显服务端正文、端点路径、提示词或提供方推理内容。

节点只将最终回答内容发布为文本。即使已有部分文本，达到 token 上限也会产生未完成结果。

开发命令与证据见[贡献指南][doc:contributing.verify-the-changed-boundary]。

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.ei]: <../ei_cn.md>
[doc:design.ei.cognition.model:en]: <../../../../docs/specs/core/ei/inference.md>
[doc:design.ei.runtime.runtime]: <supervision_cn.md>
[doc:nodes.ei.cognition.model]: <../../node/ei/cognition/model_cn.md>
[doc:sdk.ei.authoring.compiled-definitions]: <node-sdk_cn.md#doc-sdk-ei-authoring-compiled-definitions>
[doc:sdk.ei.library.foundation]: <library_cn.md#doc-sdk-ei-library-foundation>
<!-- doc-links:end -->
