<a id="ei-模型推理运行时"></a>

# 模型客户端与推理生命周期

[English][doc:design.ei.cognition.model:en] · [节点契约][doc:nodes.ei.cognition.model]

已实现的 HTTP 推理节点是 Cognition/model 下的基础能力。System 为选定运行注册、校验和构造节点；外部 llama.cpp 服务拥有模型权重。现有规划器 provider 绑定保持独立，共享模型管理器工厂仍明确不可用。

`node/cognition/model/infer.py` 声明图节点，`infer_types.py` 拥有设置，`model.py` 拥有组内共享的请求、控制与结果值，`node/cognition/model/infer_runtime.py` 拥有准入、保留结果和受监督工作线程生命周期，`node/cognition/model/infer_client.py` 拥有同步 llama.cpp 请求与响应协议，`core/cognition/model/client.py` 保留可复用异步 `VLMClient`，`lib/http.py` 拥有有界 HTTP I/O。System setup 发布可执行结构与设置，owner 工厂将快照接入带运行身份校验的 node-input 交换。推理节点与规划器异步 `VLMClient` 现在共享有界 HTTP 基础，取消会中断并等待本地线程退出。传输接口见[基础库 SDK][doc:sdk.ei.library.foundation]，描述符发现与延迟构造见[内置 SDK][doc:sdk.ei.authoring.compiled-definitions]。

准入在 HTTP 前校验完整请求，对规范 JSON 求摘要以检测保留 ID 冲突，保留结果记录并启动一个线程。线程存活时，另一个新请求以 busy 拒绝，没有等待队列。线程只在锁内更新保留结果，不进入 owner 图路由；request、poll、cancel 在 owner 线程复制和发布快照。因此单线程 owner 保持响应，也不会由后台线程向已停止图发布结果。不宣称自动结果推送或规划器路由。

连接只使用 IP 字面量，最多等待 `connect_timeout_seconds`。单调时钟控制整个请求截止时间，watchdog 通过关闭 socket 的读写中断请求。即使 HTTP 的 connection-close 处理把 socket 交给响应读取器，节点仍保留该引用。Stop 使用相同中断路径，并在确认本地静默前等待线程退出。取消不能强制外部服务停止 GPU 计算。最先发生的取消或超时原因生效，迟到成功响应不能覆盖它。

节点设置提供请求、图像、HTTP 响应及结果的字节预算、连接／请求／Stop 超时和保留配置。默认值与协议上限由节点契约定义。默认最多保留十六条结果，其签名只在保留期间提供重复与冲突检查。未知 ID 拒绝。没有持久日志、推理重放或模型侧操作恢复。错误只包含有界代码，不回显服务端正文、端点路径、提示词或提供方推理内容。

响应必须报告配置的精确别名及受支持的结束原因。只有后端最终内容作为答案返回，token 截断即使有部分文本仍为 incomplete。请求模板思考开关不等于实现规划器、评估器或证明通用推理能力。共享计算调度、角色仲裁和模型加载／卸载仍属计划能力。

开发命令与证据见[贡献指南][doc:contributing.verify-the-changed-boundary]。回放使用真实私有 owner socket 与健康工作进程，只连接显式选择的外部 HTTP 服务，覆盖文本、图像、重复读取、运行隔离、取消与 Stop。单元和桩测试额外覆盖畸形输入、服务失败、溢出、截止时间及本地静默。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [上下文、推理与任务执行][doc:design.ei]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core/ei</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [外部服务发现与观测准入](bridge_cn.md)
  - [上下文与提示词组装](context_cn.md)
  - [决策：从 Mission 语义到原语执行](decision_cn.md)
  - [EI 库接口](library_cn.md)
  - [记忆与召回](memory_cn.md)
  - [任务调度与生命周期](mission-queue_cn.md)
  - [Python 节点发现与本地路由](node-host_cn.md)
  - [EI 节点编写与发现](node-sdk_cn.md)
  - [任务运行时的监督与恢复](supervision_cn.md)
  - [EI worker 与宿主接口](worker_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.ei]: <../ei_cn.md>
[doc:design.ei.cognition.model:en]: <../../../../docs/specs/core/ei/inference.md>
[doc:nodes.ei.cognition.model]: <../../node/ei/cognition/model_cn.md>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.ei.authoring.compiled-definitions]: <node-sdk_cn.md#doc-sdk-ei-authoring-compiled-definitions>
[doc:sdk.ei.library.foundation]: <library_cn.md#doc-sdk-ei-library-foundation>
<!-- doc-links:end -->
