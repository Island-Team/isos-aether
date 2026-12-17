# 模型

[English][doc:node.isos-ui.model:en] | [IsOS UI 节点][doc:node.isos-ui] | [Monitor 实现](../../../../../crates/isos-builtin-nodes/ui/model/monitor.rs)

<a id="isos-模型监视器"></a>

只读 Workbench 节点 `isos.ui.model.monitor@v0.2` 在 `isos/ui/model/<id>` 显示保留的 EI 推理结果和指标。设置 `view: context` 时，该实例使用单独的窗口展示请求预览。MuJoCo 演示将**模型状态**和**模型请求上下文**连接到同一个转接节点。

## 端口

将两个输入连接到同一个 [`ei.system.transfer.model_monitor@v0.2`][doc:node.ei-system.transfer] 实例的对应输出。转接节点通过已准入的进程内 `model_result@v0.2` 事件路由，从同一个 EI 节点接收对应的 `result` 和 `info` 输出。两个监控输入均通过 `unix_socket` 投递事件，分别使用路由协议 `ei/model-result-to-isos/1` 和 `ei/model-info-to-isos/1`。Workbench 读取当前运行保留的数据。

在图画布的**窗口控制**中启用**模型请求上下文**。如果图中仅有普通监视节点，请在**模型状态**内展开上下文。该区显示是否有活动运行，并在请求可用时展示推理节点捕获的有序消息。Workbench 以 Markdown 渲染文本，并标记已附加的图像，无需加载图像字节。预览有大小上限，截断时会提示。预览不含服务凭据和设置。仅当推理节点仍保留当前运行中的该请求时，才能读取上下文。

**`result`**，输入，必需连接，`model_result@v0.2`\
显示推理快照及可用的生成文本。

**`info`**，输入，必需连接，`model_result@v0.2`\
显示状态和可用指标，其中不含生成文本。

## 类型

通过请求 ID、运行 ID 和修订关联两个值。EI 用单调时钟测量耗时，单位为毫秒。缺失的指标保持省略。示例以 protobuf 文本记法展示字段。共享数据类型定义 JSON v1 编码。[模型推理值][doc:types.cognition]

**`result`**，EI 类型 `model_result@v0.2`

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
status: "completed"
model: "local-model"
text: "Ready."
finish_reason: "stop"
```

**`info`**，EI 类型 `model_result@v0.2`

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
status: "completed"
model: "local-model"
finish_reason: "stop"
elapsed_ms: 42
```

## 限制与安全

部署 Stop 确认后，该次运行的后续读取与发布被阻断。服务端负责活动运行的读取准入。

**`result`**。投递需要已注册的结果路由。独立编码的快照须满足数据类型字节上限。

**`info`**。投递需要已注册的信息路由，并独立受同一数据类型字节上限约束。

节点无设置，按事件更新。

## 链接与验证

对照实现中的端口契约和服务端的活动运行投影及读取准入。[IsOS 服务端契约][doc:interfaces.server.isos]

在 `demo-mujoco` 中，llama 节点的两个输出均直连转发节点，`speech` 还连接 EOS Speak 以发布对话文本。[Speak][doc:node.ei-bridge.output]

<!-- doc-links:start -->
[doc:interfaces.server.isos]: <../../../../api/server/isos_cn.md>
[doc:node.ei-bridge.output]: <../../eos/hardware/speech_cn.md>
[doc:node.ei-system.transfer]: <../../ei/system/transfer_cn.md>
[doc:node.isos-ui]: <../ui_cn.md>
[doc:node.isos-ui.model:en]: <../../../../../docs/specs/node/isos/ui/model.md>
[doc:types.cognition]: <../../../../api/type/cognition_cn.md>
<!-- doc-links:end -->
