# 移动底盘

本页供主链类型评审。草案条目仅列出请求意图和候选输入。类型标识、编码、校验和路由尚待确定。 横向速度须符合底盘能力。零速度是租约内的速度请求。运行 Stop 由所有者处理。

通用定义见[共享硬件载荷][doc:types.hardware]。`normalized_axes_command`。

| 请求 | 输入 | 状态 |
| --- | --- | --- |
| 车体速度 | 前向、横向和偏航速度，带租约 | 现有载荷 |
| 零速度 | 所有速度分量置零，带租约 | 现有载荷 |
| 相对平移 | 起始车体坐标系中的平面位移，单位 m | 草案 |
| 相对转向 | 带符号的偏航角位移，单位 rad | 草案 |
| 位姿目标 | 指定导航坐标系中的平面位置和偏航角 | 草案 |
| 路径跟随 | 同一导航坐标系中的有序平面位姿 | 草案 |
| 车轮速度 | 有序车轮名称和角速度（rad/s），带租约 | 草案 |
| 转向与驱动 | 转角（rad）和纵向速度（m/s），带租约 | 草案 |
| 对接／脱离 | 已配置的对接站标识和所请求的操作 | 草案 |
| 取消底盘目标 | 活动目标引用 | 草案 |

## 现有载荷

<a id="base-state"></a>

### `base_state@v0.2`

`sample`：必填通用观测对象；`x_m`、`y_m`、`yaw_rad`、`vx_m_s`、`vy_m_s`、`yaw_rate_rad_s`：采用相应 SI 单位的有限数值。 位姿（`x_m`、`y_m`、`yaw_rad`）使用观测采样坐标系，线速度（`vx_m_s`、`vy_m_s`）使用所选硬件的机体命令坐标系。硬件声明标识这两个坐标系；不能从设备 ID 推断命令坐标系。

<a id="base-twist-command"></a>

### `base_twist_command@v0.2`

`frame_id`：非空字符串，不超过 128 字符；`vx_m_s`、`vy_m_s`、`yaw_rate_rad_s`：有限数值；`lease_ms`：正整数。 `lease_ms` 使用[共享运动租约语义][doc:types.hardware.motion-lease]。

`base_twist_hold_command@v0.2` 使用相同字段，但 `lease_ms` 可省略。省略时由所选硬件应用其文档声明的默认保持时间。EOS 仍按所选运动限制校验显式租约。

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

[注册表 Schema](../../../../eos/core/profile/src/registry.rs) 要求下列字段全部存在，并拒绝未知字段；数值必须为有限值。

### `base_motion_command@v0.1`

互斥联合载荷：使用现有 `normalized_axes_command@v0.2` 结构，或 `{"posture":"stand"}`。姿态与轴或租期混用时拒绝。选中的底盘适配器必须显式 声明支持的两种运动模式；此载荷不授予新的命令通道。投递回执只确认适配器受理， 不证明已站立；物理效果须通过新的设备专用观测验证。此版本仅支持 `stand`， 不提供任意姿态或高度控制。适配器负责转换时限与 Stop 证据。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [共享硬件载荷][doc:types.hardware]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/type/hardware</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [躯干、升降机构与云台](auxiliary_cn.md)
  - [相机](camera_cn.md)
  - [事务请求](chore_cn.md)
  - [灵巧手与夹爪](hand_cn.md)
  - [机械臂](manipulator_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:project]: <../../../../README_cn.md>
[doc:types.hardware]: <../hardware_cn.md>
[doc:types.hardware.motion-lease]: <../hardware_cn.md#doc-types-hardware-motion-lease>
<!-- doc-links:end -->
