# 监控

[English][doc:node.ei-bridge.monitor:en] | [接收与转发 EI 观测和事件][doc:nodes.ei.bridge] | [`arm_status`](../../../../../ei/node/cognition/monitor/arm_status.py)、[`health`](../../../../../ei/node/cognition/monitor/health.py)

内置节点 `ei.cognition.monitor.arm_status@v0.2` 在 EI 内转发显式提供的机械臂样本。内置节点 `ei.cognition.monitor.health@v0.2` 将后端健康更新封装为只读状态。

<a id="bridge_monitor_cn"></a><a id="bridge_monitor_cn--bridge--monitor"></a><a id="bridge--monitor"></a><a id="bridge_monitor_cn--arm-status"></a><a id="bridge_monitor_cn--eibridgemonitorarmstatusv02"></a><a id="eibridgemonitorarm_statusv02"></a><a id="bridge_monitor_cn--health"></a><a id="health"></a><a id="bridge_monitor_cn--eibridgemonitorhealthv02"></a><a id="eibridgemonitorhealthv02"></a>

## 端口

两个节点均使用进程内事件，输出由对应的输入触发。机械臂监控节点没有直连 UI 的路由，也不轮询 EOS。

**`observation`**（`arm_status`），输入，必需连接，`arm_monitor_state@v0.2`\
接收机械臂观测。

**`health`**（`health`），输入，可选连接，`health_update@v0.2`\
接收后端健康记录。

**`observation`**（`arm_status`），输出，可选连接，`arm_monitor_state@v0.2`\
原样转发收到的机械臂观测。

**`status`**（`health`），输出，可选连接，`health_status@v0.2`\
发布只读状态，`detail` 中保留收到的记录。

## 类型

链接中的契约定义 JSON 序列化。示例用 protobuf 文本记法展示对应字段。

**`observation`**（`arm_status`），`arm_monitor_state@v0.2`。[EOS 机械臂观测契约][doc:types.hardware.armmonitorstatev02]

```textproto
run_id: "run_1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
source_node: "eos/hardware/mock/arm_observer"
sequence: 1
sampled_at_monotonic_ns: 1000000000
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
joint_positions_rad: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
state: "ready"
reason_code: null
```

**`health`**（`health`），`health_update@v0.2`。[载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
owner: "eos"
run_id: "run-1"
source_time: "2026-12-15T09:00:00+08:00"
```

**`observation`**（`arm_status`），`arm_monitor_state@v0.2`。[EOS 机械臂观测契约][doc:types.hardware.armmonitorstatev02]

```textproto
run_id: "run_1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
source_node: "eos/hardware/mock/arm_observer"
sequence: 1
sampled_at_monotonic_ns: 1000000000
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
joint_positions_rad: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
state: "ready"
reason_code: null
```

**`status`**（`health`），`health_status@v0.2`。[载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
health: "ok"
detail {
  owner: "eos"
  run_id: "run-1"
  source_time: "2026-12-15T09:00:00+08:00"
}
```

## 限制与安全

Stop 阻断发布并清除本地保留的健康状态。

**`observation` 输入**。注册的机械臂观测契约定义采样时间、状态和不可用的位置。

**`health` 输入**。JSON 对象的编码上限为 65,536 字节。

**`observation` 输出**。输入断开时不发布更新。

**`status` 输出**。注册的状态描述符独立限制封装后的编码大小。

### 设置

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

## 链接与验证

在上方载荷目录中核对健康更新和状态的结构。

<!-- doc-links:start -->
[doc:node.ei-bridge.monitor:en]: <../../../../../docs/specs/node/ei/cognition/monitor.md>
[doc:nodes.ei.bridge]: <../composition_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.hardware.armmonitorstatev02]: <../../../../api/type/hardware/manipulator_cn.md#doc-types-hardware-armmonitorstatev02>
<!-- doc-links:end -->
