# 物理

[English][doc:node.eos-perception.physical:en] | [系统架构][doc:system.overview] | [`features`](../../../../../crates/eos-builtin-nodes/perception/physical/features.rs)

内置 Rust 节点 `eos.perception.physical.features@v0.2` 根据调用方提供的关节样本推导关节限位接近事件。

## 端口

<a id="doc-nodes-eos-perception"></a><a id="direct-only-physical-features"></a>

调用方通过 Rust 库交换数据。目录端口使用 `none` / `declaration`。

**`state`**，输入，调用必需，仅声明，`joint_state@v0.2`\
评估一个关节样本。

**`event`**，输出，直接返回，仅声明，`physical_event@v0.2`\
返回接近状态及其来源元数据。

## 类型

所链接的契约定义 JSON v1 编码。示例使用 protobuf 文本记法展示取值。

**`state`**，`joint_state@v0.2`，共享[关节状态][doc:types.hardware.jointstatev02]

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 7
  frame_id: "arm_base"
}
joint_names: ["joint_1"]
position_rad: [3.0]
velocity_rad_s: [0.0]
```

**`event`**，`physical_event@v0.2`，[注册载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

| 字段 | 类型及约束 |
| --- | --- |
| `run_id`、`frame_id` | 非空字符串，各不超过 128 字符。 |
| `source_time_ns` | 非负整数，单位 ns。 |
| `source_sequence` | 非负整数。 |
| `event` | 固定为 `joint_limit_proximity`。 |
| `state` | `detected`、`clear` 或 `unknown`。 |
| `provenance` | 固定为 `input_joint_state`。 |
| `rule_version` | 固定字符串 `1`。 |

```textproto
run_id: "run-001"
source_time_ns: 1000000000
frame_id: "arm_base"
source_sequence: 7
event: "joint_limit_proximity"
state: "detected"
provenance: "input_joint_state"
rule_version: "1"
```

## 限制与安全

节点按调用执行。图设置以 `isolated_node_graph_runtime_unavailable` 拒绝此类型。本地 Stop 确认节点已停止，之后的输入会被拒绝。

**`state`**。样本必须使用单调时钟并与配置坐标系匹配。时间戳在未来、超过一秒、未递增或向量长度不一致时拒绝调用。

**`event`**。关节位置的绝对值达到 3.0 rad 时返回 `detected`，否则返回 `clear`。事件描述提供的样本。物理测量与执行器准入须由各自的所有者验证。

节点需要 `frame_id` 字符串。规则版本为 `1`。

## 链接与验证

检查声明和共享的[直接调用校验](../../../../../crates/eos-builtin-nodes/direct.rs)。[Rust 直接调用库][doc:sdk.eos.library.isolated-eos-node-library]

<!-- doc-links:start -->
[doc:node.eos-perception.physical:en]: <../../../../../docs/specs/node/eos/perception/physical.md>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../../core/eos/library_cn.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:system.overview]: <../../../../architecture_cn.md>
[doc:types.hardware.jointstatev02]: <../../../../api/type/hardware/manipulator_cn.md#doc-types-hardware-jointstatev02>
<!-- doc-links:end -->
