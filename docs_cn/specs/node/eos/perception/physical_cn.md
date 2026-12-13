<a id="doc-nodes-eos-perception"></a>

# 物理特征

[English][doc:node.eos-perception.physical:en] | [系统架构][doc:system.overview] > 物理特征

**节点声明** [`features`](../../../../../crates/eos-builtin-nodes/perception/physical/features.rs)

从调用方提供的关节样本推导物理事件。

这些节点仅通过 Rust 库按调用执行，无周期定时器。图部署拒绝此类节点，诊断为 `isolated_node_graph_runtime_unavailable`。 [直接调用的载体、时间校验和 Stop][doc:sdk.eos.library.isolated-eos-node-library]

输入 `state` 携带 `joint_state@v0.2`，输出 `event` 携带 `physical_event@v0.2`。

<a id="direct-only-physical-features"></a>

`eos.perception.physical.features@v0.2` 要求 `frame_id` 设置及 `joint_state@v0.2` 输入。输入含必填 `sample`；`sample.clock` 必须为 `monotonic`，关节名称、位置和速度向量长度必须相同。输出 `physical_event@v0.2` 必须含 `run_id`、`source_time_ns`、`frame_id`、`source_sequence`、`event:joint_limit_proximity`、`state`（`detected`、`clear` 或 `unknown`）、`provenance:input_joint_state` 和 `rule_version:1`。任一关节绝对位置达到 3.0 rad 即报告 `detected`，否则为 `clear`。处理器不证明输入来自实测硬件。

## 输出 Schema：`physical_event@v0.2`

以下字段均必填；未知字段被拒绝。[注册表 Schema](../../../../../contract/foundation/schemas/node/payloads.json) 为准。

| 字段 | 类型及约束 |
| --- | --- |
| `run_id`、`frame_id` | 非空字符串，各不超过 128 字符。 |
| `source_time_ns` | 非负整数，单位 ns。 |
| `source_sequence` | 非负整数。 |
| `event` | 固定为 `joint_limit_proximity`。 |
| `state` | `detected`、`clear` 或 `unknown`。 |
| `provenance` | 固定为 `input_joint_state`。 |
| `rule_version` | 固定字符串 `1`。 |

关节状态达到邻近阈值时，一个有效输出为：

```json
{
  "run_id": "run-001",
  "source_time_ns": 1000000000,
  "frame_id": "arm_base",
  "source_sequence": 7,
  "event": "joint_limit_proximity",
  "state": "detected",
  "provenance": "input_joint_state",
  "rule_version": "1"
}
```

输入 `joint_state@v0.2` 的结构和示例见[共享机械臂类型][doc:types.hardware.jointstatev02]。

<!-- doc-links:start -->
[doc:node.eos-perception.physical:en]: <../../../../../docs/specs/node/eos/perception/physical.md>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../../core/eos/library_cn.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:system.overview]: <../../../../architecture_cn.md>
[doc:types.hardware.jointstatev02]: <../../../../api/type/hardware/manipulator_cn.md#doc-types-hardware-jointstatev02>
<!-- doc-links:end -->
