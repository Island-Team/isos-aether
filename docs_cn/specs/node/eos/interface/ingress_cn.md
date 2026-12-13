# EOS 入口节点

[English][doc:node.eos-interface.ingress:en] | [接收命令并导出 EOS 观测][doc:nodes.eos.interface] > EOS 入口节点

**节点声明** [`trigger`](../../../../../crates/eos-builtin-nodes/interface/ingress/trigger.rs)、[`command_event`](../../../../../crates/eos-builtin-nodes/interface/ingress/command_event.rs)、[`camera_control`](../../../../../crates/eos-builtin-nodes/interface/ingress/camera_control.rs)

EOS 通过输入节点接收激活、类型化命令和虚拟相机控制。各节点在对应输入声明的路由上准入事件。

<a id="interface_ingress_cn"></a><a id="interface_ingress_cn--interfaceingress-分组"></a><a id="interfaceingress-分组"></a><a id="interface_ingress_cn--trigger"></a><a id="trigger"></a><a id="interface_ingress_cn--eosinterfaceingresstriggerv02"></a><a id="eosinterfaceingresstriggerv02"></a>

## eos.interface.ingress.trigger@v0.2

<a id="interface_ingress_cn--节点作用"></a><a id="节点作用"></a>
**节点作用：** 接收带运行围栏的 EI 激活桥接。

**输入：** `activation`：`button_activation@v0.2`，EI Unix socket。

**输出：** `activation`：`button_activation@v0.2`，进程内。

<a id="interface_ingress_cn--所有者与生命周期"></a><a id="所有者与生命周期"></a>
**所有者与生命周期：** EOS 所有者检查当前运行身份后，才把事件转发至本地演示链。

参见 [arm-control_cn][doc:interfaces.server.eos.eos-demo-arm-activation]。

<a id="schema设置及时序"></a>

## Schema、设置及时序

EOS 接收[按钮激活载荷][doc:types.button-activation]，运行 ID、修订与源路径由传输信封携带。输入载体为 `unix_socket`，输出载体为 `in_process`，数据类别为 `event`，载荷编码为注册的 JSON。本节点不声明设置或周期频率；在事件到达且已准入时转发。断开的输入不会生成激活。

<a id="command"></a><a id="eosinterfaceingresscommandv02"></a><a id="doc-nodes-eos-interface-eosinterfaceingresscommandv02"></a>

## eos.interface.ingress.command_event@v0.2

两个 `command` 端口均使用 `robot_command@v0.2`；入口保留 `event_id` 并连接 `eos.dispatcher.parts.control_event@v0.2`。

此可执行 EOS SDK 节点通过带运行围栏的 Unix 载体接收 EI 命令桥的 `command: robot_command@v0.2`，校验信封后，从进程内 `command` 输出发布相同命令。该输出连接所选 Dispatcher 的 `request` 输入。入口不调用 Dispatcher 准入，也不输出回执。在 System 2 中，将 `ei.bridge.command.execute@v0.2` 的 `command` 输出连接到提供状态快照的同一 EOS 实例的命令入口。Execute 读取 Dispatcher 保留的回执，无需回传边。

共享命令包含 `op`、`event_id` 和 owner 本地 `dispatcher` 路径。`op: command` 还指定 `node`、`port`、`part_port` 及硬件命令原始类型的 `payload`。可选 `data_type` 必须与硬件端口一致。`op: stop` 通过相同图路径请求指定 Dispatcher Stop。精确字段与边界由共享 schema 定义。

| 设置 | 默认值 | 行为 |
| --- | --- | --- |
| `dispatcher` | 必填 | 预期的 owner 本地 Dispatcher 目标，例如 `eos/dispatcher/parts/control`；须同时匹配命令信封和所连接的 Dispatcher。 |
| `max_command_bytes` | 32768 | 信封序列化字节上限，可调整范围为 256 至 32768。 |

采用事件驱动，每个有效输入仅发布一次，不自动重试。输入使用 `unix_socket`，输出使用 `in_process`，两者使用相同的标准事件载荷与契约。schema、目标或字节上限不匹配时，在发布前拒绝。转发成功不表示准入或运动成功。跨核心载体受 owner 的运行标识和图版本围栏约束。Run Stop 关闭本节点发布；指定硬件 Stop 通过显式 `op: stop` 命令由 Dispatcher 准入。

<a id="camera_control"></a><a id="eosinterfaceingresscamera_controlv02"></a>

## eos.interface.ingress.camera_control@v0.2

EOS owner 承载此虚拟相机载体。必填 `control` 输入通过 `unix_socket` 接收显式连接的 `isos.ui.control.camera@v0.2` 节点发出的 `camera_control@v0.1` 事件；进程内 `control` 输出仅连接相机可选的软件 `control` 输入。两端使用统一的 `isos` / `camera_control@v0.1` / `0.1` 契约。[共享 schema](../../../../../contract/foundation/schemas/node/camera_control.v0.1.schema.json) 定义获取、绝对姿态和释放的字段与边界；运行、修订、源和入口路径属于传输信封，不进入该载荷。

本节点没有设置或周期频率。owner 在执行载体和相机输入适配器前，验证完整声明的控制链及所选包服务功能。单独的只读相机监视节点不授予控制权限。会话、序号、30 Hz 更新上限及空闲过期遵循[相机服务契约][doc:interfaces.server.isos.post-apiisosv1visioncontrol]。无效载荷、外部路径或过期会话在发布或服务副作用前拒绝。Stop 关闭准入并清除租约，保留最后确认的旁观相机姿态。此路径不提交执行器命令，也不修改机器人传感器姿态。

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.isos.post-apiisosv1visioncontrol]: <../../../../api/server/isos_cn.md#doc-interfaces-server-isos-post-apiisosv1visioncontrol>
[doc:node.eos-interface.ingress:en]: <../../../../../docs/specs/node/eos/interface/ingress.md>
[doc:nodes.eos.interface]: <../interface_cn.md>
[doc:types.button-activation]: <../../../../api/type/descriptors_cn.md#doc-types-button-activation>
<!-- doc-links:end -->
