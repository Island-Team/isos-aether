# 输入

[English][doc:node.ei-cognition.input:en] | [EI 认知][doc:node.ei-cognition] | [`arm_status`](../../../../../ei/node/cognition/input/arm_status.py)

内置节点 `ei.cognition.input.arm_status@v0.2` 将只读六关节机械臂观测转发给 EI 监控节点。

## 端口

进程内事件受 `ei/arm-monitor-local/1` 契约约束。每个输出样本都由输入触发。

**`observation`**（`arm_status`），输入，必需连接，`arm_monitor_state@v0.2`\
接收 EOS 提供的机械臂监控样本。

**`observation`**（`arm_status`），输出，可选连接，`arm_monitor_state@v0.2`\
原样转发收到的观测。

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

## 限制与安全

Stop 关闭本次运行的投递。

**`observation` 输入**。样本包含来源标识及单调采样时间。关节位置不可用时使用显式 null。

**`observation` 输出**。节点转发显式输入。输入断开时不产生样本。

### 设置

**`ei.cognition.input.arm_status@v0.2`**

<!-- ei-node:ei.cognition.input.arm_status@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.input.arm_status@v0.2:settings:end -->

## 链接与验证

在节点声明中核对转发路由，并在监控节点中核对消费行为。[EI Monitor][doc:node.ei-bridge.monitor]

<!-- doc-links:start -->
[doc:node.ei-bridge.monitor]: <monitor_cn.md>
[doc:node.ei-cognition]: <../cognition_cn.md>
[doc:node.ei-cognition.input:en]: <../../../../../docs/specs/node/ei/cognition/input.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.hardware.armmonitorstatev02]: <../../../../api/type/hardware/manipulator_cn.md#doc-types-hardware-armmonitorstatev02>
<!-- doc-links:end -->
