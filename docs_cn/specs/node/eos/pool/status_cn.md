# 状态

[English][doc:node.eos-pool.status-group:en] | [EOS 池][doc:nodes.eos.pool] | [`export`](../../../../../crates/eos-builtin-nodes/pool/status/export.rs)、[`joint_export`](../../../../../crates/eos-builtin-nodes/pool/status/joint_export.rs)、[`status_snapshot`](../../../../../crates/eos-builtin-nodes/pool/status/status_snapshot.rs)

`eos.pool.status.export@v0.2`和`eos.pool.status.joint_export@v0.2` 由 EOS 内置池宿主运行，将匹配池中的机械臂与关节观测导出为只读数据。 `eos.pool.status.status_snapshot@v0.2` 通过 Unix 套接字导出组合机器人状态。

## 端口

节点从同一 EOS 实例内已准入的资源取样。`data` 端口投递进程内事件，`snapshot` 端口投递 Unix 套接字事件。源节点负责采集节奏，宿主保留运行标识、来源和生产者代际。

**`data`**（`export`），输出，可选连接，`arm_monitor_state@v0.2`\
发布与声明类型匹配的不可变池样本。

**`data`**（`joint_export`），输出，可选连接，`joint_state@v0.2`\
发布与声明类型匹配的不可变池样本。

**`snapshot`**，输出，可选连接，`robot_snapshot@v0.1`\
组合 1–16 个具名状态池的最新观测。可将同一输出连接到 EI Observations 与 Execute 的 `snapshot`。两者分别将观测转发给 Environment 和核对新鲜证据。

## 类型

注册的 EOS 数据类型定义 JSON 编码。示例使用 protobuf 文本记法展示字段，数组和空值按 JSON 结构表示。

**`data`**（`export`），EOS 类型 `arm_monitor_state@v0.2`。[机械臂监控载荷契约][doc:types.hardware.armmonitorstatev02]

```textproto
run_id: "run_1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
source_node: "eos/hardware/mock/arm_observer"
sequence: 1
sampled_at_monotonic_ns: 1000000000
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
joint_positions_rad: [0, 0, 0, 0, 0, 0]
state: "ready"
reason_code: null
```

