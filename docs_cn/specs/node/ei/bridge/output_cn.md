# EI Bridge 输出

[English][doc:node.ei-bridge.output:en] | [接收与转发 EI 观测和事件][doc:nodes.ei.bridge] > EI Bridge 输出

**节点声明** [`forwarder`](../../../../../ei/node/bridge/output/forwarder.py)、[`model_monitor`](../../../../../ei/node/bridge/output/model_monitor.py)

Bridge 输出节点面向两个目的地。转发器将已准入的激活送往 EOS，模型监控输出为 IsOS 监控器保留模型数据。

<a id="bridge_output_cn"></a><a id="bridge_output_cn--cognition--intent"></a><a id="bridge--output"></a><a id="bridge_output_cn--forwarder"></a><a id="forwarder"></a><a id="bridge_output_cn--eibridgeoutputforwarderv02"></a><a id="eibridgeoutputforwarderv02"></a>

## ei.bridge.output.forwarder@v0.2

通过 EI 所有者内置的 Python `ForwarderStage` 转发激活事件。

**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `activation` | `button_activation@v0.2` | `in_process` / `event` | 必需; `one` |
| 输出 | `activation` | `button_activation@v0.2` | `unix_socket` / `event` | 可选; `one` |

输出使用 `{owner:ei,id:activation-to-eos,version:1}`，直接连接 EOS 入口。所有者在传输前检查选定运行、修订、工作进程存活、路径及 EOS 端点；Stop 关闭激活准入。

<a id="eibridgeoutputmodel_monitorv02"></a>

## ei.bridge.output.model_monitor@v0.2

此显式只读转发节点的必需 `result`、`info` 输入连接同一个 EI infer 节点的同名输出。两者采用 `model_result@v0.2` 进程内事件，并发布同名 Unix socket 事件输出，契约分别为 `ei/model-result-to-isos/1`、`ei/model-info-to-isos/1`。目标为 `isos.ui.model.monitor@v0.2`。每个端口在规范载荷字节上限内保留一个最新值；节点不提交或轮询推理。IsOS 通过运行标识隔离的 owner 操作读取保留值。Stop 关闭该操作和 SDK 发布。参见[监视器契约][doc:nodes.isos.ui.monitor]。

## 配置参考

**`ei.bridge.output.forwarder@v0.2`**

<!-- ei-node:ei.bridge.output.forwarder@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.bridge.output.forwarder@v0.2:settings:end -->

**`ei.bridge.output.model_monitor@v0.2`**

<!-- ei-node:ei.bridge.output.model_monitor@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.bridge.output.model_monitor@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:node.ei-bridge.output:en]: <../../../../../docs/specs/node/ei/bridge/output.md>
[doc:nodes.ei.bridge]: <../bridge_cn.md>
[doc:nodes.isos.ui.monitor]: <../../isos/ui/monitor_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
