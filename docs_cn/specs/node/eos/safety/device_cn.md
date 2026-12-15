# 设备安全

[English][doc:node.eos-safety.device:en] | [系统架构][doc:system.overview] | [guard](../../../../../crates/eos-builtin-nodes/safety/device/guard.rs), [estop](../../../../../crates/eos-builtin-nodes/safety/device/estop.rs), [direct](../../../../../crates/eos-builtin-nodes/direct.rs)

Rust 直接调用库提供 `eos.safety.device.guard@v0.2` 来检查实测关节状态，以及 `eos.safety.device.estop@v0.2` 来委托注入的服务执行 Stop。

<a id="doc-nodes-eos-safety"></a>

## 端口

端口均为图中的静态声明。调用方按需提交值，通过直接调用获得类型化结果。

**`state`**，输入，无图连接，`joint_state@v0.2`\
向 guard 提交实测关节状态。

**`stop`**，输入，无图连接，`stop_request@v0.2`\
向 estop 请求停止当前运行。

**`status`**，输出，仅声明，`device_status@v0.2`\
返回 guard 对输入样本的判定。

**`latch`**，输出，仅声明，`stop_latch@v0.2`\
返回 estop 服务证明的锁存结果。

## 类型

以下 protobuf 文本记法用于展示字段，线上格式由各载荷的 JSON v1 契约定义。 EOS 载荷要求所有示例字段，数值必须有限，拒绝未知字段。

**`state`**, [`joint_state@v0.2`][doc:types.hardware.jointstatev02].

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 7
  frame_id: "arm_base"
}
joint_names: ["shoulder", "elbow"]
position_rad: [0.1, -0.2]
velocity_rad_s: [0.0, 0.0]
```

**`stop`**, [stop_request@v0.2](../../../../../contract/foundation/schemas/node/stop_request.v0.2.schema.json).

```textproto
run_id: "run-001"
reason: "operator_stop"
source_time_ns: 1000000000
```

**`status`**, [device_status@v0.2](../../../../../contract/foundation/schemas/node/device_status.v0.2.schema.json).

```textproto
run_id: "run-001"
source_time_ns: 1000000000
frame_id: "arm_base"
source_sequence: 7
state: "inhibited"
reason: "joint_limit"
```

**`latch`**, [stop_latch@v0.2](../../../../../contract/foundation/schemas/node/stop_latch.v0.2.schema.json).

```textproto
run_id: "run-001"
latched: true
proof_ref: "stop-proof-001"
```

标识和停止原因须为非空字符串，长度至多 128 字符。`source_time_ns` 和 `source_sequence` 为非负整数，前者单位为 ns。状态契约允许 `ready`、`degraded` 和 `inhibited`，并要求 `reason` 为不超过 64 字符的字符串或显式 JSON null。

<a id="direct-only-device-safety"></a>

## 限制与安全

图部署返回 `isolated_node_graph_runtime_unavailable`。节点无周期速率。本地 Stop 关闭输入；确认运行 Stop 需要注入的运行绑定服务给出证明。

**`state`**。坐标系须匹配 `frame_id`，`monotonic` 源时间戳须严格递增，关节向量等长。未来或超过一秒的样本被拒绝。

**`stop`**。请求必须匹配当前运行，时间戳不得在未来或超过一秒。首次成功锁存后，节点拒绝后续请求。

**`status`**。任一关节绝对位置超过 3.14 rad 时输出 `inhibited`，其余有效情况输出 `ready`。

**`latch`**。服务错误或无效证明不产生结果。本地 Stop 不清除锁存。

guard 要求字符串设置 `frame_id`。estop 无设置。

## 链接与验证

按库契约核对直接调用、时间校验与 Stop。 [EOS 直接调用库][doc:sdk.eos.library.isolated-eos-node-library]

<!-- doc-links:start -->
[doc:node.eos-safety.device:en]: <../../../../../docs/specs/node/eos/safety/device.md>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../../core/eos/library_cn.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:system.overview]: <../../../../architecture_cn.md>
[doc:types.hardware.jointstatev02]: <../../../../api/type/hardware/manipulator_cn.md#doc-types-hardware-jointstatev02>
<!-- doc-links:end -->
