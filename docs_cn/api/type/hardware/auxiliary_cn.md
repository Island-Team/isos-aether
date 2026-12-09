# 躯干、升降机构与云台

本页介绍躯干、升降机构和云台的命令载荷。现有适配器接口使用[共享归一化轴命令][doc:types.hardware]，具体绑定见 [EOS 硬件 SDK][doc:sdk.eos.hardware]。已注册的物理单位载荷目前没有节点端口。草案条目供评审。

| 请求 | 输入 | 状态 |
| --- | --- | --- |
| 归一化轴运动 | 已声明的轴和归一化数值，带租约 | 现有载荷 |
| 升降位置 | 相对已声明基准的高度，单位 m | `lift_position_command@v0.1` |
| 升降速度 | 带符号的垂直速度（m/s），带租约 | `lift_velocity_command@v0.1` |
| 躯干朝向 | 轴名称和目标角度（rad） | `torso_orientation_command@v0.1` |
| 云台朝向 | 已声明安装坐标系中的水平和俯仰角（rad） | `gimbal_orientation_command@v0.1` |
| 云台跟踪 | 目标引用和源坐标系 | 草案 |
| 归位／保持 | 已配置的参考位姿或保持请求 | 草案 |

## 已注册载荷

这些载荷采用 JSON v1，每个载荷编码后最多 16,384 字节。所有字段均为必填，未知字段会被拒绝。坐标系名称长度为 1 至 128 字符。高度、速度和角度均为有限数值。未来的节点绑定须声明支持的坐标系、轴和设备限制。

<a id="lift-position-command"></a>

### `lift_position_command@v0.1`

`frame_id` 标识基准坐标系。`height_m` 是相对于该基准的目标高度，单位为米。 参见[注册 Schema](../../../../contract/schemas/node/lift_position_command.v0.1.schema.json)。

```json
{
  "frame_id": "lift_base",
  "height_m": 0.4
}
```

<a id="lift-velocity-command"></a>

### `lift_velocity_command@v0.1`

`velocity_m_s` 是沿升降轴的带符号速度，单位为米每秒。`lease_ms` 取 1 至 1000 的整数，单位为毫秒，遵循[共享运动租约][doc:types.hardware.motion-lease]。 参见[注册 Schema](../../../../contract/schemas/node/lift_velocity_command.v0.1.schema.json)。

```json
{
  "velocity_m_s": -0.1,
  "lease_ms": 100
}
```

<a id="torso-orientation-command"></a>

### `torso_orientation_command@v0.1`

`frame_id` 标识参考坐标系。`angles_rad` 将 1 至 32 个轴名称映射到目标角度，单位为弧度。轴名称长度为 1 至 64 字符。 参见[注册 Schema](../../../../contract/schemas/node/torso_orientation_command.v0.1.schema.json)。

```json
{
  "frame_id": "torso_base",
  "angles_rad": {
    "yaw": 0.2
  }
}
```

<a id="gimbal-orientation-command"></a>

### `gimbal_orientation_command@v0.1`

`frame_id` 标识安装坐标系。`pan_rad` 和 `tilt_rad` 分别是水平和俯仰目标角度，单位为弧度。 参见[注册 Schema](../../../../contract/schemas/node/gimbal_orientation_command.v0.1.schema.json)。

```json
{
  "frame_id": "gimbal_mount",
  "pan_rad": 0.3,
  "tilt_rad": -0.1
}
```

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [共享硬件载荷][doc:types.hardware]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/type/hardware</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [移动底盘](base_cn.md)
  - [相机](camera_cn.md)
  - [事务请求](chore_cn.md)
  - [灵巧手与夹爪](hand_cn.md)
  - [机械臂](manipulator_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:project]: <../../../../README_cn.md>
[doc:sdk.eos.hardware]: <../../../specs/core/eos/adapters_cn.md>
[doc:types.hardware]: <../hardware_cn.md>
[doc:types.hardware.motion-lease]: <../hardware_cn.md#doc-types-hardware-motion-lease>
<!-- doc-links:end -->
