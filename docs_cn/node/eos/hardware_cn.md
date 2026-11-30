# EOS 内置硬件

<a id="hardware_mock_cn"></a><a id="hardware_mock_cn--hardwaremock-分组"></a><a id="hardwaremock-分组"></a><a id="doc-nodes-eos-hardware-hardwaremock-group"></a>

## hardware/mock 分组

<a id="hardware_mock_cn--arm"></a><a id="arm"></a><a id="hardware_mock_cn--eos-模拟机械臂硬件边界"></a><a id="模拟机械臂硬件边界"></a><a id="doc-nodes-eos-hardware-eos-mock-arm-hardware-boundary"></a>

### 模拟机械臂硬件边界

`eos.hardware.mock.arm@v0.2` 是六关节 Manipulator/Adapter。控制端口与标准机械臂使用同一契约：

| 方向 | 端口 | 精确类型 | 行为 |
| --- | --- | --- | --- |
| 输入 | `command` | `joint_position_command@v0.2` | 接收具名关节的绝对目标位置，仅执行已准入命令 |
| 输出 | `observation` | `arm_monitor_state@v0.2` | 返回当前运行的机械臂观测，控制与观测独立 |

字段、单位、验证与完整示例见[标准关节位置命令][doc:types.hardware.jointpositioncommandv02]。`command` 使用标准 `isos/joint_position_command@v0.2/1.0` 端口契约，输入为命令数据类别。旧 `delta` 输入和特有增量控制载荷不再接受。

该模拟器瞬时设置绝对位置，不模拟速度或轨迹。它不声明或接受 `max_joint_speed_rad_s`，也不提供速度控制端口；需要速度约束的机械臂应使用实现该能力的适配器。

适配器 `mock-arm` 声明六个有序关节、`joint_positions` 能力、健康时序和运动限值。每次运行从零位启动；设置目标位置不会累加。Dispatcher 先验证活动运行与准入，再由 worker 在写入边界复核令牌、关节名、数量、有限数值、健康和位置限值。相同命令 ID 不重复执行；更改载荷的 ID 重用被拒绝。未知释放结果不会自动重试。

演示技能可以在内部根据当前状态计算小幅增量，但在控制端口输出前转换为标准绝对目标。直接标准命令无需先执行按钮演示。Stop 先关闭准入，再停止部件和 worker。采样继续使用现有观测契约；参见[状态池](hardware_cn.md)与 [EOS 控制 API][doc:interfaces.server.eos.eos-demo-arm-activation]。

<a id="hardware_mock_cn--arm-observer"></a><a id="arm-observer"></a><a id="hardware_mock_cn--eoshardwaremockarmobserverv02"></a><a id="eoshardwaremockarm_observerv02"></a>

### eos.hardware.mock.arm_observer@v0.2

<a id="hardware_mock_cn--节点作用"></a><a id="节点作用"></a>
**节点作用：** 独立读取唯一的模拟机械臂采样器。

**输入：** 无图输入。

**输出：** `observation`：`arm_monitor_state@v0.2`，进程内。

<a id="hardware_mock_cn--所有者与生命周期"></a><a id="所有者与生命周期"></a>
**所有者与生命周期：** 观测来源绑定当前运行；此节点不能接纳或移动执行器。

参见 [arm-monitor_cn][doc:interfaces.server.eos.eos-mock-arm-observation]。

<a id="采样设置与健康"></a>

### 采样、设置与健康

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

<a id="hardware_status_cn"></a><a id="硬件状态池"></a><a id="doc-nodes-eos-hardware-hardware-status-pool"></a>

## 硬件状态池

<a id="eoshardwarestatuspoolv02"></a>

### `eos.hardware.status.pool@v0.2`

内置状态池读取节点位于 `eos/hardware/status/<id>`，只属于一个 EOS 实例、机器人和当前运行。它没有图输入。其 `observation` 输出为进程内的 `arm_monitor_state@v0.2`，遵循标准观测契约。输出描述直接状态读取返回的值，不要求图边。首个内置读取节点支持模拟机械臂观测。其他硬件观测类型必须有各自精确注册的输出契约；读取节点不会抹去类型、坐标系或设备身份。

| 设置 | 要求 | 含义 |
| --- | --- | --- |
| `source_node` | 必填字符串 | 同一 EOS 实例中产出数据的硬件节点精确路径。 |
| `source_port` | 必填字符串 | 该节点已声明的观测输出端口。 |
| `max_age_ms` | 可选整数，1–5000；默认 50 | 判定快照新鲜的最大年龄。 |

EOS 独立于读取者采样已声明的硬件生产者，按运行、节点、端口和类型保存最新的已验证观测。读取返回带来源身份和新鲜度的不可变快照，或者明确的不可用或过期结果。旧运行、未声明端口和过期值都不能伪装成新鲜值。多个读取者不会触发额外硬件采样、阻塞采样或争夺快照。Start 清除旧运行状态；Stop 封锁已结束运行的发布和读取。

状态池只读，不授予执行器能力。Dispatcher 准入和 Stop 继续使用其权威检查。自定义图仍可通过处理节点传递观测；硬件状态不依赖该路径。当前[机械臂监视 API][doc:interfaces.server.eos.eos-mock-arm-observation]定义读取封装和拒绝行为。

<a id="时序"></a>
**时序：** 按需读取；本节点没有周期采样器或默认输出频率。配置的生产者控制发布频率。`max_age_ms` 独立限制可接受年龄，读取不推进源序列。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [EOS 内置节点][doc:nodes.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：node/eos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [EOS 内置节点](README_cn.md)
  - [EOS Dispatcher 节点](dispatcher_cn.md)
  - [EOS 推理节点](inference_cn.md)
  - [EOS 接口节点](interface_cn.md)
  - [EOS 资源节点](pool_cn.md)
  - [EOS 演示技能](skill_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.eos.eos-mock-arm-observation]: <../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-mock-arm-observation>
[doc:nodes.eos]: <README_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:types.hardware.armmonitorstatev02]: <../../api/type/hardware_cn.md#doc-types-hardware-armmonitorstatev02>
[doc:types.hardware.jointpositioncommandv02]: <../../api/type/hardware_cn.md#doc-types-hardware-jointpositioncommandv02>
<!-- doc-links:end -->
