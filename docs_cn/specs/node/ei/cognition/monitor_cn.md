# EI Bridge 监控

[English][doc:node.ei-bridge.monitor:en] | [接收与转发 EI 观测和事件][doc:nodes.ei.bridge] > EI Bridge 监控

**节点声明** [`arm_status`](../../../../../ei/node/cognition/monitor/arm_status.py)、[`health`](../../../../../ei/node/cognition/monitor/health.py)

EI Bridge 监控节点通过只读接口提供机械臂观测和健康状态。按消费者所需的观测或状态选择监控节点。

<a id="bridge_monitor_cn"></a><a id="bridge_monitor_cn--bridge--monitor"></a><a id="bridge--monitor"></a><a id="bridge_monitor_cn--arm-status"></a><a id="bridge_monitor_cn--eibridgemonitorarmstatusv02"></a><a id="eibridgemonitorarm_statusv02"></a>

## ei.cognition.monitor.arm_status@v0.2

在 EI 内部转发显式提供的机械臂观测；不轮询 EOS，也不提供 EI→IsOS UI 路由。

**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | 必需; `one` |
| 输出 | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | 可选; `one` |

<a id="bridge_monitor_cn--health"></a><a id="health"></a><a id="bridge_monitor_cn--eibridgemonitorhealthv02"></a><a id="eibridgemonitorhealthv02"></a>

## ei.cognition.monitor.health@v0.2

将健康更新转换为只读状态。

**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `health` | `health_update@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `status` | `health_status@v0.2` | `in_process` / `event` | 可选; `one` |

简要模式：`health_update@v0.2` 当前只要求 JSON object，`json_v1` / `application/json`，上限 65,536 字节。

## 配置参考

**`ei.cognition.monitor.arm_status@v0.2`**

<!-- ei-node:ei.cognition.monitor.arm_status@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.monitor.arm_status@v0.2:settings:end -->

**`ei.cognition.monitor.health@v0.2`**

<!-- ei-node:ei.cognition.monitor.health@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.monitor.health@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:node.ei-bridge.monitor:en]: <../../../../../docs/specs/node/ei/cognition/monitor.md>
[doc:nodes.ei.bridge]: <../composition_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
