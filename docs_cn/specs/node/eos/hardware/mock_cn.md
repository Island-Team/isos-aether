# Mock 硬件节点

[English][doc:node.eos-hardware.mock:en] | [控制与观测模拟机械臂][doc:nodes.eos.hardware] > Mock 硬件节点

**节点声明** [`arm`](../../../../../crates/eos-builtin-nodes/hardware/mock/arm.rs)、[`arm_observer`](../../../../../crates/eos-builtin-nodes/hardware/mock/arm_observer.rs)、[`camera`](../../../../../crates/eos-builtin-nodes/hardware/mock/camera.rs)

模拟机械臂提供独立的控制和观测路径。机械臂接收关节目标，观测节点读取独立的机械臂采样器。

<a id="hardware_mock_cn"></a><a id="hardware_mock_cn--hardwaremock-分组"></a><a id="hardwaremock-分组"></a><a id="doc-nodes-eos-hardware-hardwaremock-group"></a><a id="hardware_mock_cn--arm"></a><a id="arm"></a><a id="hardware_mock_cn--eos-模拟机械臂硬件边界"></a><a id="模拟机械臂硬件边界"></a><a id="doc-nodes-eos-hardware-eos-mock-arm-hardware-boundary"></a>

## 模拟机械臂硬件边界

`eos.hardware.mock.arm@v0.2` 是六关节 Manipulator/Adapter。控制端口与标准机械臂使用同一契约：

| 方向 | 端口 | 精确类型 | 行为 |
| --- | --- | --- | --- |
| 输入 | `command` | `joint_position_command@v0.2` | 接收具名关节的绝对目标位置，仅执行已准入命令 |
| 输出 | `observation` | `arm_monitor_state@v0.2` | 返回当前运行的机械臂观测，控制与观测独立 |

字段、单位、验证与完整示例见[标准关节位置命令][doc:types.hardware.jointpositioncommandv02]。`command` 使用标准 `isos/joint_position_command@v0.2/1.0` 端口契约，输入为命令数据类别。旧 `delta` 输入和特有增量控制载荷不再接受。

该模拟器瞬时设置绝对位置，不模拟速度或轨迹。它不声明或接受 `max_joint_speed_rad_s`，也不提供速度控制端口；需要速度约束的机械臂应使用实现该能力的适配器。

适配器 `mock-arm` 声明六个有序关节、`joint_positions` 能力、健康时序和运动限值。每次运行从零位启动；设置目标位置不会累加。Dispatcher 先验证活动运行与准入，再由 worker 在写入边界复核令牌、关节名、数量、有限数值、健康和位置限值。相同命令 ID 不重复执行；更改载荷的 ID 重用被拒绝。未知释放结果不会自动重试。

演示技能可以在内部根据当前状态计算小幅增量，但在控制端口输出前转换为标准绝对目标。直接标准命令无需先执行按钮演示。Stop 先关闭准入，再停止部件和 worker。采样继续使用现有观测契约；参见[状态池][doc:nodes.eos.hardware.hardware-status-pool]与 [EOS 控制 API][doc:interfaces.server.eos.eos-demo-arm-activation]。

<a id="hardware_mock_cn--arm-observer"></a><a id="arm-observer"></a><a id="hardware_mock_cn--eoshardwaremockarmobserverv02"></a><a id="eoshardwaremockarm_observerv02"></a>

## eos.hardware.mock.arm_observer@v0.2

<a id="hardware_mock_cn--节点作用"></a><a id="节点作用"></a>
**节点作用：** 独立读取唯一的模拟机械臂采样器。

**输入：** 无图输入。

**输出：** `observation`：`arm_monitor_state@v0.2`，进程内。

<a id="hardware_mock_cn--所有者与生命周期"></a><a id="所有者与生命周期"></a>
**所有者与生命周期：** 观测来源绑定当前运行；此节点不能接纳或移动执行器。

参见 [arm-monitor_cn][doc:interfaces.server.eos.eos-mock-arm-observation]。

<a id="采样设置与健康"></a>

## 采样、设置与健康

可选的高级节点设置默认值为：

```json
{
  "sample_interval_ms": 10,
  "freshness_timeout_ms": 50
}
```

`sample_interval_ms` 允许 1–1000 ms（10 ms 对应 100 Hz）；`freshness_timeout_ms` 允许 2–5000 ms，且必须至少为采样间隔的两倍。模拟机械臂按该间隔采样并验证六个关节。初始样本为六个零；每次准入的运动更新关节后立即采样。样本超过配置的新鲜度阈值时进入 `stale`；关节值非有限数或越界进入 `degraded`。两种状态都阻止运动，直到新的有效样本恢复 `ready`。Stop 关闭运动准入并报告 `stopped`。仅 `ready` 观测包含位置数组。

<a id="载体与默认配置"></a>
**载体与默认配置：** 机械臂命令和观测端口采用 `in_process` 和注册的 JSON 载荷。`command` 为命令类，`observation` 为观测类。观察器不声明设置或独立采样频率：它读取机械臂采样器。未知设置拒绝。配置位置限制最大 3.14 rad；瞬时位置 mock 不承诺速度或轨迹。观测 schema 与非 ready 状态省略规则见[机械臂监控状态][doc:types.hardware.armmonitorstatev02]。

## 直接调用的 Mock 相机

`eos.hardware.mock.camera@v0.2` 每次接受直接调用时生成固定的 2×2 RGB8 夹具图像。输入 `sample` 携带 `sample_request@v0.2`，输出 `frame` 携带 `image_frame@v0.2`。调用方必须设置 `frame_id`，长度为 1–128 字符，只允许 ASCII 字母、数字、下划线、连字符或点。该设置无默认值。请求必须匹配此坐标系，单调时钟上的源时间必须严格递增，样本最多早于当前时间一秒。该节点无周期定时器。

该节点使用 Rust 直接调用宿主。图部署拒绝此类型，诊断为 `isolated_node_graph_runtime_unavailable`。停止会关闭本地输入。[直接调用的时序与生命周期][doc:sdk.eos.library.isolated-eos-node-library]

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.eos.eos-mock-arm-observation]: <../../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-mock-arm-observation>
[doc:node.eos-hardware.mock:en]: <../../../../../docs/specs/node/eos/hardware/mock.md>
[doc:nodes.eos.hardware]: <../hardware_cn.md>
[doc:nodes.eos.hardware.hardware-status-pool]: <status_cn.md#doc-nodes-eos-hardware-hardware-status-pool>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../../core/eos/library_cn.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:types.hardware.armmonitorstatev02]: <../../../../api/type/hardware/manipulator_cn.md#doc-types-hardware-armmonitorstatev02>
[doc:types.hardware.jointpositioncommandv02]: <../../../../api/type/hardware/manipulator_cn.md#doc-types-hardware-jointpositioncommandv02>
<!-- doc-links:end -->
