# 转接

[English][doc:node.ei-system.transfer:en] | [EI 输入输出][doc:nodes.ei.bridge] | [`model_monitor`](../../../../../ei/node/system/transfer/model_monitor.py)

EI 转接节点在所有者之间传递操作员激活事件与推理信息。[Trigger][doc:node.ei-bridge.input] 将按钮事件发送给 EOS 演示技能。内置节点 `ei.system.transfer.model_monitor@v0.2` 为 Workbench 保留 EI 模型的推理结果及请求信息。

## 端口

将两个进程内输入连到同一个模型。转接节点通过 `ei/model-result-to-isos/1` 与 `ei/model-info-to-isos/1` 投递 Unix 套接字事件。若记录缺失，或请求 ID、运行 ID、修订或状态不同，则读取返回空快照。

**`result`**（`model_monitor`），输入，必需连接，`model_result@v0.2`\
接收完整的模型结果。

**`info`**（`model_monitor`），输入，必需连接，`model_result@v0.2`\
接收对应的推理状态和可用指标。

**`result`**（`model_monitor`），输出，可选连接，`model_result@v0.2`\
发布最新结果至 IsOS 模型监视节点。

**`info`**（`model_monitor`），输出，可选连接，`model_result@v0.2`\
发布最新推理信息至 IsOS 模型监视节点。

## 类型

链接中的契约定义 JSON 序列化。示例用 protobuf 文本记法展示对应字段。

**`result`**（`model_monitor`），`model_result@v0.2`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
text: "Ready."
finish_reason: "stop"
```

**`info`**（`model_monitor`），`model_result@v0.2`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
finish_reason: "stop"
```

**`result`**（`model_monitor`），`model_result@v0.2`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
text: "Ready."
finish_reason: "stop"
```

**`info`**（`model_monitor`），`model_result@v0.2`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
finish_reason: "stop"
```

## 限制与安全

Stop 封锁本次运行的读取与事件投递。

**`model_monitor` 的 `result`、`info` 输入**。两个输入均使用标准模型结果载荷和对应的编码字节上限。转发节点每个端口仅保留最新的一条载荷。

**`model_monitor` 的 `result`、`info` 输出**。读取仅投影当前运行。

### 设置

**`ei.system.transfer.model_monitor@v0.2`**

<!-- ei-node:ei.system.transfer.model_monitor@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.system.transfer.model_monitor@v0.2:settings:end -->

## 链接与验证

对照实现核对快照关联字段，并核对工作台接收端。[IsOS 模型][doc:node.isos-ui.model]

## Mission 上下文 Pin

`ei.system.transfer.pin@v0.2` 将当前 `mission_event@v0.1` 记录转发给 [Memory][doc:node.ei-mission.memory]。将 Environment、Plan 和 Execute 的 `current` 输出连接到 Pin 的进程内 `current` 输入。Pin 从 `current` 输出原样发布每条记录。持久历史由 Memory 维护。Workbench 使用其[穿越引脚][doc:node.isos-system.transfer]显示跨平面连接。Stop 关闭 Pin 的转发路径。

**`ei.system.transfer.pin@v0.2`**

<!-- ei-node:ei.system.transfer.pin@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.system.transfer.pin@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:node.ei-bridge.input]: <transfer/trigger_cn.md>
[doc:node.ei-mission.memory]: <../mission/memory_cn.md>
[doc:node.ei-system.transfer:en]: <../../../../../docs/specs/node/ei/system/transfer.md>
[doc:node.isos-system.transfer]: <../../isos/system/transfer_cn.md>
[doc:node.isos-ui.model]: <../../isos/ui/model_cn.md>
[doc:nodes.ei.bridge]: <../composition_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.cognition]: <../../../../api/type/cognition_cn.md>
<!-- doc-links:end -->
