# 模拟硬件

[English][doc:node.eos-hardware.mock:en] | [控制与观测模拟机械臂][doc:nodes.eos.hardware] | [arm](../../../../../crates/eos-builtin-nodes/hardware/mock/arm.rs), [arm_observer](../../../../../crates/eos-builtin-nodes/hardware/mock/arm_observer.rs), [camera](../../../../../crates/eos-builtin-nodes/hardware/mock/camera.rs)

模拟适配器 `mock-arm` 通过 `eos.hardware.mock.arm@v0.2` 接收六个关节的目标位置，`eos.hardware.mock.arm_observer@v0.2` 独立读取机械臂采样器。Rust 直接调用节点 `eos.hardware.mock.camera@v0.2` 生成固定 RGB8 测试图像。

<a id="hardware_mock_cn"></a><a id="hardware_mock_cn--hardwaremock-分组"></a><a id="hardwaremock-分组"></a><a id="doc-nodes-eos-hardware-hardwaremock-group"></a><a id="hardware_mock_cn--arm"></a><a id="arm"></a><a id="hardware_mock_cn--eos-模拟机械臂硬件边界"></a><a id="模拟机械臂硬件边界"></a><a id="doc-nodes-eos-hardware-eos-mock-arm-hardware-boundary"></a><a id="hardware_mock_cn--arm-observer"></a><a id="arm-observer"></a><a id="hardware_mock_cn--eoshardwaremockarmobserverv02"></a><a id="hardware_mock_cn--节点作用"></a><a id="节点作用"></a><a id="hardware_mock_cn--所有者与生命周期"></a><a id="所有者与生命周期"></a><a id="eoshardwaremockarm_observerv02"></a>

## 端口

机械臂和观测器使用进程内 JSON 事件。Dispatcher 将获准命令送入机械臂；观测独立于命令。相机端口只声明直接调用的入参与返回值。

**`command`**（`arm`），输入，须连接 Dispatcher，`joint_position_command@v0.2`\
使用 `isos/joint_position_command@v0.2/1.0` 接收有序、具名的绝对目标。

**`sample`**（`camera`），输入，无图连接，`sample_request@v0.2`\
为直接调用提供采样时钟和坐标系。

**`observation`**（`arm`），输出，采样无需下游连接，`arm_monitor_state@v0.2`\
发布当前运行的机械臂采样结果。

**`observation`**（`arm_observer`），输出，采样无需下游连接，`arm_monitor_state@v0.2`\
独立读取同一采样器；观测器没有图输入。

**`frame`**（`camera`），输出，仅声明，`image_frame@v0.2`\
每次有效调用返回固定 2×2 RGB8 图像。

## 类型

以下 protobuf 文本记法用于展示字段，线上格式由各载荷的 JSON v1 契约定义。 观测示例中的 `null` 表示 JSON 必填的可空字段。

**`command`**（`arm`）, [`joint_position_command@v0.2`][doc:types.hardware.jointpositioncommandv02].

```textproto
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
position_rad: [0.05, -0.04, 0.03, -0.02, 0.01, -0.01]
```

**`sample`**（`camera`）, [`sample_request@v0.2`][doc:types.hardware.camera].

```textproto
source_time_ns: 1000000000
clock: "monotonic"
sequence: 7
frame_id: "camera_optical"
```

**`observation`**（`arm`）, [`arm_monitor_state@v0.2`][doc:types.hardware.armmonitorstatev02].

```textproto
run_id: "run_1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
source_node: "eos/hardware/mock/arm"
sequence: 1
sampled_at_monotonic_ns: 1000000000
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
joint_positions_rad: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
state: "ready"
reason_code: null
```

**`observation`**（`arm_observer`）, [`arm_monitor_state@v0.2`][doc:types.hardware.armmonitorstatev02].

```textproto
run_id: "run_1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
source_node: "eos/hardware/mock/arm_observer"
sequence: 1
sampled_at_monotonic_ns: 1000000000
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
joint_positions_rad: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
state: "ready"
reason_code: null
```

**`frame`**（`camera`）, [`image_frame@v0.2`][doc:types.hardware.imageframev02].

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 7
  frame_id: "camera_optical"
}
width_px: 2
height_px: 2
encoding: "rgb8"
data: "AAECAwQFBgcICQoL"
```

<a id="采样设置与健康"></a><a id="载体与默认配置"></a>

## 限制与安全

机械臂每次运行从六个零位启动。Stop 先关闭运动准入，再停止部件及 worker；样本报告 `stopped`。直接调用相机的 Stop 关闭本地输入。

**`command`**（`arm`）。Dispatcher 验证当前运行及命令。worker 在写入边界复核准入令牌、关节名、数量、有限值、健康及位置限制。配置的位置限制最高 3.14 rad。相同命令 ID 不重复执行；载荷变更后重用 ID 会被拒绝。不确定的释放结果不会自动重试。模拟器即时设置绝对位置。演示技能可以从当前状态计算增量，再转换成标准绝对目标；直接标准命令无需先触发按钮。

**`sample`**（`camera`）。样本必须匹配配置的坐标系，`monotonic` 源时间严格递增，且不能在未来或超过一秒。

**`observation`**（`arm`）。每次获准移动后立即采样。超过新鲜度阈值为 `stale`，非有限值或越界为 `degraded`。这两种状态均阻止运动，直到新的有效样本恢复 `ready`。仅 `ready` 样本包含位置数组。

**`observation`**（`arm_observer`）。沿用机械臂采样器的节奏与健康状态。

**`frame`**（`camera`）。仅按需生成图像。图部署对此节点返回 `isolated_node_graph_runtime_unavailable`。

`mock-arm` 声明六个有序关节和 `joint_positions` 能力。可配置 `sample_interval_ms`（1–1000 ms，默认 10 ms）和 `freshness_timeout_ms`（2–5000 ms，默认 50 ms，至少为采样间隔的两倍）。默认采样节奏为 100 Hz。观测器无设置。相机要求 `frame_id`，无默认值，允许 1–128 个 ASCII 字母、数字、下划线、连字符或句点。未知设置被拒绝。旧 `delta` 端口和专用增量载荷被拒绝。此适配器仅支持即时位置控制，无速度端口、速度限制设置或轨迹保证。

## 链接与验证

核对机械臂命令准入、缓存读取以及直接调用生命周期。 [控制 API][doc:interfaces.server.eos.eos-demo-arm-activation]，[状态池][doc:nodes.eos.hardware.hardware-status-pool]，[观测 API][doc:interfaces.server.eos.eos-mock-arm-observation]，[直接调用库][doc:sdk.eos.library.isolated-eos-node-library]

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.eos.eos-mock-arm-observation]: <../../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-mock-arm-observation>
[doc:node.eos-hardware.mock:en]: <../../../../../docs/specs/node/eos/hardware/mock.md>
[doc:nodes.eos.hardware]: <../hardware_cn.md>
[doc:nodes.eos.hardware.hardware-status-pool]: <status_cn.md#doc-nodes-eos-hardware-hardware-status-pool>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../../core/eos/library_cn.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:types.hardware.armmonitorstatev02]: <../../../../api/type/hardware/manipulator_cn.md#doc-types-hardware-armmonitorstatev02>
[doc:types.hardware.camera]: <../../../../api/type/hardware/camera_cn.md>
[doc:types.hardware.imageframev02]: <../../../../api/type/hardware/camera_cn.md#doc-types-hardware-imageframev02>
[doc:types.hardware.jointpositioncommandv02]: <../../../../api/type/hardware/manipulator_cn.md#doc-types-hardware-jointpositioncommandv02>
<!-- doc-links:end -->
