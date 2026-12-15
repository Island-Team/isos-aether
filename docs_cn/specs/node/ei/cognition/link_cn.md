# 链路

[English][doc:node.ei-bridge.link:en] | [接收与转发 EI 观测和事件][doc:nodes.ei.bridge] | [`gateway`](../../../../../ei/node/cognition/link/gateway.py)

内置节点 `ei.cognition.link.gateway@v0.2` 通过 EI 的本地 Bridge 转发显式提供的 EOS 记录。

<a id="bridge_link_cn"></a><a id="bridge_link_cn--bridge--link"></a><a id="bridge--link"></a><a id="bridge_link_cn--gateway"></a><a id="gateway"></a><a id="bridge_link_cn--eibridgelinkgatewayv02"></a><a id="eibridgelinkgatewayv02"></a>

## 端口

端口使用进程内事件。EI 所有者负责端点和提案准入。网关转发所有者注入的资源、结果与健康记录，不轮询 EOS。

**`gateway`**，输入，仅所有者注入，`gateway_endpoint@v0.2`\
声明由所有者处理的端点配置。

**`proposal`**，输入，仅所有者注入，`primitive_proposal@v0.2`\
声明由所有者处理的类型化提案。

**`discovery`**，输出，可选连接，`discovery_result@v0.2`\
声明发现记录。本地网关处理函数发布资源、结果和健康记录。

**`resource`**，输出，可选连接，`resource_bundle@v0.2`\
转发已准入的资源描述记录。

**`result`**，输出，可选连接，`operation_result@v0.2`\
转发已准入的操作反馈。

**`health`**，输出，可选连接，`health_update@v0.2`\
转发已准入的后端健康更新。

## 类型

链接中的契约定义 JSON 序列化。示例用 protobuf 文本记法展示对应字段。

**`gateway`**，`gateway_endpoint@v0.2`。[载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
alias: "robot1"
```

**`proposal`**，`primitive_proposal@v0.2`。[载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
action_id: "action-1"
```

**`discovery`**，`discovery_result@v0.2`。[载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
owner: "eos"
```

**`resource`**，`resource_bundle@v0.2`。[载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
owner: "eos"
run_id: "run-1"
source_time: "2026-12-15T09:00:00+08:00"
```

**`result`**，`operation_result@v0.2`。[载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
owner: "eos"
run_id: "run-1"
source_time: "2026-12-15T09:00:00+08:00"
```

**`health`**，`health_update@v0.2`。[载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
owner: "eos"
run_id: "run-1"
source_time: "2026-12-15T09:00:00+08:00"
```

所有者对配置和提案实施领域校验。转发的 EOS 记录示例使用固定时钟和运行标识。

## 限制与安全

Stop 关闭输入并清除保留的健康状态。

**`gateway`、`proposal`**。所有者负责这些值及相关能力或操作的准入。

**`discovery`**。本地转发处理函数不执行发现。

**`resource`、`result` 和 `health`**。转发记录必须标明所有者为 EOS，并匹配当前运行。网关拒绝缺失、无效或无时区偏移的来源时间、早于当前时间 300 秒以上或超前一秒以上的时间戳，以及超过 65,536 字节的 JSON。

### 设置

**`ei.cognition.link.gateway@v0.2`**

<!-- ei-node:ei.cognition.link.gateway@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.link.gateway@v0.2:settings:end -->

## 链接与验证

通过 [EI 直接调用 SDK][doc:sdk.ei.worker.direct-stage-calls] 核对所有者调用的准入与校验。

<!-- doc-links:start -->
[doc:node.ei-bridge.link:en]: <../../../../../docs/specs/node/ei/cognition/link.md>
[doc:nodes.ei.bridge]: <../composition_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.worker.direct-stage-calls]: <../../../core/ei/worker_cn.md#doc-sdk-ei-worker-direct-stage-calls>
<!-- doc-links:end -->
