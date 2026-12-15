# EI 网关链路

[English][doc:node.ei-bridge.link:en] | [接收与转发 EI 观测和事件][doc:nodes.ei.bridge] > EI 网关链路

**节点声明** [`gateway`](../../../../../ei/node/cognition/link/gateway.py)

网关链路允许显式调用方通过 EI 本地 Bridge 接口交换 EOS 记录。调用方负责提供待传输的记录。

<a id="bridge_link_cn"></a><a id="bridge_link_cn--bridge--link"></a><a id="bridge--link"></a><a id="bridge_link_cn--gateway"></a><a id="gateway"></a><a id="bridge_link_cn--eibridgelinkgatewayv02"></a><a id="eibridgelinkgatewayv02"></a>

## ei.cognition.link.gateway@v0.2

Gateway 转发显式提供的 EOS 资源、健康与操作结果，不主动轮询 EOS 或创建新图路由。

**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `gateway` | `gateway_endpoint@v0.2` | `in_process` / `event` | 可选; `one` |
| 输入 | `proposal` | `primitive_proposal@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `discovery` | `discovery_result@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `resource` | `resource_bundle@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `result` | `operation_result@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `health` | `health_update@v0.2` | `in_process` / `event` | 可选; `one` |

简要模式：`health_update@v0.2`, `resource_bundle@v0.2` 当前只要求 JSON object，`json_v1` / `application/json`，上限 65,536 字节。

Stop 关闭输入。直接调用契约见 [SDK][doc:sdk.ei.worker.direct-stage-calls]。

## 配置参考

**`ei.cognition.link.gateway@v0.2`**

<!-- ei-node:ei.cognition.link.gateway@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.link.gateway@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:node.ei-bridge.link:en]: <../../../../../docs/specs/node/ei/cognition/link.md>
[doc:nodes.ei.bridge]: <../composition_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.worker.direct-stage-calls]: <../../../core/ei/worker_cn.md#doc-sdk-ei-worker-direct-stage-calls>
<!-- doc-links:end -->