**`data`**（`joint_export`），EOS 类型 `joint_state@v0.2`。[关节状态载荷契约][doc:types.hardware.jointstatev02]

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 7
  frame_id: "arm_base"
}
joint_names: ["shoulder", "elbow"]
position_rad: [0.1, -0.2]
velocity_rad_s: [0, 0]
```

**`snapshot`**, [`robot_snapshot@v0.1`](../../../../../contract/foundation/schemas/node/robot_snapshot.v0.1.schema.json). 以下为仅诊断快照（`min_members: 0`）。资源名成为稳定成员 ID。每个可用成员保留完整类型化源载荷、源时钟、游标、来源标识及宿主接收年龄。

```textproto
snapshot_id: "snapshot-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
robot_id: "robot-1"
members: []
diagnostics: [{ id: "posture" reason: "observation_unavailable" }]
capabilities {}
```

## 限制与安全

确认 Stop 后，宿主取消等待、封锁发布并拒绝迟到结果。Apply 会拒绝资源缺失、类型不匹配和预算不足。

**`data`**（两个导出节点）。样本过期、无效、取消、超时或来源变化时，端口不发布数据。跨核心投递须经单独准入。

**`snapshot`**。首个获准结果在资源就绪后缓存并发布。新观测、可用性或诊断变化才产生新快照，慢消费者可能跳过中间状态。完整 JSON 上限 32768 字节，超限返回 `pool_snapshot_size_exceeded`。资源使用 latest 选择和 copy 访问，状态池单样本上限 32768 字节。每项绑定至少预留 262144 复制字节。成员不可用或过期时提供诊断，是否返回部分结果取决于预热和成员数设置。独立保留媒体数据；状态池直接绑定硬件输出即可摄入，也兼容 `pool.ingest.writer`。

基础导出节点没有可编辑设置。资源选择与可选导出速率限制由池读取契约定义。

### 快照设置

**设置。** `capabilities` 和 `warmup` 缺省为空对象，`capability_bindings` 可省略。

`settings.capabilities` 是有界对象，描述已准入机器人控制、物理单位、坐标系、正方向及 Dispatcher 绑定。它只提供上下文，命令仍由 EOS Dispatcher 准入。应从所选已验证硬件/控制器契约填充，不能根据字段名猜测方向。`settings.min_members` 为非负整数，默认 1，不得超过资源数。缺失、不可用或过期成员被省略，并附逐成员诊断；其余成员仍可使用。零允许仅诊断快照。成员保留完整类型化源载荷与源时钟、游标、来源标识和接收年龄；接收年龄不能证明测量年龄。

**生成能力绑定：** 可以设置 `settings.capability_bindings`，替代手写 `settings.capabilities`。它是逻辑控制 ID（1–128 个 UTF-8 字节，最多 32 项）到绑定的映射；省略时保留既有能力对象。每项必须提供选择同一 owner 现有 Dispatcher part 的 `dispatcher`、`part_port` 字符串，可选 `prerequisites`（默认空，填写不同的已准入资源名）；未知键拒绝。不要填写 `node`、`schema`、端点或权限，由 EOS 解析准确目标及注册的 [Proto 命令描述符][doc:sdk.eos.hardware.protobuf-commands]。不能与非空手写 `capabilities` 对象同时使用。解析后的能力描述上限为 16384 字节，同时受完整快照上限约束。

```json
{
  "capability_bindings": {
    "posture": {
      "dispatcher": "eos/dispatcher/parts/control",
      "part_port": "body",
      "prerequisites": ["posture"]
    }
  }
}
```

生成视图包含 `format:"protobuf_capabilities/1"`、固定的 `controls` 和实时 `availability`。每个可用性条目包含 `control_id`、`state`（`eligible` 或 `unavailable`）、`reason_code`（null 或 `observation_unavailable`）和 `missing_members`。eligible 只表示所选前置观测已由池准入，不授予 Dispatcher 准入，也不表示 Stop 已确认。前置观测缺失或过期时，保留能力说明并给出不可用原因。可用性参与快照身份，描述符和绑定身份则保持到重新 Apply 为止。

`settings.warmup` 可设置 `required_members`（已准入资源 ID 数组，重复 ID 视为同一成员）与 `timeout_ms`（非负整数，默认 0）。截止前所需成员未齐时，以 `pool_snapshot_warming_up` 抑制局部快照；所有者不会阻塞控制通道等待传感器。截止后按 `min_members` 导出可用成员。资源 `max_age_ms` 独立设置新鲜度。快速配置使用零预热、直接读取最新缓存；需要同步的应用应在预热时要求相关成员，并检查源时钟和仿真步标识。快照是有界最新值向量，不能证明来自同一个原子仿真步。

## 机器人配置档

`eos.pool.status.robot_profile@v0.2` 无设置、输入或实时池绑定。启用功能的图通过 `robot.profile_node` 选择唯一的必需实例。只读输出 `profile_raw` 和 `profile_markdown` 通过运行隔离的最新输出检查公开已验证的 Apply 产物。确认 Stop 后关闭这些读取。图布局、控制声明和检查命令见[硬件配置档指南][doc:design.isos.robot-profile]。

## 链接与验证

对照声明核验输出类型，并根据池契约核验准入、选择、预算和跨核心交付。[池 SDK][doc:sdk.eos.pools]

**检查。** 所有者私有 `POST /v1/observe` 对已准入接口节点返回 `outputs[].output.payload`；`latest_output` 读取已发布的 `snapshot`。二者要求当前 run/revision 并保持既有所有者准入。预热读取不会触发硬件采集。

<!-- doc-links:start -->
[doc:design.isos.robot-profile]: <../../../core/isos/robot-profile_cn.md>
[doc:node.eos-pool.status-group:en]: <../../../../../docs/specs/node/eos/pool/status.md>
[doc:nodes.eos.pool]: <../pool_cn.md>
[doc:sdk.eos.hardware.protobuf-commands]: <../../../core/eos/adapters_cn.md#doc-sdk-eos-hardware-protobuf-commands>
[doc:sdk.eos.pools]: <../../../core/eos/pool-sdk_cn.md>
[doc:types.hardware.armmonitorstatev02]: <../../../../api/type/hardware/manipulator_cn.md#doc-types-hardware-armmonitorstatev02>
[doc:types.hardware.jointstatev02]: <../../../../api/type/hardware/manipulator_cn.md#doc-types-hardware-jointstatev02>
<!-- doc-links:end -->
