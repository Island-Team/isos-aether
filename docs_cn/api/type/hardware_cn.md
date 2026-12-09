# 共享硬件载荷

## 硬件概览

本页定义共享观测和命令载荷。主链评审目录按设备和任务意图组织请求，并标记现有载荷与草案。设备能力和图路由见 [EOS 硬件 SDK][doc:sdk.eos.hardware]，命令准入见 [Dispatcher 设计][doc:design.eos.dispatcher]。

- [移动底盘][doc:types.hardware.base]
- [机械臂][doc:types.hardware.manipulator]
- [相机][doc:types.hardware.camera]
- [灵巧手与夹爪][doc:types.hardware.hand]
- [事务请求][doc:types.hardware.chore]
- [躯干、升降机构与云台][doc:types.hardware.auxiliary]

**输入选型。** 新硬件接口接收相对轴输入时，若适配器支持，优先使用共享的[归一化轴命令](#normalized-axes-command)。调用者需要指定关节角度或底盘速度等物理目标时，使用以物理单位表达的载荷。

## 观测

<a id="data-payloads"></a><a id="observation-sample"></a><a id="doc-types-hardware-sample"></a><a id="通用观测字段"></a>

### 共享 `sample` 元数据

结构化数值必须有限，并使用各字段声明的单位。

<a id="数据负载字段"></a><a id="共享-sample-schema-与示例"></a>
使用此结构的观测值要求下列四个字段，未知字段被拒绝。`image_frame`、`base_state`、`joint_state`、`pose_state` 与 `gripper_state` 均包含这个通用对象。

| 字段 | 类型及约束 |
| --- | --- |
| `source_time_ns` | 来源采集观测的时间，单位为 ns，取非负整数。 |
| `clock` | 用于解释 `source_time_ns` 的时间基准，取 `system`、`simulation` 或 `monotonic`。 |
| `sequence` | 表示观测在来源数据流中的顺序，取非负整数。 |
| `frame_id` | 坐标系名称，为不超过 128 字符的非空字符串。 |

坐标系决定如何解释空间数据。例如，位姿中的 `x_m: 1` 在 `map` 坐标系中表示距地图原点沿 x 轴一米，在 `base_link` 坐标系中表示距机器人底盘坐标原点沿 x 轴一米。

电池百分比等标量无须坐标系即可解释。使用当前共享结构的载荷仍须提供 `frame_id`。后续版本可以由空间数据端口声明固定坐标系，或在坐标系可变时随每个样本携带。

```json
{
  "source_time_ns": 1000000000,
  "clock": "monotonic",
  "sequence": 7,
  "frame_id": "arm_base"
}
```

共用字段的[机器可读定义](../../../contract/schemas/node/hardware_fields.v0.2.schema.json)提供观测元数据、三维位置和四元数的结构。发布的载荷仍保留各自的版本与字段名称。

<a id="pose-state"></a><a id="pose_statev02"></a>

### `pose_state@v0.2`

该载荷报告设备或工具的位置与朝向。三个字段均为必填，未知字段会被拒绝。

| 字段 | 用途及约束 |
| --- | --- |
| `sample` | 提供位姿的测量时间、来源顺序和坐标系。 |
| `position_m` | 在该坐标系中的位置。按 `[x, y, z]` 顺序给出三个有限值，单位为米。 |
| `orientation_xyzw` | 在该坐标系中的旋转。按 `[x, y, z, w]` 顺序给出单位四元数的四个有限分量。 |

适配器检查四元数的模长及声明的坐标系。参见[注册表 Schema](../../../eos/core/profile/src/registry.rs)。

```json
{
  "sample": {
    "source_time_ns": 1000000000,
    "clock": "monotonic",
    "sequence": 7,
    "frame_id": "arm_base"
  },
  "position_m": [0.4, 0.0, 0.3],
  "orientation_xyzw": [0.0, 0.0, 0.0, 1.0]
}
```

这些类型由 EOS 技能、调度器、模拟硬件、观测和接口节点共同使用。准确 ID 是图端口身份；生产者与消费者必须使用相同 ID 和 JSON v1 模式。归属方在使用前验证每个值。

## 控制输入

命令身份、序号、截止时间、运行围栏和准入由 Dispatcher 信封承载。

<a id="doc-types-hardware-motion-lease"></a>

**运动租约。** `lease_ms` 表示请求的输入有效时长，单位为毫秒。各命令载荷定义自己的数值边界。适用时，已选设备声明的 `movement.limits.max_velocity_lease_ms` 进一步限制该时长。适配器定义租约内输入如何作用于控制器。

<a id="control-mode-command"></a>

### `control_mode_command@v0.2`

`mode` 请求适配器切换到指定控制模式，例如 `position`。值为不超过 64 字符的非空字符串。适配器仅准入已声明的模式。

控制模式决定控制器跟踪哪一类目标。以下以肘关节为例。

| 控制模式 | 目标示例 | 控制器行为 |
| --- | --- | --- |
| 位置 | 90° | 将肘关节转到 90° 并保持该角度。 |
| 速度 | 20°/s | 在命令有效期间，尝试以每秒 20° 的速度转动。 |
| 力矩 | 2 N·m | 施加 2 N·m 的关节力矩。实际运动取决于负载。 |

速度和力矩用于说明控制模式的概念。设备支持的模式由适配器声明。下例展示符合 Schema 的命名模式。当前归一化笛卡尔映射仅接受字符串 `0` 和 `1`，其含义由适配器定义。目标由单独的运动请求提供。设备可在整个部署期间保持同一模式。如果支持在运行时切换，应先确认选定模式已生效，再发送依赖该模式的目标。

```json
{
  "mode": "position"
}
```

<a id="normalized-axes-command"></a>

### `normalized_axes_command@v0.2`

该载荷用于向设备的命名轴请求归一化输入。

载荷将各轴的输入限制在 −1 至 1。选定的适配器定义数值到设备行为的映射。生效的轴映射和限制来自已注册的设备契约，以及适配器开放配置时硬件节点解析后的设置。例如，`lift: 0.5` 请求正向归一化输入，其实际效果取决于适配器的映射和限制。EOS 根据选定硬件契约校验输入，Dispatcher 在放行前执行运动准入。

| 字段 | 用途及约束 |
| --- | --- |
| `axes` | 将 1–32 个已声明的轴名称映射为 −1 至 1 的有限值。各轴的行为由适配器定义。 |
| `lease_ms` | 请求的输入有效时长，取 1 至 1000 的整数，单位为毫秒。 |

有效 JSON 负载：

```json
{
  "axes": {
    "lift": 0.5
  },
  "lease_ms": 100
}
```

<a id="normalized_axes_commandv02"></a><a id="doc-types-hardware-command-receipt"></a>

## 控制命令回执

MuJoCo 图发送 [`robot_command@v0.2`](../../../contract/schemas/node/robot_command.v0.2.schema.json)，并接收 [`command_receipt@v0.2`](../../../contract/schemas/node/command_receipt.v0.2.schema.json)。0.2 版在两种载荷中均以 `event_id` 代替 `command_id`。回执保留精确的命令标识。新生成的标识采用 [Foundation 格式][doc:sdk.foundation]。归属方使用同一个值进行持久准入和去重。v0.1 图变体及现有调试服务继续使用下述 v0.1 回执。

```json
{
  "event_id": "id1_0123456789abcdef0123456789abcdef_1",
  "ok": true,
  "outcome": "completed",
  "dispatcher": "eos/dispatcher/parts/control",
  "error": null
}
```

`command_receipt@v0.1` 是 EOS Dispatcher 的结果，由[多部件 Dispatcher 的回执输出][doc:nodes.eos.dispatcher]发送，也包含在 [EOS 调试服务响应][doc:interfaces.server.eos.eos-package-node-contributions]中。其归属方为 `eos`，使用 JSON v1（`application/json`），载荷上限为 32,768 字节。五个字段均必填，额外字段会被拒绝。

| 字段 | 含义与约束 |
| --- | --- |
| `command_id` | 用于匹配请求与回执，长度为 1–128 个字符。 |
| `ok` | 布尔值。命令成功或指定范围的 Stop 已确认时为 true。 |
| `outcome` | `completed` 表示命令成功，`rejected` 表示命令被拒绝，`unknown` 表示命令结果不确定，`stopped` 表示指定范围的 Stop 已确认，`stop_uncertain` 表示该 Stop 未确认。 |
| `dispatcher` | Dispatcher 节点路径，最多 256 个字符。 |
| `error` | 错误详情，最多 4,096 个字符。无详情时为 `null`。 |

命令处理成功

```json
{
  "command_id": "arm-1",
  "ok": true,
  "outcome": "completed",
  "dispatcher": "eos/dispatcher/parts/control",
  "error": null
}
```

命令在释放前被拒绝

```json
{
  "command_id": "arm-2",
  "ok": false,
  "outcome": "rejected",
  "dispatcher": "eos/dispatcher/parts/control",
  "error": "command deadline expired before release"
}
```

[规范模式](../../../contract/schemas/node/command_receipt.v0.1.schema.json)定义载荷结构。`completed` 回执表示适配器边界报告命令处理成功。实际状态或目标是否达成应通过设备观测流确认。[原生适配器的私有应答][doc:sdk.eos.native-callbacks-and-worker-interface]与[归属方 API 响应封装][doc:interfaces.server.eos]各有独立的接口。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [数据类型接口][doc:types]

**深入阅读：**

- [移动底盘][doc:types.hardware.base]
- [机械臂][doc:types.hardware.manipulator]
- [相机][doc:types.hardware.camera]
- [灵巧手与夹爪][doc:types.hardware.hand]
- [事务请求][doc:types.hardware.chore]
- [躯干、升降机构与云台][doc:types.hardware.auxiliary]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/type</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [内置描述符目录](catalog_cn.md)
  - [EI 共享认知数据类型](cognition_cn.md)
  - [数据类型描述符与注册](descriptors_cn.md)
  - [场景数据类型](scene_cn.md)
- 下级目录：
  - [hardware/](hardware/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos.dispatcher]: <../../specs/core/eos/dispatcher_cn.md>
[doc:interfaces.server.eos]: <../server/eos_cn.md>
[doc:interfaces.server.eos.eos-package-node-contributions]: <../server/eos_cn.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:nodes.eos.dispatcher]: <../../specs/node/eos/dispatcher_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.eos.hardware]: <../../specs/core/eos/adapters_cn.md>
[doc:sdk.eos.native-callbacks-and-worker-interface]: <../../specs/core/eos/node-sdk_cn.md#doc-sdk-eos-native-callbacks-and-worker-interface>
[doc:sdk.foundation]: <../node/foundation_cn.md>
[doc:types]: <../type_cn.md>
[doc:types.hardware.auxiliary]: <hardware/auxiliary_cn.md>
[doc:types.hardware.base]: <hardware/base_cn.md>
[doc:types.hardware.camera]: <hardware/camera_cn.md>
[doc:types.hardware.chore]: <hardware/chore_cn.md>
[doc:types.hardware.hand]: <hardware/hand_cn.md>
[doc:types.hardware.manipulator]: <hardware/manipulator_cn.md>
<!-- doc-links:end -->
