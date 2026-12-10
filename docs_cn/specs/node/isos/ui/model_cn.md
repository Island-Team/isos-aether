# 模型监控节点

<a id="isos-模型监视器"></a>

[English][doc:nodes.isos.ui.monitor:en]

`isos.ui.model.monitor@v0.2` 是位于 `isos/ui/model/<id>` 的 IsOS 只读监视节点。两个必需输入 `result` 和 `info` 均通过 Unix socket 事件传递 `model_result@v0.2`。两者必须连接同一个 `ei.bridge.output.model_monitor@v0.2` 转发节点的同名输出；转发节点必须连接同一个 `ei.cognition.model.infer@v0.2` 或 `ei.cognition.model.llama@v0.2` 实例的同名输出。监视器不授予推理请求或执行器权限。

例如，可将 llama 节点的 `result` 和 `info` 接至 `ei/bridge/output/model_monitor`，再将这两个同名端口接至 `isos/ui/model/monitor`。

result 包含推理快照和生成文本。info 包含相同的请求与运行标识，以及可用的状态、模型、完成原因、令牌统计、耗时毫秒、错误码和 HTTP 状态，不包含生成文本。缺失指标保持缺失；耗时采用 EI 单调时钟。通过请求 ID、运行 ID 和 revision 关联两部分。

活动运行的投影与读取准入见[IsOS 服务端契约][doc:interfaces.server.isos]。Stop 封锁后续读取与发布。



<!-- doc-links:start -->
[doc:interfaces.server.isos]: <../../../../api/server/isos_cn.md>
[doc:nodes.isos.ui.monitor:en]: <../../../../../docs/specs/node/isos/ui/monitor.md>
<!-- doc-links:end -->
