# 共享硬件载荷

<a id="data-payloads"></a><a id="observation-sample"></a><a id="通用观测字段"></a>

## 通用观测字段

这些硬件数据 ID 包含起始图与软件包机械臂共同使用的标准 `joint_position_command@v0.2`。仅用于观测的 `arm_monitor_state@v0.2` 保持独立。首版全部描述符使用 `version:"0.2"`、`media_type:"application/json"` 和 `codec:"json_v1"`。结构化值使用有限数值和 SI 单位。命令身份、序号、截止时间、运行围栏和准入归属 Dispatcher 信封，不放入这些负载。

<a id="数据负载字段"></a><a id="共享-sample-schema-与示例"></a>
**共享 `sample` Schema 与示例：**

使用此结构的观测值要求下列四个字段，未知字段被拒绝。`image_frame`、`base_state`、`joint_state`、`pose_state` 与 `gripper_state` 均包含这个通用对象。

| 字段 | 类型及约束 |
| --- | --- |
| `source_time_ns` | 非负整数，单位为声明时钟的 ns。 |
| `clock` | `system`、`simulation` 或 `monotonic`。 |
| `sequence` | 非负整数。 |
| `frame_id` | 非空字符串，不超过 128 字符。 |

```json
{
  "source_time_ns": 1000000000,
  "clock": "monotonic",
  "sequence": 7,
  "frame_id": "arm_base"
}
```

<a id="pose-state"></a><a id="pose_statev02"></a>

## `pose_state@v0.2`

`pose_state@v0.2` 要求 `sample`、`position_m`（恰好三个有限米值）和 `orientation_xyzw`（恰好四个有限四元数值）；未知字段被拒绝。[注册表 Schema](../../../eos/core/profile/src/registry.rs) 给出机器可读结构。

```json
{
  "sample": {
    "source_time_ns": 1000000000,
    "clock": "monotonic",
    "sequence": 7,
    "frame_id": "arm_base"
  },
  "position_m": [
    0.4,
    0.0,
    0.3
  ],
  "orientation_xyzw": [
    0.0,
    0.0,
    0.0,
    1.0
  ]
}
```

这些类型由 EOS 技能、调度器、模拟硬件、观测和接口节点共同使用。准确 ID 是图端口身份；生产者与消费者必须使用相同 ID 和 JSON v1 模式。归属方在使用前验证每个值。

<a id="joint-position-command"></a><a id="joint_position_commandv02"></a><a id="doc-types-hardware-jointpositioncommandv02"></a>

## `joint_position_command@v0.2`

模拟机械臂和软件包机械臂共用的标准关节位置命令。版本 `0.2`，媒体类型 `application/json`，编解码 `json_v1`，最大载荷 16,384 字节。输入和准入后的输出使用相同模式；目标部件由端口决定，载荷不包含目标或授权信息。

| 字段 | 类型及验证 | 单位 | 必需性 |
| --- | --- | --- | --- |
| `joint_names` | 非空数组；唯一、非空字符串；必须按硬件声明顺序完整匹配 | — | 必需，无默认值 |
| `position_rad` | 非空有限数值数组；长度必须与关节名一致；遵守硬件限值 | rad | 必需，无默认值 |

数值为绝对目标位置，不是增量。拒绝未知字段。模拟机械臂要求其声明的六个关节，软件包适配器以自身声明为准。[注册表模式](../../../eos/core/profile/src/registry.rs)定义结构，硬件边界检查顺序、长度、健康及限值。

```json
{
  "joint_names": [
    "joint_1",
    "joint_2",
    "joint_3",
    "joint_4",
    "joint_5",
    "joint_6"
  ],
  "position_rad": [
    0.05,
    -0.04,
    0.03,
    -0.02,
    0.01,
    -0.01
  ]
}
```

<a id="joint-delta-command"></a><a id="joint_delta_commandv02"></a><a id="doc-types-hardware-jointdeltacommandv02"></a>

## `joint_delta_command@v0.2`

单部件 Dispatcher 在 delta 模式接受的关节增量。版本为 `0.2`，媒体类型为 `application/json`，编解码为 `json_v1`，载荷上限 16,384 字节；端口契约为 `isos/joint_delta_command@v0.2/1.0`。这是 Dispatcher 输入表示，不是额外的硬件命令路线。选定部件在释放前将其转换为现有的绝对关节位置契约。

