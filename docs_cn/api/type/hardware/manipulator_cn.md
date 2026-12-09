# 机械臂

本页供主链类型评审。草案条目仅列出请求意图和候选输入。类型标识、编码、校验和路由尚待确定。 关节增量是 Dispatcher 输入，由该路径转换为绝对关节位置。

通用定义见[共享硬件载荷][doc:types.hardware]。`pose_state`, `normalized_axes_command`, `control_mode_command`。

| 请求 | 输入 | 状态 |
| --- | --- | --- |
| 关节位置／增量 | 有序关节名称和绝对位置或增量（rad） | 现有载荷 |
| 关节速度 | 有序关节名称和角速度（rad/s），带租约 | 草案 |
| 关节轨迹 | 关节顺序和按时间排列的位置路点 | 草案 |
| 工具位姿 | 指定坐标系中的绝对位姿，或相对于实测工具位姿的变换 | 现有载荷 |
| 工具速度 | 指定坐标系中的线速度和角速度，带租约 | 草案 |
| 笛卡尔路径 | 同一坐标系中的有序工具位姿 | 草案 |
| 归一化笛卡尔运动 | 已声明的轴和归一化数值，带租约 | 现有载荷 |
| 选择控制模式 | 已声明的模式名称 | 现有载荷 |
| 命名姿态 | 已配置的姿态标识 | 草案 |
| 保持／取消 | 请求保持，或取消指定轨迹 | 草案 |

## 现有载荷

<a id="joint-position-command"></a><a id="joint_position_commandv02"></a><a id="doc-types-hardware-jointpositioncommandv02"></a>

### `joint_position_command@v0.2`

模拟机械臂和软件包机械臂共用的标准关节位置命令。版本 `0.2`，媒体类型 `application/json`，编解码 `json_v1`，最大载荷 16,384 字节。输入和准入后的输出使用相同模式；目标部件由端口决定，载荷不包含目标或授权信息。

| 字段 | 类型及验证 | 单位 | 必需性 |
| --- | --- | --- | --- |
| `joint_names` | 非空数组；唯一、非空字符串；必须按硬件声明顺序完整匹配 | — | 必需，无默认值 |
| `position_rad` | 非空有限数值数组；长度必须与关节名一致；遵守硬件限值 | rad | 必需，无默认值 |

数值为绝对目标位置，不是增量。拒绝未知字段。模拟机械臂要求其声明的六个关节，软件包适配器以自身声明为准。[注册表模式](../../../../eos/core/profile/src/registry.rs)定义结构，硬件边界检查顺序、长度、健康及限值。

```json
{
  "joint_names": ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"],
  "position_rad": [0.05, -0.04, 0.03, -0.02, 0.01, -0.01]
}
```

<a id="joint-delta-command"></a><a id="joint_delta_commandv02"></a><a id="doc-types-hardware-jointdeltacommandv02"></a>

### `joint_delta_command@v0.2`

单部件 Dispatcher 在 delta 模式接受的关节增量。版本为 `0.2`，媒体类型为 `application/json`，编解码为 `json_v1`，载荷上限 16,384 字节；端口契约为 `isos/joint_delta_command@v0.2/1.0`。这是 Dispatcher 输入表示，不是额外的硬件命令路线。选定部件在释放前将其转换为现有的绝对关节位置契约。

| 字段 | 类型及校验 | 单位 | 必填/默认 |
| --- | --- | --- | --- |
| `joint_names` | 非空数组，元素为互不重复的非空字符串；完整匹配选定硬件声明的关节顺序。 | — | 必填，无默认值 |
| `delta_rad` | 非空有限数值数组，长度与 `joint_names` 一致；每个增量受解析后目标的硬件限值约束。 | rad | 必填，无默认值 |

未知字段拒绝。正负值表示各关节配置方向上的增量。零增量请求当前观测位置，仍须通过就绪与准入检查。载荷不包含运行身份、授权、端点或重试策略，它们属于所有者准入上下文。同一命令 ID 携带不同增量时拒绝，相同重试不会再次累加增量。

```json
{
  "joint_names": ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"],
  "delta_rad": [0.05, -0.04, 0.03, -0.02, 0.01, -0.01]
}
```

<a id="arm-monitor-state"></a><a id="arm_monitor_statev02"></a><a id="doc-types-hardware-armmonitorstatev02"></a>

### `arm_monitor_state@v0.2`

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

全部字段均必填，未知字段被拒绝。可执行定义见 [`builtin_data_schema`](../../../../eos/core/profile/src/registry.rs)；运行时校验还检查状态与原因的一致性。有效载荷示例如下：

```json
{
  "run_id": "run_1",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "source_node": "eos/hardware/mock/arm_observer",
  "sequence": 1,
  "sampled_at_monotonic_ns": 1000000000,
  "joint_names": ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"],
  "joint_positions_rad": [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
  "state": "ready",
  "reason_code": null
}
```

监视器拒绝过期或无效的观测；[机械臂监视 API][doc:interfaces.server.eos.eos-mock-arm-observation]提供当前状态池快照。

<a id="manipulator--data-payloads"></a><a id="manipulator--数据负载字段"></a><a id="joint-state"></a><a id="joint_statev02"></a><a id="doc-types-hardware-jointstatev02"></a>

### `joint_state@v0.2`

`sample`、有序 `joint_names`、`position_rad` 和 `velocity_rad_s`；EOS 检查向量长度相同。

`joint_state@v0.2` Schema 要求四个字段全部存在并拒绝未知字段。`joint_names` 是非空、名称唯一的非空字符串数组；`position_rad` 和 `velocity_rad_s` 是非空有限数值数组，单位分别为 rad 和 rad/s。三个数组长度必须相同。[共享 sample Schema][doc:types.hardware.sample] 定义源时间、时钟、序列和坐标系。参见[注册表 Schema](../../../../eos/core/profile/src/registry.rs)。

```json
{
  "sample": {
    "source_time_ns": 1000000000,
    "clock": "monotonic",
    "sequence": 7,
    "frame_id": "arm_base"
  },
  "joint_names": ["shoulder", "elbow"],
  "position_rad": [0.1, -0.2],
  "velocity_rad_s": [0.0, 0.0]
}
```

<a id="end-effector-pose-command"></a>

### `end_effector_pose_command@v0.1`

绝对位姿使用 `reference: "absolute"`，并提供适配器支持的非空 `frame_id`。相对位姿使用 `reference: "relative"`，省略 `frame_id`。执行命令时，将相对变换与实测工具坐标系组合。两种形式均要求 `position_m` 包含三个以米为单位的有限坐标，以及 `orientation_quat_xyzw` 包含单位四元数的四个有限分量。适配器检查支持的坐标系、工作空间和收敛限制。描述符使用 `0.1` 版本和 JSON v1，编码后的载荷上限为 16,384 字节。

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
  - [移动底盘](base_cn.md)
  - [相机](camera_cn.md)
  - [事务请求](chore_cn.md)
  - [灵巧手与夹爪](hand_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-mock-arm-observation]: <../../server/eos_cn.md#doc-interfaces-server-eos-eos-mock-arm-observation>
[doc:project]: <../../../../README_cn.md>
[doc:types.hardware]: <../hardware_cn.md>
[doc:types.hardware.sample]: <../hardware_cn.md#doc-types-hardware-sample>
<!-- doc-links:end -->
