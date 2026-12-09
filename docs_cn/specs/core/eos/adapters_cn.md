# EOS 硬件适配器

<a id="general_hardware_cn"></a><a id="general_hardware_cn--eos-通用硬件声明"></a><a id="eos-通用硬件声明"></a><a id="doc-sdk-eos-hardware-general-eos-hardware-declarations"></a>

## EOS 通用硬件声明

下表列出 EOS 能在已验证的软件包贡献中识别的硬件节点类型。当前模拟器演示选择 `island/mujoco-sim@source`；具体可用类型取决于安装的软件包版本及其节点声明。已验证的软件包也可以在 `eos` 核心内声明自己的硬件类型。Linux v2 软件包服务通过运行绑定的服务端点执行，命令经过 EOS Dispatcher 准入。模拟机械臂作为单独的内建适配器提供。

| 软件包节点类型 | 放置路径 | 数据端口 |
| --- | --- | --- |
| `eos.hardware.camera.device@v0.2` | `eos/hardware/camera/<id>` | `image_frame@v0.2` 输出 |
| `eos.hardware.base.device@v0.2` | `eos/hardware/base/<id>` | `base_state@v0.2` 输出；可选的 `base_twist_command@v0.2` 输入 |
| `eos.hardware.manipulator.device@v0.2` | `eos/hardware/manipulator/<id>` | `joint_state@v0.2` 输出；可选的 `joint_position_command@v0.2` 输入 |
| `eos.hardware.base.normalized_axes@v0.2` | `eos/hardware/base/<id>` | `pose_state@v0.2` 输出；可选的 `normalized_axes_command@v0.2` 输入 |
| `eos.hardware.manipulator.normalized_cartesian@v0.2` | `eos/hardware/manipulator/<id>` | `pose_state@v0.2` 输出；可选的归一化轴 `command` 和 `control_mode_command@v0.2` `mode` 输入 |
| `eos.hardware.gripper.binary@v0.2` | `eos/hardware/gripper/<id>` | `gripper_state@v0.2` 输出；可选的 `gripper_binary_command@v0.2` 输入 |
| `eos.hardware.torso.normalized_axes@v0.2` | `eos/hardware/torso/<id>` | 可选的 `normalized_axes_command@v0.2` 输入；不伪造位置输出 |
| [`eos.hardware.gimbal.normalized_axes@v0.2`](#hardware_gimbal_cn) | `eos/hardware/gimbal/<id>` | 可选的 `normalized_axes_command@v0.2` 输入，使用 `pan` 和 `tilt`；不伪造位置输出 |

上表中的躯干与云台配置使用 `normalized_axes_command@v0.2`。[辅助硬件载荷][doc:types.hardware.auxiliary]中的物理单位命令已注册为 Schema，等待节点绑定。将这些载荷用于硬件前，软件包必须声明使用精确数据类型的端口与适配器，EOS 还须支持对应的传递路由和 Dispatcher 准入。

实例指定设备身份与 `node.adapter.type`。由软件包提供的适配器系列还需要准确的 `node.adapter.package` 版本固定值。`node.adapter.settings` 包含由 EOS 验证的系列专有端点字段；软件包服务在此记录声明的服务实例。IsOS 验证版本固定值及进程资源声明。EOS 必须在报告就绪前检查已编译系列、设备类别、端点、进程就绪状态和停止能力。软件包元数据和节点设置不会变成硬件负载字段。底盘或机械臂在没有图生产者连接到命令输入时仍可发布观测。对于已选设备，即使没有连接生产者边，EOS 也会将每个已声明的执行器端口绑定到 Dispatcher；所有者命令 API 可以指定该端口。已选且已验证的 v2 软件包服务执行准入后的命令；未声明端口和不支持的适配器系列仍不可用。适配器或后端不得创建另一条命令路由。Stop 必须先关闭命令准入并使已准入的执行器静止，再退出任何选定的服务子进程。

<a id="general_hardware_cn--通用数据"></a>

**硬件绑定。** 软件包服务硬件节点可以使用稳定的 `hardware_id`，例如 `base-0`。节点所属的 EOS 实例确定机器人命名空间。设备在该机器人的 `hardware` 映射中声明一次。每个条目提供 EOS 实例、精确的适配器软件包 pin、服务实例与适配器识别的私有 `device_id`。节点保留适配器族、软件包和服务声明以及节点级设置。IsOS 核对这些声明与引用，再将设备选择器写入解析后的归属方投影。

IsOS 保留已声明的标识。新建演示草稿时补齐缺少的标识；保存带硬件注册表的图时为新选中的软件包服务设备分配引用。选择同一服务设备的节点可以复用该引用。Check、Apply 和 Run 只读取保存图，不分配标识。没有机器人硬件映射的现有图仍接受节点内的适配器选择器。若同时提供节点级选择器与注册表引用，两者必须一致。工作台显示已绑定节点的引用。如需更改共享绑定，请编辑保存图 JSON 中的注册表。

例如，[MuJoCo 演示图](../../../../config/graph-pool/demo-mujoco.nodes.json)在 `robots.default.hardware` 下使用这个移动底座条目。

```json
{
  "base-0": {
    "eos_instance": "primary",
    "package": {
      "id": "island/mujoco-sim",
      "version": "source"
    },
    "service_instance": "robocasa",
    "device_id": "robocasa/base/mobile-base"
  }
}
```

演示图使用 `base-0` 等机器人内的硬件标识命名快照成员和控制能力。控制能力仍指向准确的 Dispatcher 部件端口。现有保存图保留原有的成员名和能力名。旧版 IsOS 读取器需要节点内的选择器。

Apply 验证所选软件包服务，并将引用及其节点路径记录在不可变的硬件清单中。使用开发选择器 `source` 时，清单保留所选槽位，应用清单记录其已验证回执的摘要。同一 EOS 实例中的多个节点在选择同一服务设备、服务所选设置一致且均获归属方准入时，可以共享一个引用。同一设备只能有一个节点绑定 Dispatcher 命令。软件包已声明摄像头目录时，Apply 验证所选摄像头。其他选择器遵循相应适配器的校验和就绪契约。一个引用解析到不同选择器，或同一服务设备绑定多个引用，都会导致验证失败。`isos node info` 预览所报告的保存修订版中的引用及绑定；该修订版可能与运行中的修订版不同。运行健康、路由和执行器准入仍由 EOS 负责。若别名节点共享一个服务设置条目，提供这些设置的各节点必须明确绑定同一引用。Apply 拒绝在此条目中混用有引用和无引用的节点。

**命令返回。** 硬件端口声明命令输入及设备提供的观测输出。原生适配器通过[私有命令应答][doc:sdk.eos.native-callbacks-and-worker-interface]向 EOS 返回执行结果，调用方通过 Dispatcher 的[共享命令回执][doc:types.hardware.command-receipt]或对应的归属方 API 响应获取结果。

**共享载荷：** 字段、单位、约束与示例见[共享硬件载荷][doc:types.hardware]。

这些类型声明图和载荷契约。Linux `isos_node_v2` 宿主负责观测，只有在 EOS 所有者经 Dispatcher 保留命令后才执行命令，并要求运行绑定的执行器 Stop 证明。IsOS 软件包服务移交为选定服务实例提供私有端点。仅凭声明绝不能使执行器就绪。

对于选定服务，IsOS 将精确软件包版本、`service_instance`、私有端点、代次及配置摘要绑定到运行。EOS 验证选定命令端口与载荷，经 Dispatcher 保留持久命令 ID，再携带私有运行令牌转发一次命令。重复 ID 仅在节点、端口与载荷一致时返回已保存结果；交付结果不明时禁止新命令。Stop 时 EOS 关闭准入，并要求适配器给出运行绑定的 `outcome:"stopped"` 证明，才能报告确认。参见[节点贡献契约][doc:interfaces.server.eos.eos-package-node-contributions]和[软件包检查契约][doc:sdk.package]。

已注册的载荷 Schema 定义必填字段和默认值。位置和速度使用米、弧度、秒及相应速率。`lease_ms` 是正毫秒时长。数值范围、允许的坐标系、关节数量及名称、命令频率和运动限值来自选定的注册类型与设备实例，并非通用硬件常量。EOS 运行时适配器必须拒绝缺失或未知时钟、非有限数值、向量不匹配、图像尺寸无效、未声明坐标系、超出范围的租约及超过描述符上限的负载。这些检查适用于可执行适配器边界；不支持的适配器系列和无效载荷均关闭准入。

端口和边要求完全相同的数据 ID；IsOS 不隐式转换坐标系、单位或编解码器。不同表示需要显式注册的转换器。无效声明或不可用适配器使设置／Run 准入失败并返回所有者诊断，且不得报告就绪。运行时负载失败必须将设备标记为不健康并拒绝样本或命令；执行器 Stop 结果不确定时不得报告成功。这些负载含义参考 ROS 2 [JointState](https://github.com/ros2/common_interfaces/blob/rolling/sensor_msgs/msg/JointState.msg)、[CompressedImage](https://github.com/ros2/common_interfaces/blob/rolling/sensor_msgs/msg/CompressedImage.msg) 和 [REP 103](https://www.ros.org/reps/rep-0103.html) 的 SI 单位与坐标系；不声称兼容 ROS 消息或传输格式。归属的 EOS 适配器必须验证负载语义，Dispatcher 必须在运动前验证目标、限值、截止时间、健康状态和运行围栏。

<a id="载体设置及频率权威"></a>

## 载体、设置及频率权威

每个贡献设备类型的精确已安装 sidecar 拥有端口载体、交付模式、预期 `frequency_hz`、设置 schema 和默认值。请在选定的侧文件中查看采样频率、设备 ID、端点和适配器设置默认值。缺少源频率表示生产频率未指定，不是 0 Hz。设备采样和图交付上限独立。验证软件包后读取所选类型目录中的实际值，并在 Run 前验证实例。载荷字段统一由共享 API 类型目录定义。

<a id="doc-sdk-eos-hardware-direct-only-mock-camera"></a><a id="direct-only-mock-camera"></a><a id="hardware_camera_cn"></a><a id="hardware_camera_cn--hardwarecamera-分组"></a><a id="hardware_camera_cn--device"></a><a id="hardware_camera_cn--eoshardwarecameradevicev02"></a><a id="hardware_camera_cn--节点作用"></a><a id="hardware_camera_cn--所有者与生命周期"></a>

**相机：** 所选服务从配置的数据源生成有效图像帧；相机选择归属设备，不提供执行器输入。仅直接调用的模拟相机要求 frame_id，接受 sample_request，并输出固定 2×2 RGB8 帧。源时钟必须为 monotonic，时间递增，坐标系匹配配置；请求不得来自未来或早于一秒。此处理器不提供物理采集路径。

<a id="hardware_base_cn"></a><a id="hardware_base_cn--hardwarebase-分组"></a><a id="hardware_base_cn--device"></a><a id="hardware_base_cn--eoshardwarebasedevicev02"></a><a id="hardware_base_cn--节点作用"></a><a id="hardware_base_cn--所有者与生命周期"></a><a id="hardware_base_cn--normalized-axes"></a><a id="hardware_base_cn--eoshardwarebasenormalizedaxesv02"></a><a id="hardware_base_cn--节点作用-1"></a><a id="hardware_base_cn--所有者与生命周期-1"></a>

**底盘：** device 形式输出 base_state，可选输入 base_twist_command；normalized_axes 形式输出 pose_state，可选输入 normalized_axes_command。声明分别标识观测坐标系与机体命令坐标系。

<a id="hardware_manipulator_cn"></a><a id="hardware_manipulator_cn--hardwaremanipulator-分组"></a><a id="hardware_manipulator_cn--device"></a><a id="hardware_manipulator_cn--eoshardwaremanipulatordevicev02"></a><a id="hardware_manipulator_cn--节点作用"></a><a id="hardware_manipulator_cn--所有者与生命周期"></a><a id="hardware_manipulator_cn--normalized-cartesian"></a><a id="hardware_manipulator_cn--eoshardwaremanipulatornormalizedcartesianv02"></a><a id="hardware_manipulator_cn--节点作用-1"></a><a id="hardware_manipulator_cn--所有者与生命周期-1"></a>

**机械臂：** device 形式输出 joint_state，可选输入 joint_position_command。IsOS 1.0 命令契约要求正数 max_joint_position_rad；max_joint_speed_rad_s 可省略，声明时必须为正数。旧契约仍要求速度限制；模拟机械臂拒绝无法保证的速度声明。Cartesian 形式输出 pose_state，接受可选归一化轴 command 与 control_mode_command 类型 mode 输入；适配器只接受已声明的模式与坐标系。 声明 `manipulator_joint_and_pose` 的适配器可添加使用 `end_effector_pose_command@v0.1` 的 `pose` 输入，并声明 `end_effector_pose` 运动模式。配置要求正值 `max_end_effector_translation_m`。IsOS 1.0 命令契约中的速度限制为可选项。

<a id="hardware_gripper_cn"></a><a id="hardware_gripper_cn--hardwaregripper-分组"></a><a id="hardware_gripper_cn--binary"></a><a id="hardware_gripper_cn--eoshardwaregripperbinaryv02"></a><a id="hardware_gripper_cn--节点作用"></a><a id="hardware_gripper_cn--所有者与生命周期"></a>

**夹爪：** binary 形式输出 gripper_state，可选输入 gripper_binary_command。EOS 在就绪前检查设备与能力声明。

<a id="hardware_torso_cn"></a><a id="hardware_torso_cn--hardwaretorso-分组"></a><a id="hardware_torso_cn--normalized-axes"></a><a id="hardware_torso_cn--eoshardwaretorsonormalizedaxesv02"></a><a id="hardware_torso_cn--节点作用"></a><a id="hardware_torso_cn--所有者与生命周期"></a>

**躯干：** normalized_axes 形式接受可选 command 输入；适配器未实际提供位置时不得声明位置输出。

<a id="hardware_gimbal_cn"></a>

**云台：** 可选 command 输入使用 normalized_axes_command，轴名恰为 pan 与 tilt。不虚构位置输出；同一 EOS 实例的部件 Dispatcher 可将输入绑定到 gimbal 等部件名。同一运行不能由第二个 Dispatcher 认领此节点。

载荷字段、约束与示例统一见[共享硬件载荷][doc:types.hardware]。

<a id="通用数据"></a><a id="device"></a><a id="eoshardwarecameradevicev02"></a><a id="节点作用"></a><a id="所有者与生命周期"></a><a id="data-payloads"></a><a id="数据负载字段"></a><a id="隔离模拟相机"></a><a id="负载-schema-与有效示例"></a><a id="base--device"></a><a id="eoshardwarebasedevicev02"></a><a id="base--节点作用"></a><a id="base--所有者与生命周期"></a><a id="normalized-axes"></a><a id="eoshardwarebasenormalized_axesv02"></a><a id="节点作用-1"></a><a id="所有者与生命周期-1"></a><a id="base--data-payloads"></a><a id="base--数据负载字段"></a><a id="base--负载-schema-与有效示例"></a><a id="manipulator--device"></a><a id="eoshardwaremanipulatordevicev02"></a><a id="manipulator--节点作用"></a><a id="manipulator--所有者与生命周期"></a><a id="normalized-cartesian"></a><a id="eoshardwaremanipulatornormalized_cartesianv02"></a><a id="manipulator--节点作用-1"></a><a id="manipulator--所有者与生命周期-1"></a><a id="manipulator--data-payloads"></a><a id="manipulator--数据负载字段"></a><a id="manipulator--负载-schema-与有效示例"></a><a id="binary"></a><a id="eoshardwaregripperbinaryv02"></a><a id="gripper--节点作用"></a><a id="gripper--所有者与生命周期"></a><a id="gripper--data-payloads"></a><a id="gripper--数据负载字段"></a><a id="gripper--负载-schema-与有效示例"></a><a id="torso--normalized-axes"></a><a id="eoshardwaretorsonormalized_axesv02"></a><a id="torso--节点作用"></a><a id="torso--所有者与生命周期"></a><a id="torso--负载-schema-与有效示例"></a><a id="eoshardwaregimbalnormalized_axesv02"></a><a id="capture-scheduling"></a>
**采集调度：** 源节点可以公开 `settings.capture_frequency_hz`。EOS 优先使用其注册设置值或注册默认值安排采集，再回退到旧的 `adapter.settings.frequency_hz`；没有该设置声明的节点类型继续使用 adapter 值。这是通用规则，不识别具体相机包。两种形式同时出现时，节点设置具有最终效力。宽、高、JPEG 质量、频率与 observation 准入上限仍可在生产节点调整。

**底盘轴与姿态：** 经验证的 `eos.hardware.base.motion@v0.2` 声明可在 `command` 输入使用 `base_motion_command@v0.1`，并选择 `base_axes_and_posture` 安全适配器。运动模式和能力包括 `normalized_axes` 与 `posture`；轴命令仍遵守声明的速度租期上限。仅接纳显式站立请求。软件包负责 姿态转换执行与设备专用姿态观测；投递回执不证明物理状态已达成。沿用同一 Dispatcher 与 Stop 栅栏。

<a id="doc-sdk-eos-hardware-protobuf-commands"></a>

## Proto 声明的包命令

已验证硬件包可以在执行器输入上显式选择准确的 `contract:{"owner":"isos","id":"<data_type>","version":"1.1"}`。带命名空间的数据类型来自 [Protobuf 包数据类型][doc:sdk.node.protobuf]。声明 `data_class:"command"`、能力及运动模式 `declared_command`，以及匹配设备种类、拥有相同模式并声明 `supports_stop:true` 的包安全适配器。EOS 只接受该指南规定的有界封闭 JSON 子集及版本化命令元数据。软件、相机端口不能声明此载体。既有包验证、native v2 服务交接、准确 Dispatcher part 路由、截止时间、持久去重、抑制及独立的运行绑定 Stop 证明继续适用。

1.1 载体将注册的 JSON 载荷原样交给所选适配器回调。设备协议、内部状态转换和效果观测由适配器负责。EOS 无需增加动作名分支，EI 无需为每个动作增加调用函数。旧 1.0 及更早映射保持原行为，仅有相似 JSON 结构不会自动选择 1.1。这沿用现有命令通道，不新增设备端点，也不表示实现了新的 gRPC 服务。

**Build、Apply、Run 与 Runtime：** Build 编译 Proto，将生成描述符与适配器实现一起打包。Apply 选择准确的已验证包字节，并按[快照节点能力绑定][doc:nodes.eos.interface.statussnapshot-combined-robot-status]经现有 Dispatcher part 将逻辑控制解析到真实命令端口。重复控制 ID、手写 Schema 覆盖、错误 part、未绑定或类型不符的完成证据均拒绝。Run 时 owner 在 worker 启动前，按所选注册表重新解析；manager 要求所选 owner 声明 `protobuf-command-v1`。修改需要重新 Apply。Runtime 导出固定契约及当前观测可用性，再沿既有准入通道发送已验证参数。

解析后的控制包含准确数据类型／版本、注册 Schema 和字节上限、逻辑能力、说明、路由及 `binding_digest`（对描述符、所选目标 profile、Dispatcher 路径、part 端口和前置资源列表计算 SHA-256）。EI 补齐自身调用身份与运行上下文。模型输出不能覆盖路由、端点、凭证、准入角色或完成规则。必须使用当前快照中的视图，磁盘描述符不代表设备在线可执行。注册数据类型检查可看到完整声明，运行快照检查可看到所选绑定。

使用此载体、由服务支持的 native v2 设备，如果 observation 输出已绑定状态池，则按实例声明的 `observation.max_rate_hz` 采样，并受 host 的 1000 Hz 上限约束。这样执行器观测可持续推进，无需 EI 增加专用轮询或动作分支；测量有效性与源时钟仍由适配器负责。

**结果与 Stop：** 适配器投递成功回执与实测效果分开。Context 默认命令模式将匹配的成功回执报告为受理，不验证效果，并允许空的完成检查声明。显式效果验证模式将描述符检查绑定到已准入参数并要求更新的实测证据；空检查不能使该模式合格。对此类控制模型可返回 `checks:[]`。旧任务检查只在旧控制上继续兼容。Stop 仍需要 owner 与适配器证据；取消或传输超时均不证明物理停止。结果未知不自动重放。新载体不新增长操作进度协议、导航资格或急停恢复权限；这些需要所属生命周期契约，恢复仍要求操作员明确确认。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [硬件资源与命令准入][doc:design.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core/eos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [命令准入与分派](dispatcher_cn.md)
  - [网关传输与请求隔离](gateway_cn.md)
  - [硬件工作进程的就绪与关闭](hardware-runtime_cn.md)
  - [硬件适配器选择与采样](hardware_cn.md)
  - [EOS 直接调用节点库](library_cn.md)
  - [硬件节点发现与构造](node-host_cn.md)
  - [EOS 节点与技能 SDK](node-sdk_cn.md)
  - [EOS 池资源与导出节点](pool-sdk_cn.md)
  - [观测存储、租约与新鲜度](pools_cn.md)
  - [推理请求与取消](providers_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos]: <../eos_cn.md>
[doc:interfaces.server.eos.eos-package-node-contributions]: <../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:nodes.eos.interface.statussnapshot-combined-robot-status]: <../../node/eos/interface/egress_cn.md#doc-nodes-eos-interface-statussnapshot-combined-robot-status>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.eos.native-callbacks-and-worker-interface]: <node-sdk_cn.md#doc-sdk-eos-native-callbacks-and-worker-interface>
[doc:sdk.node.protobuf]: <../../../api/node/protobuf_cn.md>
[doc:sdk.package]: <../../../api/package_cn.md>
[doc:types.hardware]: <../../../api/type/hardware_cn.md>
[doc:types.hardware.auxiliary]: <../../../api/type/hardware/auxiliary_cn.md>
[doc:types.hardware.command-receipt]: <../../../api/type/hardware_cn.md#doc-types-hardware-command-receipt>
<!-- doc-links:end -->