| 字段 | 类型及校验 | 单位 | 必填/默认 |
| --- | --- | --- | --- |
| `joint_names` | 非空数组，元素为互不重复的非空字符串；完整匹配选定硬件声明的关节顺序。 | — | 必填，无默认值 |
| `delta_rad` | 非空有限数值数组，长度与 `joint_names` 一致；每个增量受解析后目标的硬件限值约束。 | rad | 必填，无默认值 |

未知字段拒绝。正负值表示各关节配置方向上的增量。零增量请求当前观测位置，仍须通过就绪与准入检查。载荷不包含运行身份、授权、端点或重试策略，它们属于所有者准入上下文。同一命令 ID 携带不同增量时拒绝，相同重试不会再次累加增量。

```json
{
  "joint_names": [
    "joint_1",
    "joint_2",
    "joint_3",
    "joint_4",
    "joint_5",
    "joint_6"
  ],
  "delta_rad": [
    0.05,
    -0.04,
    0.03,
    -0.02,
    0.01,
    -0.01
  ]
}
```

<a id="arm-monitor-state"></a><a id="arm_monitor_statev02"></a><a id="doc-types-hardware-armmonitorstatev02"></a>

## `arm_monitor_state@v0.2`

模拟硬件观测源与状态池共用此 JSON 对象。它恰好包含以下字段：

