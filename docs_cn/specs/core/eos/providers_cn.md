<a id="eos-推理提供方"></a>

# 推理请求与取消

<a id="providers"></a>

[English][doc:design.eos.providers:en] · [EOS 核心][doc:design.eos] · [推理节点][doc:nodes.eos.inference]

EOS 提供方基础设施将图中选定的推理节点连接到配置的模型服务器，负责有界传输及连接配置。[推理节点契约][doc:nodes.eos.inference]负责请求构造、能力专用 schema 校验、解释及结果来源。提供方连接不是图节点；模型服务器变得可访问，不会自行注册新节点。

私有提供方连接设置与规范 HTTP 调用由 [SDK 配置][doc:sdk.eos.local-configuration] 定义。

## 上限、健康与 Stop

请求和响应最多 1 MiB。节点截止时间为 1–1000 ms；一个图输入在所有推理调用间共享总计 1000 ms 的推理预算。端点不可用、非成功 HTTP 状态、超时、响应过大或 JSON 无效时，调用失败并返回有界诊断。领域 schema 及语义检查由节点负责。诊断不记录原始媒体、文本、提供方响应或 token。

健康表示节点／工作进程生命周期。失败调用返回有界错误，后续样本仍可重试；本实现不宣称有独立的提供方就绪探测。Setup 通过不证明服务器健康。所有者继续掌握生命周期与 Stop；提供方工作有界，已结束运行的结果不能发布。EOS 监管其直接工作进程；远程提供方进程不在 EOS 监管范围内。

## 支持的传输及扩展边界

已实现 HTTP(S) 缓冲 JSON 推理。WebSocket／gRPC 传输、增量流式输出、自动 ArcFace 调度、厂商适配器、读取文件的 VLM 辅助接口，以及专用姿态／抓取算法尚未实现。保留的 `contract/proto/external/models/model_provider.proto` 是未来适配契约，不表示可执行服务。能力 schema 仍位于 `contract/schemas/models/`；所属节点页面链接实际使用的 schema。

新增传输须位于相同的有界提供方接口之后，并在声明可用前验证取消、响应上限和失败行为。新增算法须提供节点定义及工厂、类型化图端口及 schema 测试；不要把算法分发或数据变换放进此传输模块。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [硬件资源与命令准入][doc:design.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core/eos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [EOS 硬件适配器](adapters_cn.md)
  - [命令准入与分派](dispatcher_cn.md)
  - [网关传输与请求隔离](gateway_cn.md)
  - [硬件工作进程的就绪与关闭](hardware-runtime_cn.md)
  - [硬件适配器选择与采样](hardware_cn.md)
  - [EOS 直接调用节点库](library_cn.md)
  - [硬件节点发现与构造](node-host_cn.md)
  - [EOS 节点与技能 SDK](node-sdk_cn.md)
  - [EOS 池资源与导出节点](pool-sdk_cn.md)
  - [观测存储、租约与新鲜度](pools_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos]: <../eos_cn.md>
[doc:design.eos.providers:en]: <../../../../docs/specs/core/eos/providers.md>
[doc:nodes.eos.inference]: <../../node/eos/inference_cn.md>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.eos.local-configuration]: <node-sdk_cn.md#doc-sdk-eos-local-configuration>
<!-- doc-links:end -->
