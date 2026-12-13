<a id="doc-nodes-eos-safety"></a>

# 设备守护与紧急停止

[English][doc:node.eos-safety.device:en] | [系统架构][doc:system.overview] > 设备守护与紧急停止

**节点声明** [`guard`](../../../../../crates/eos-builtin-nodes/safety/device/guard.rs)、[`estop`](../../../../../crates/eos-builtin-nodes/safety/device/estop.rs)

检查实测关节状态，并委托注入的服务执行停止。

这些节点仅通过 Rust 库按调用执行，无周期定时器。图部署拒绝此类节点，诊断为 `isolated_node_graph_runtime_unavailable`。 [直接调用的载体、时间校验和 Stop][doc:sdk.eos.library.isolated-eos-node-library]

守护节点需要字符串 `frame_id`，输入 `state`（`joint_state@v0.2`），输出 `status`（`device_status@v0.2`）。紧急停止节点无设置，输入 `stop`（`stop_request@v0.2`），输出 `latch`（`stop_latch@v0.2`）。

守护节点要求样本坐标系与 `frame_id` 一致，且 `monotonic` 来源时间戳严格递增。守护节点和紧急停止节点均拒绝未来时间戳及超过一秒的时间戳。紧急停止还要求请求匹配当前运行；首次成功锁存后，节点拒绝后续请求。[直接调用校验](../../../../../crates/eos-builtin-nodes/direct.rs)

<a id="direct-only-device-safety"></a>

`eos.safety.device.guard@v0.2` 要求 `frame_id` 设置和 `joint_state@v0.2` 输入；关节绝对位置超过 3.14 rad 时输出 `inhibited`，否则为 `ready`。`device_status@v0.2` 必须含 `run_id`、`source_time_ns`、`frame_id`、`source_sequence`、`state`（`ready`、`degraded` 或 `inhibited`）及可空 `reason`。`eos.safety.device.estop@v0.2` 的 `stop_request@v0.2` 必须含 `run_id`、`reason` 和 `source_time_ns`；`stop_latch@v0.2` 返回 `run_id`、`latched:true` 和 Stop 服务的有界 `proof_ref`。生产归属方须注入运行绑定 Stop 服务。服务错误不产生证明；本地 Stop 不清除锁存。

## 负载 Schema 与有效示例

[注册表 Schema](../../../../../contract/foundation/schemas/node/payloads.json) 要求下列字段全部存在，并拒绝未知字段；数值必须为有限值。

### `device_status@v0.2`

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id, frame_id` | nonempty string ≤128 | — | 运行与观测坐标系 | 必填；无默认值 |
| `source_time_ns` | integer ≥0 | ns | 源采样时间 | 必填；无默认值 |
| `source_sequence` | integer ≥0 | samples | 源序号 | 必填；无默认值 |
| `state` | `ready`, `degraded`, or `inhibited` | — | 设备准入状态 | 必填；无默认值 |
| `reason` | string ≤64 or null | — | 非就绪原因 | 必填；允许显式 null |

`run_id`、`frame_id`：非空字符串，各不超过 128 字符；`source_time_ns`、`source_sequence`：非负整数；`state`：`ready`、`degraded` 或 `inhibited`；`reason`：不超过 64 字符的字符串或 null。

有效 JSON 负载：

```json
{
  "run_id": "run-001",
  "source_time_ns": 1000000000,
  "frame_id": "arm_base",
  "source_sequence": 7,
  "state": "inhibited",
  "reason": "joint_limit"
}
```

### `stop_request@v0.2`

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id, reason` | nonempty string ≤128 | — | 运行围栏及停止原因 | 必填；无默认值 |
| `source_time_ns` | integer ≥0 | ns | 请求源时间 | 必填；无默认值 |

`run_id`、`reason`：非空字符串，各不超过 128 字符；`source_time_ns`：非负整数，单位 ns。

有效 JSON 负载：

```json
{
  "run_id": "run-001",
  "reason": "operator_stop",
  "source_time_ns": 1000000000
}
```

### `stop_latch@v0.2`

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id, proof_ref` | nonempty string ≤128 | — | 运行围栏及停止证明身份 | 必填；无默认值 |
| `latched` | true | — | 已锁定停止的证明 | 必填；无默认值 |

`run_id`、`proof_ref`：非空字符串，各不超过 128 字符；`latched`：固定为 `true`。

有效 JSON 负载：

```json
{
  "run_id": "run-001",
  "latched": true,
  "proof_ref": "stop-proof-001"
}
```

<!-- doc-links:start -->
[doc:node.eos-safety.device:en]: <../../../../../docs/specs/node/eos/safety/device.md>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../../core/eos/library_cn.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:system.overview]: <../../../../architecture_cn.md>
<!-- doc-links:end -->