| 字段 | 类型 | 单位 | 用途与校验 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id` | 非空字符串，不超过 128 字符 | — | 当前运行身份。 | 必填，无默认值。 |
| `revision` | 64 位小写十六进制字符串 | — | 已应用图的修订。 | 必填，无默认值。 |
| `source_node` | 匹配 `eos/hardware/mock/[A-Za-z0-9_-]+` 的字符串 | 图路径 | 图绑定的观测源。 | 必填，无默认值。 |
| `sequence` | 整数 ≥1 | 采样数 | 此工作进程运行内递增的序号。 | 必填，无默认值。 |
| `sampled_at_monotonic_ns` | 整数 ≥0 | ns | 单调时钟采样时间。 | 必填，无默认值。 |
| `joint_names` | 六个互不重复的非空字符串 | — | 图中的关节顺序。 | 必填，无默认值。 |
| `joint_positions_rad` | 六个有限数值或 null | rad | 就绪时的位置；其他状态为 null。 | 必填，包括显式 null。 |
| `state` | `ready`、`degraded`、`stale` 或 `stopped` | — | 观测有效性。 | 必填，无默认值。 |
| `reason_code` | 字符串或 null | — | 就绪时为 null；否则给出原因，例如 `sample_timeout`。 | 必填，包括显式 null。 |

全部字段均必填，未知字段被拒绝。可执行定义见 [`builtin_data_schema`](../../../eos/core/profile/src/registry.rs)；运行时校验还检查状态与原因的一致性。有效载荷示例如下：

```json
{
  "run_id": "run_1",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "source_node": "eos/hardware/mock/arm_observer",
  "sequence": 1,
  "sampled_at_monotonic_ns": 1000000000,
  "joint_names": [
    "joint_1",
    "joint_2",
    "joint_3",
    "joint_4",
    "joint_5",
    "joint_6"
  ],
  "joint_positions_rad": [
    0.0,
    0.0,
    0.0,
    0.0,
    0.0,
    0.0
  ],
  "state": "ready",
  "reason_code": null
}
```

监视器拒绝过期或无效的观测；[机械臂监视 API][doc:interfaces.server.eos.eos-mock-arm-observation]提供当前状态池快照。

<a id="manipulator--data-payloads"></a><a id="manipulator--数据负载字段"></a><a id="joint-state"></a><a id="joint_statev02"></a><a id="doc-types-hardware-jointstatev02"></a>

## `joint_state@v0.2`

`sample`、有序 `joint_names`、`position_rad` 和 `velocity_rad_s`；EOS 检查向量长度相同。

`joint_state@v0.2` Schema 要求四个字段全部存在并拒绝未知字段。`joint_names` 是非空、名称唯一的非空字符串数组；`position_rad` 和 `velocity_rad_s` 是非空有限数值数组，单位分别为 rad 和 rad/s。三个数组长度必须相同。[共享 sample Schema](#observation-sample) 定义源时间、时钟、序列和坐标系。参见[注册表 Schema](../../../eos/core/profile/src/registry.rs)。

```json
{
  "sample": {
    "source_time_ns": 1000000000,
    "clock": "monotonic",
    "sequence": 7,
    "frame_id": "arm_base"
  },
  "joint_names": [
    "shoulder",
    "elbow"
  ],
  "position_rad": [
    0.1,
    -0.2
  ],
  "velocity_rad_s": [
    0.0,
    0.0
  ]
}
```

<a id="image-frame"></a><a id="doc-types-hardware-imageframev02"></a>

## `image_frame@v0.2`

`image_frame@v0.2` 使用 JSON v1，观测包含共有 sample 结构。

| 字段 | 类型 / 单位 | 验证 |
| --- | --- | --- |
| `sample` | object / 来源时钟 | 必需；包含 source_time_ns、clock、sequence、frame_id；见 [sample](#observation-sample). |
| `width_px`, `height_px` | integer / px | 必需、正整数。 |
| `encoding` | enum / — | 必需，jpeg 或 rgb8。 |
| `data` | string / base64 | 必需，有界图像字节；rgb8 解码长度为 width × height × 3；JPEG 解码尺寸必须匹配。 |

内置描述符建议编码 JSON 载荷不超过 20 MiB，并将其作为默认上限。明确获准的图像池或来源观测可选择更大的有限字节上限；EOS 将该上限传播到来源、直通写入器及匹配导出的规范缓存，并校验完整内存计划。此载荷类型没有固定的 4K、8K 或其他分辨率上限。尺寸、编码、字节长度及精确模式仍须校验；设备、编解码器或传输路线可有独立限制。其他注册类型保留描述符字节上限。见[池大小配置][doc:sdk.eos.pools]。拒绝未知字段。精确模式见 [registry](../../../eos/core/profile/src/registry.rs)。

```json
{
  "sample": {
    "source_time_ns": 1000000000,
    "clock": "monotonic",
    "sequence": 7,
    "frame_id": "camera_optical"
  },
  "width_px": 2,
  "height_px": 2,
  "encoding": "rgb8",
  "data": "AAAAAAAAAAAAAAAA"
}
```

这是域载荷而非 WebSocket 二进制封装；Vision JPEG 推送和外部原生采集的实际支持受其独立接口约束。注册类型本身不提供相机或采集路由。

EOS 原生[媒体 ABI v3][doc:sdk.native.binary-media-abi-v3]以小型 JSON 元数据及单独的原始图像字节承载相同字段；仅在该认证原生边界省略 `data`。JSON 载荷仍保留上述精确的 base64 字段。此传输优化不改变域类型标识或版本。

<a id="point-cloud"></a>

## `point_cloud@v0.2`

`point_cloud@v0.2` 为有界 JSON XYZ 点云；其模式源是 [`aether-node`](../../../contract/schemas/node/point_cloud.v0.2.schema.json)。

| 字段 | 类型 / 单位 | 验证 |
| --- | --- | --- |
| `frame_id` | string / 坐标系 | 必需、非空、最多 128 字符。 |
| `clock` | enum / 时钟域 | 必需，`system`、`monotonic` 或 `simulation`。 |
| `source_time_ns` | integer / ns | 必需、非负测量时间。 |
| `sequence` | integer / 样本序号 | 必需、非负；不同于池发布序号。 |
| `points` | array / m | 必需，最多 262144 项；每项恰好三个有限坐标，范围 ±1000000 m；允许空数组。 |

拒绝未知字段；编码后最大 16 MiB。数据格式不提供采集、标定、滤波或融合算法；`point_cloud_ref@v0.2` 是独立的工件引用类型。

<a id="base-state"></a>

## `base_state@v0.2`

`sample`：必填通用观测对象；`x_m`、`y_m`、`yaw_rad`、`vx_m_s`、`vy_m_s`、`yaw_rate_rad_s`：采用相应 SI 单位的有限数值。 位姿（`x_m`、`y_m`、`yaw_rad`）使用观测采样坐标系，线速度（`vx_m_s`、`vy_m_s`）使用所选硬件的机体命令坐标系。硬件声明标识这两个坐标系；不能从设备 ID 推断命令坐标系。

<a id="base-twist-command"></a>

## `base_twist_command@v0.2`

`frame_id`：非空字符串，不超过 128 字符；`vx_m_s`、`vy_m_s`、`yaw_rate_rad_s`：有限数值；`lease_ms`：正整数。

一个底盘观测样例和一个独立的命令负载样例：

```json
{
  "sample": {
    "source_time_ns": 1000000000,
    "clock": "simulation",
    "sequence": 7,
    "frame_id": "map"
  },
  "x_m": 1.25,
  "y_m": 0.5,
  "yaw_rad": 0.1,
  "vx_m_s": 0.2,
  "vy_m_s": 0.0,
  "yaw_rate_rad_s": 0.05
}
```

```json
{
  "frame_id": "base_link",
  "vx_m_s": 0.2,
  "vy_m_s": 0.0,
  "yaw_rate_rad_s": 0.05,
  "lease_ms": 100
}
```

所有字段必填，拒绝未知字段，数值必须有限。frame_id 非空且不超过 128 字符；lease_ms 为正整数。

[注册表 Schema](../../../eos/core/profile/src/registry.rs) 要求下列字段全部存在，并拒绝未知字段；数值必须为有限值。

<a id="gripper-state"></a>

## `gripper_state@v0.2`

`sample` 为必填的通用观测对象；`channels` 包含 1–32 个对象，每项的 `name` 非空且不超过 64 字符，`value` 为有限数值，`unit` 非空且不超过 32 字符。通道对象拒绝未知字段。

有效 JSON 负载：

```json
{
  "sample": {
    "source_time_ns": 1000000000,
    "clock": "simulation",
    "sequence": 7,
    "frame_id": "gripper_base"
  },
  "channels": [
    {
      "name": "opening",
      "value": 0.04,
      "unit": "m"
    }
  ]
}
```

<a id="gripper-binary-command"></a>

## `gripper_binary_command@v0.2`

`action`: `open` or `close`.

有效 JSON 负载：

```json
{
  "action": "open"
}
```

[注册表 Schema](../../../eos/core/profile/src/registry.rs) 要求下列字段全部存在，并拒绝未知字段；数值必须为有限值。

<a id="control-mode-command"></a>

## `control_mode_command@v0.2`

`mode`: nonempty string ≤64, admitted only if advertised by the adapter.

有效 JSON 负载：

```json
{
  "mode": "position"
}
```

<a id="sample-request"></a>

## `sample_request@v0.2`

版本 0.2，application/json，json_v1；载荷上限 16,384 字节，拒绝未知字段。

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `source_time_ns` | integer ≥0 | ns | 请求源时间 | 必填；无默认值 |
| `sequence` | integer ≥1 | samples | 请求采样序号 | 必填；无默认值 |
| `frame_id` | nonempty string ≤128 | — | 声明坐标系 | 必填；无默认值 |
| `clock` | monotonic | — | 时钟身份 | 必填常量 |

有效 JSON 负载：

```json
{
  "source_time_ns": 1000000000,
  "sequence": 7,
  "frame_id": "camera_optical",
  "clock": "monotonic"
}
```

[注册表 Schema](../../../eos/core/profile/src/registry.rs) 要求下列字段全部存在，并拒绝未知字段；数值必须为有限值。

<a id="normalized-axes-command"></a>

## `normalized_axes_command@v0.2`

`axes`：1–32 个已声明轴名称到 −1 至 1 有限数值的映射；`lease_ms`：1–1000 的整数。

有效 JSON 负载：

```json
{
  "axes": {
    "lift": 0.5
  },
  "lease_ms": 100
}
```

<a id="normalized_axes_commandv02"></a>

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [共享数据类型][doc:types]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/type</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [EI 共享认知数据类型](cognition_cn.md)
  - [场景数据类型](scene_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-mock-arm-observation]: <../server/eos_cn.md#doc-interfaces-server-eos-eos-mock-arm-observation>
[doc:project]: <../../../README_cn.md>
[doc:sdk.eos.pools]: <../sdk/eos/pools_cn.md>
[doc:sdk.native.binary-media-abi-v3]: <../sdk/native_cn.md#doc-sdk-native-binary-media-abi-v3>
[doc:types]: <../type_cn.md>
<!-- doc-links:end -->
