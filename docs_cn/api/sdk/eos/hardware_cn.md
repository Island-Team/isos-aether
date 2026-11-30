# EOS 硬件适配器

<a id="general_hardware_cn"></a><a id="general_hardware_cn--eos-通用硬件声明"></a><a id="eos-通用硬件声明"></a><a id="doc-sdk-eos-hardware-general-eos-hardware-declarations"></a>

## EOS 通用硬件声明

下列前七种类型由 MuJoCo 0.2.2 候选软件包声明；云台类型是供 RoboCasa 使用的软件包贡献候选节点。它们都不是 EOS 内建注册。已验证的软件包可以在 `eos` 核心内声明自有硬件类型并选择层和分组名称。EOS 保留共享负载模式及安全检查。当前 Linux v2 软件包服务路径仅在 IsOS 验证精确软件包并注入运行绑定的服务端点后执行选定节点；命令必须经 EOS Dispatcher 准入并使用持久身份。模拟机械臂适配器保留内建类型和负载。

| 软件包候选类型 | 放置路径 | 数据端口 |
| --- | --- | --- |
| `eos.hardware.camera.device@v0.2` | `eos/hardware/camera/<id>` | `image_frame@v0.2` 输出 |
| `eos.hardware.base.device@v0.2` | `eos/hardware/base/<id>` | `base_state@v0.2` 输出；可选的 `base_twist_command@v0.2` 输入 |
| `eos.hardware.manipulator.device@v0.2` | `eos/hardware/manipulator/<id>` | `joint_state@v0.2` 输出；可选的 `joint_position_command@v0.2` 输入 |
| `eos.hardware.base.normalized_axes@v0.2` | `eos/hardware/base/<id>` | `pose_state@v0.2` 输出；可选的 `normalized_axes_command@v0.2` 输入 |
| `eos.hardware.manipulator.normalized_cartesian@v0.2` | `eos/hardware/manipulator/<id>` | `pose_state@v0.2` 输出；可选的归一化轴 `command` 和 `control_mode_command@v0.2` `mode` 输入 |
| `eos.hardware.gripper.binary@v0.2` | `eos/hardware/gripper/<id>` | `gripper_state@v0.2` 输出；可选的 `gripper_binary_command@v0.2` 输入 |
| `eos.hardware.torso.normalized_axes@v0.2` | `eos/hardware/torso/<id>` | 可选的 `normalized_axes_command@v0.2` 输入；不伪造位置输出 |
| [`eos.hardware.gimbal.normalized_axes@v0.2`](#hardware_gimbal_cn) | `eos/hardware/gimbal/<id>` | 可选的 `normalized_axes_command@v0.2` 输入，使用 `pan` 和 `tilt`；不伪造位置输出 |

实例指定设备身份与 `node.adapter.type`。由软件包提供的适配器系列还需要准确的 `node.adapter.package` 版本固定值。`node.adapter.settings` 包含由 EOS 验证的系列专有端点字段；软件包服务在此记录声明的服务实例。IsOS 验证版本固定值及进程资源声明。EOS 必须在报告就绪前检查已编译系列、设备类别、端点、进程就绪状态和停止能力。软件包元数据和节点设置不会变成硬件负载字段。底盘或机械臂在没有图生产者连接到命令输入时仍可发布观测。对于已选设备，即使没有连接生产者边，EOS 也会将每个已声明的执行器端口绑定到 Dispatcher；所有者命令 API 可以指定该端口。已选且已验证的 v2 软件包服务执行准入后的命令；未声明端口和不支持的适配器系列仍不可用。适配器或后端不得创建另一条命令路由。Stop 必须先关闭命令准入并使已准入的执行器静止，再退出任何选定的服务子进程。

<a id="general_hardware_cn--通用数据"></a>

**共享载荷：** 字段、单位、约束与示例见[共享硬件载荷][doc:types.hardware]。

这些类型声明图和载荷契约。Linux `isos_node_v2` 宿主负责观测，只有在 EOS 所有者经 Dispatcher 保留命令后才执行命令，并要求运行绑定的执行器 Stop 证明。IsOS 软件包服务移交为选定服务实例提供私有端点。仅凭声明绝不能使执行器就绪。

对于选定服务，IsOS 将精确软件包版本、`service_instance`、私有端点、代次及配置摘要绑定到运行。EOS 验证选定命令端口与载荷，经 Dispatcher 保留持久命令 ID，再携带私有运行令牌转发一次命令。重复 ID 仅在节点、端口与载荷一致时返回已保存结果；交付结果不明时禁止新命令。Stop 时 EOS 关闭准入，并要求适配器给出运行绑定的 `outcome:"stopped"` 证明，才能报告确认。参见[节点贡献契约][doc:interfaces.server.eos.eos-package-node-contributions]和[软件包检查契约][doc:sdk.package]。

所列负载字段均为必填；缺失字段没有默认值。位置和速度使用米、弧度、秒及相应速率。`lease_ms` 是正毫秒时长。数值范围、允许的坐标系、关节数量及名称、命令频率和运动限值来自选定的注册类型与设备实例，并非通用硬件常量。EOS 运行时适配器必须拒绝缺失或未知时钟、非有限数值、向量不匹配、图像尺寸无效、未声明坐标系、超出范围的租约及超过描述符上限的负载。这些检查适用于可执行适配器边界；不支持的适配器系列和无效载荷均关闭准入。

端口和边要求完全相同的数据 ID；IsOS 不隐式转换坐标系、单位或编解码器。不同表示需要显式注册的转换器。无效声明或不可用适配器使设置／Run 准入失败并返回所有者诊断，且不得报告就绪。运行时负载失败必须将设备标记为不健康并拒绝样本或命令；执行器 Stop 结果不确定时不得报告成功。这些负载含义参考 ROS 2 [JointState](https://github.com/ros2/common_interfaces/blob/rolling/sensor_msgs/msg/JointState.msg)、[CompressedImage](https://github.com/ros2/common_interfaces/blob/rolling/sensor_msgs/msg/CompressedImage.msg) 和 [REP 103](https://www.ros.org/reps/rep-0103.html) 的 SI 单位与坐标系；不声称兼容 ROS 消息或传输格式。归属的 EOS 适配器必须验证负载语义，Dispatcher 必须在运动前验证目标、限值、截止时间、健康状态和运行围栏。

<a id="载体设置及频率权威"></a>

## 载体、设置及频率权威

每个贡献设备类型的精确已安装 sidecar 拥有端口载体、交付模式、预期 `frequency_hz`、设置 schema 和默认值。下列名称属于软件包候选类型，因此 EOS 不为其定义通用采样频率、设备 ID、端点或适配器设置默认值。缺少源频率表示生产频率未指定，不是 0 Hz。设备采样和图交付上限独立。验证软件包后读取所选类型目录中的实际值，并在 Run 前验证实例。载荷字段统一由共享 API 类型目录定义。

<a id="doc-sdk-eos-hardware-direct-only-mock-camera"></a><a id="direct-only-mock-camera"></a><a id="hardware_camera_cn"></a><a id="hardware_camera_cn--hardwarecamera-分组"></a><a id="hardware_camera_cn--device"></a><a id="hardware_camera_cn--eoshardwarecameradevicev02"></a><a id="hardware_camera_cn--节点作用"></a><a id="hardware_camera_cn--所有者与生命周期"></a>

**相机：** 所选服务从配置的数据源生成有效图像帧；相机选择归属设备，不提供执行器输入。仅直接调用的模拟相机要求 frame_id，接受 sample_request，并输出固定 2×2 RGB8 帧。源时钟必须为 monotonic，时间递增，坐标系匹配配置；请求不得来自未来或早于一秒。此处理器不提供物理采集路径。

<a id="hardware_base_cn"></a><a id="hardware_base_cn--hardwarebase-分组"></a><a id="hardware_base_cn--device"></a><a id="hardware_base_cn--eoshardwarebasedevicev02"></a><a id="hardware_base_cn--节点作用"></a><a id="hardware_base_cn--所有者与生命周期"></a><a id="hardware_base_cn--normalized-axes"></a><a id="hardware_base_cn--eoshardwarebasenormalizedaxesv02"></a><a id="hardware_base_cn--节点作用-1"></a><a id="hardware_base_cn--所有者与生命周期-1"></a>

**底盘：** device 形式输出 base_state，可选输入 base_twist_command；normalized_axes 形式输出 pose_state，可选输入 normalized_axes_command。声明分别标识观测坐标系与机体命令坐标系。

<a id="hardware_manipulator_cn"></a><a id="hardware_manipulator_cn--hardwaremanipulator-分组"></a><a id="hardware_manipulator_cn--device"></a><a id="hardware_manipulator_cn--eoshardwaremanipulatordevicev02"></a><a id="hardware_manipulator_cn--节点作用"></a><a id="hardware_manipulator_cn--所有者与生命周期"></a><a id="hardware_manipulator_cn--normalized-cartesian"></a><a id="hardware_manipulator_cn--eoshardwaremanipulatornormalizedcartesianv02"></a><a id="hardware_manipulator_cn--节点作用-1"></a><a id="hardware_manipulator_cn--所有者与生命周期-1"></a>

**机械臂：** device 形式输出 joint_state，可选输入 joint_position_command。IsOS 1.0 命令契约要求正数 max_joint_position_rad；max_joint_speed_rad_s 可省略，声明时必须为正数。旧契约仍要求速度限制；模拟机械臂拒绝无法保证的速度声明。Cartesian 形式输出 pose_state，接受可选归一化轴 command 与 control_mode_command 类型 mode 输入；适配器只接受已声明的模式与坐标系。

<a id="hardware_gripper_cn"></a><a id="hardware_gripper_cn--hardwaregripper-分组"></a><a id="hardware_gripper_cn--binary"></a><a id="hardware_gripper_cn--eoshardwaregripperbinaryv02"></a><a id="hardware_gripper_cn--节点作用"></a><a id="hardware_gripper_cn--所有者与生命周期"></a>

**夹爪：** binary 形式输出 gripper_state，可选输入 gripper_binary_command。EOS 在就绪前检查设备与能力声明。

<a id="hardware_torso_cn"></a><a id="hardware_torso_cn--hardwaretorso-分组"></a><a id="hardware_torso_cn--normalized-axes"></a><a id="hardware_torso_cn--eoshardwaretorsonormalizedaxesv02"></a><a id="hardware_torso_cn--节点作用"></a><a id="hardware_torso_cn--所有者与生命周期"></a>

**躯干：** normalized_axes 形式接受可选 command 输入；适配器未实际提供位置时不得声明位置输出。

<a id="hardware_gimbal_cn"></a>

**云台：** 可选 command 输入使用 normalized_axes_command，轴名恰为 pan 与 tilt。不虚构位置输出；同一 EOS 实例的部件 Dispatcher 可将输入绑定到 gimbal 等部件名。同一运行不能由第二个 Dispatcher 认领此节点。

载荷字段、约束与示例统一见[共享硬件载荷][doc:types.hardware]。

<a id="通用数据"></a><a id="device"></a><a id="eoshardwarecameradevicev02"></a><a id="节点作用"></a><a id="所有者与生命周期"></a><a id="data-payloads"></a><a id="数据负载字段"></a><a id="隔离模拟相机"></a><a id="负载-schema-与有效示例"></a><a id="base--device"></a><a id="eoshardwarebasedevicev02"></a><a id="base--节点作用"></a><a id="base--所有者与生命周期"></a><a id="normalized-axes"></a><a id="eoshardwarebasenormalized_axesv02"></a><a id="节点作用-1"></a><a id="所有者与生命周期-1"></a><a id="base--data-payloads"></a><a id="base--数据负载字段"></a><a id="base--负载-schema-与有效示例"></a><a id="manipulator--device"></a><a id="eoshardwaremanipulatordevicev02"></a><a id="manipulator--节点作用"></a><a id="manipulator--所有者与生命周期"></a><a id="normalized-cartesian"></a><a id="eoshardwaremanipulatornormalized_cartesianv02"></a><a id="manipulator--节点作用-1"></a><a id="manipulator--所有者与生命周期-1"></a><a id="manipulator--data-payloads"></a><a id="manipulator--数据负载字段"></a><a id="manipulator--负载-schema-与有效示例"></a><a id="binary"></a><a id="eoshardwaregripperbinaryv02"></a><a id="gripper--节点作用"></a><a id="gripper--所有者与生命周期"></a><a id="gripper--data-payloads"></a><a id="gripper--数据负载字段"></a><a id="gripper--负载-schema-与有效示例"></a><a id="torso--normalized-axes"></a><a id="eoshardwaretorsonormalized_axesv02"></a><a id="torso--节点作用"></a><a id="torso--所有者与生命周期"></a><a id="torso--负载-schema-与有效示例"></a><a id="eoshardwaregimbalnormalized_axesv02"></a><a id="capture-scheduling"></a>
**采集调度：** 源节点可以公开 `settings.capture_frequency_hz`。EOS 优先使用其注册设置值或注册默认值安排采集，再回退到旧的 `adapter.settings.frequency_hz`；没有该设置声明的节点类型继续使用 adapter 值。这是通用规则，不识别具体相机包。两种形式同时出现时，节点设置具有最终效力。宽、高、JPEG 质量、频率与 observation 准入上限仍可在生产节点调整。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [EOS 节点与技能 SDK][doc:sdk.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/sdk/eos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [EOS 直接调用节点库](library_cn.md)
  - [EOS 池资源与导出节点](pools_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-package-node-contributions]: <../../server/eos_cn.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.eos]: <../eos_cn.md>
[doc:sdk.package]: <../package_cn.md>
[doc:types.hardware]: <../../type/hardware_cn.md>
<!-- doc-links:end -->
