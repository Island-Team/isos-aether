# 模型监控节点

[English][doc:node.isos-ui.model:en] | [IsOS UI 节点][doc:node.isos-ui] > 模型监控节点

**节点声明** [`monitor`](../../../../../crates/isos-builtin-nodes/ui/model/monitor.rs)

<a id="isos-模型监视器"></a>

只读节点 `isos.ui.model.monitor@v0.2` 在 `isos/ui/model/<id>` 显示保留的模型输出。必选的 `result` 和 `info` 输入以 Unix 套接字事件承载 `model_result@v0.2`。将两个输入连接到同一个 `ei.system.transfer.model_monitor@v0.2` 转发节点的对应输出。转发节点从同一个 `ei.cognition.model.infer@v0.2` 或 `ei.cognition.model.llama@v0.2` 实例接收对应输出。监控节点仅授予读取权限。 该节点无设置，按事件更新，无周期采样。

在 `demo-mujoco` 中，llama 节点将 `info` 直接发送到转发节点，`result` 则通过 [Speak][doc:node.ei-bridge.output] 发送。Speak 原样转发完整结果，并单独发布对话文本。没有对话的图可以将模型的两个输出直接连接到转发节点。

result 包含推理快照和生成文本。info 包含相同的请求与运行标识，以及可用的状态、模型、完成原因、令牌统计、耗时毫秒、错误码和 HTTP 状态，不包含生成文本。缺失指标保持缺失；耗时采用 EI 单调时钟。通过请求 ID、运行 ID 和 revision 关联两部分。

此节点不声明设置。两个输入分别受已注册的 `model_result@v0.2` 载荷限制。

活动运行的投影与读取准入见[IsOS 服务端契约][doc:interfaces.server.isos]。Stop 封锁后续读取与发布。

<!-- doc-links:start -->
[doc:interfaces.server.isos]: <../../../../api/server/isos_cn.md>
[doc:node.ei-bridge.output]: <../../ei/cognition/output_cn.md>
[doc:node.isos-ui]: <../ui_cn.md>
[doc:node.isos-ui.model:en]: <../../../../../docs/specs/node/isos/ui/model.md>
<!-- doc-links:end -->
