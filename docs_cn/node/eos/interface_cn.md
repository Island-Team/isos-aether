# EOS 接口节点

<a id="interface_ingress_cn"></a><a id="interface_ingress_cn--interfaceingress-分组"></a><a id="interfaceingress-分组"></a>

## interface/ingress 分组

<a id="interface_ingress_cn--trigger"></a><a id="trigger"></a><a id="interface_ingress_cn--eosinterfaceingresstriggerv02"></a><a id="eosinterfaceingresstriggerv02"></a>

### eos.interface.ingress.trigger@v0.2

<a id="interface_ingress_cn--节点作用"></a><a id="节点作用"></a>
**节点作用：** 接收带运行围栏的 EI 激活桥接。

**输入：** `activation`：`button_activation@v0.2`，EI Unix socket。

**输出：** `activation`：`button_activation@v0.2`，进程内。

<a id="interface_ingress_cn--所有者与生命周期"></a><a id="所有者与生命周期"></a>
**所有者与生命周期：** EOS 所有者检查当前运行身份后，才把事件转发至本地演示链。

参见 [arm-control_cn][doc:interfaces.server.eos.eos-demo-arm-activation]。

<a id="schema设置及时序"></a>

### Schema、设置及时序

`activation` 承载按钮激活对象：必需的 `event_id`（有界字符串）和 `kind`（精确为 `activate`）；[按钮契约][doc:nodes.isos.ui.input]拥有共享验证。运行 ID、修订与源路径属于传输准入字段，不是激活载荷附加字段。输入载体为 `unix_socket`，输出载体为 `in_process`，数据类别为 `event`，载荷编码为注册的 JSON。本节点不声明设置或周期频率；在事件到达且已准入时转发。断开的输入不会生成激活。

<a id="command"></a><a id="eosinterfaceingresscommandv02"></a><a id="doc-nodes-eos-interface-eosinterfaceingresscommandv02"></a>

### eos.interface.ingress.command@v0.2

此可执行 EOS SDK 节点通过带运行围栏的 Unix 载体接收 EI 命令桥的 `command: robot_command@v0.1`，校验信封后，从进程内 `command` 输出发布相同命令。该输出连接所选 Dispatcher 的 `request` 输入。入口不调用 Dispatcher 准入，也不输出回执；Dispatcher 独立的 `receipt` 输出将实际准入结果返回 EI 上下文。

共享命令包含 `op`、`command_id` 和 owner 本地 `dispatcher` 路径。`op: command` 还指定 `node`、`port`、`part_port` 及硬件命令原始类型的 `payload`。可选 `data_type` 必须与硬件端口一致。`op: stop` 通过相同图路径请求指定 Dispatcher Stop。精确字段与边界由共享 schema 定义。

| 设置 | 默认值 | 行为 |
| --- | --- | --- |
| `dispatcher` | 必填 | 预期的 owner 本地 Dispatcher 目标，例如 `eos/dispatcher/parts/control`；须同时匹配命令信封和所连接的 Dispatcher。 |
| `max_command_bytes` | 32768 | 信封序列化字节上限，可调整范围为 256 至 32768。 |

采用事件驱动，每个有效输入仅发布一次，不自动重试。输入使用 `unix_socket`，输出使用 `in_process`，两者使用相同的标准事件载荷与契约。schema、目标或字节上限不匹配时，在发布前拒绝。转发成功不表示准入或运动成功。跨核心载体受 owner 的运行标识和图版本围栏约束。Run Stop 关闭本节点发布；指定硬件 Stop 通过显式 `op: stop` 命令由 Dispatcher 准入。

<a id="camera_control"></a><a id="eosinterfaceingresscamera_controlv02"></a>

### eos.interface.ingress.camera_control@v0.2

EOS owner 承载此虚拟相机载体。必填 `control` 输入通过 `unix_socket` 接收显式连接的 `isos.ui.control.camera@v0.2` 节点发出的 `camera_control@v0.1` 事件；进程内 `control` 输出仅连接相机可选的软件 `control` 输入。两端使用统一的 `isos` / `camera_control@v0.1` / `0.1` 契约。[共享 schema](../../../contract/schemas/node/camera_control.v0.1.schema.json) 定义获取、绝对姿态和释放的字段与边界；运行、修订、源和入口路径属于传输信封，不进入该载荷。

本节点没有设置或周期频率。owner 在执行载体和相机输入适配器前，验证完整声明的控制链及所选包服务功能。单独的只读相机监视节点不授予控制权限。会话、序号、30 Hz 更新上限及空闲过期遵循[相机服务契约][doc:interfaces.server.isos.post-apiisosv1visioncontrol]。无效载荷、外部路径或过期会话在发布或服务副作用前拒绝。Stop 关闭准入并清除租约，保留最后确认的旁观相机姿态。此路径不提交执行器命令，也不修改机器人传感器姿态。

<a id="interface_egress_cn"></a><a id="interface_egress_cn--interfaceegress-分组"></a><a id="interfaceegress-分组"></a>

## interface/egress 分组

<a id="interface_egress_cn--vision"></a><a id="vision"></a><a id="interface_egress_cn--eos-v2-vision-接口"></a><a id="eos-v2-vision-接口"></a><a id="interface_egress_cn--图中的-vision-传输图-021"></a><a id="图中的-vision-传输图-031"></a><a id="interface_egress_cn--camera-flow"></a><a id="camera-flow"></a><a id="interface_egress_cn--eosinterfaceegressvisionflowv02"></a><a id="eosinterfaceegresscamera_flowv02"></a><a id="interface_egress_cn--节点作用-1"></a><a id="interface_egress_cn--所有者与生命周期-1"></a><a id="doc-nodes-eos-interface-eosinterfaceegresscameraflowv02"></a>

### eos.interface.egress.camera_flow@v0.2

| 方向／端口 | 类型 | 载体／交付 | 必需 |
| --- | --- | --- | --- |
| 输入 frame | image_frame@v0.2 | in_process / event | 是 |
| 输出 frame | image_frame@v0.2 | unix_socket / stream | 否 |

相机拥有服务及设备选择。Apply 和 Run 要求相机显式连接此传输节点，并具有已准入的 IsOS Monitor 路由。仅转发声明来源和活动运行的画面，Stop 关闭流。推送通道接受 JPEG；[图像类型][doc:types.hardware.imageframev02]中的其他编码不自动获得二进制订阅路由。

**时序：** 本节点没有设置或独立默认采集频率。在生产者配置采集，在接收端口配置交付上限。[EOS 订阅契约][doc:interfaces.server.eos.camera-frame-subscription]拥有私有封装、准入与上限，[IsOS][doc:interfaces.server.isos.vision-bindings-and-websocket-frames]拥有浏览器交付。

<a id="status_snapshot--组合机器人状态"></a><a id="doc-nodes-eos-interface-statussnapshot-combined-robot-status"></a>

### status_snapshot — 组合机器人状态

`eos.interface.egress.status_snapshot@v0.2` 没有图输入，只有一个 `snapshot` 输出（`robot_snapshot@v0.1`，Unix socket 事件 observation）。将 1–16 个命名 `resources` 绑定到已注册状态池；资源名成为稳定成员 ID。Core 池存储组合最新已准入值；接口不采集、不推进仿真、不推理、不驱动执行器。既有 `pool.ingest.writer` 保持兼容；池直接绑定硬件输出就已执行数据摄入，无需额外图节点。

`settings.capabilities` 是有界对象，描述已准入机器人控制、物理单位、坐标系、正方向及 Dispatcher 绑定。它只提供上下文，命令仍由 EOS Dispatcher 准入。应从所选已验证硬件/控制器契约填充，不能根据字段名猜测方向。`settings.min_members` 为非负整数，默认 1，不得超过资源数。缺失、不可用或过期成员被省略，并附逐成员诊断；其余成员仍可使用。零允许仅诊断快照。成员保留完整类型化源载荷与源时钟、游标、来源标识和接收年龄；接收年龄不能证明测量年龄。

`settings.warmup` 可设置 `required_members`（已准入资源 ID 数组）与 `timeout_ms`（0–60000，默认 0）。截止前所需成员未齐时，以 `pool_snapshot_warming_up` 抑制局部快照；所有者不会阻塞控制通道等待传感器。截止后按 `min_members` 导出可用成员。资源 `max_age_ms` 独立设置新鲜度。快速配置使用零预热、直接读取最新缓存；需要同步的应用应在预热时要求相关成员，并检查源时钟和仿真步标识。快照是有界最新值向量，不能证明来自同一个原子仿真步。

完整 JSON 输出（含能力和诊断）上限为 32768 字节。每个资源使用 latest 选择和 copy 访问，且必须绑定单样本上限不超过 32768 字节的状态池。每个绑定至少预留 262144 复制字节，用于组合 JSON 工作区和短暂源读取；默认配额也可使用。超限快照返回 `pool_snapshot_size_exceeded`。不可变媒体放在独立图像池中；用 `eos.interface.egress.image_snapshot@v0.2` 通过独立准入的二进制媒体通道将图像传给 EI。Stop 同样阻止仅诊断读取和晚到发布。状态输出不能授予执行器权限。

显式 EOS→EI 路由为 `snapshot` → `ei.bridge.command.robot@v0.2.snapshot`。所有者私有 `POST /v1/observe` 对已准入接口节点返回 `outputs[].output.payload`；`latest_output` 读取已发布的 `snapshot`。二者要求当前 run/revision 并保持既有所有者准入。预热读取不会触发硬件采集。

<a id="image_snapshot--缓存图像桥接"></a>

### image_snapshot — 缓存图像桥接

`eos.interface.egress.image_snapshot@v0.2` 只有一个 `frame` 输出（`image_frame@v0.2`，Unix socket 事件，image 类），没有图输入或设置，要求 `data` 资源绑定到视觉池。通用池宿主读取 latest/newer 缓存并保留完整图像载荷；读取此接口不会触发硬件采集或推进仿真。两个快照接口都声明 Unix socket 桥和到 EI 通用机器人节点的显式路由。既有 `eos.pool.vision.export@v0.2.data` 保持本地进程内契约。跨 EI 图像绑定使用独立准入的二进制媒体通道，只允许 latest/newer；超限图像返回拒绝而不静默丢弃。Stop 和新鲜度遵循池契约。

模型相机媒体复用 UI 媒体通道有界二进制 `vision_subscribe` 帧格式。对于 `image_snapshot`，票据的两个路径都是接口节点自身，源端口为 `frame`；EOS 校验活动运行及已准入接口。原生 worker 按资源的新鲜度与复制额度读取绑定的 vision pool，并在发送 JPEG 字节前释放不可变资源。EI 读取一帧后关闭订阅，再执行推理。相机分辨率与 JPEG 质量保持原样。32768 字节语义／状态导出上限不适用于此二进制图像通道；pool 样本上限、源输出上限和模型节点的图像／请求限制仍然生效。图像绑定不会持续向 EI 推送 base64 JSON。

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
  - [EOS 内置硬件](hardware_cn.md)
  - [EOS 推理节点](inference_cn.md)
  - [EOS 资源节点](pool_cn.md)
  - [EOS 演示技能](skill_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.eos.camera-frame-subscription]: <../../api/server/eos_cn.md#doc-interfaces-server-eos-camera-frame-subscription>
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.isos.post-apiisosv1visioncontrol]: <../../api/server/isos_cn.md#doc-interfaces-server-isos-post-apiisosv1visioncontrol>
[doc:interfaces.server.isos.vision-bindings-and-websocket-frames]: <../../api/server/isos_cn.md#doc-interfaces-server-isos-vision-bindings-and-websocket-frames>
[doc:nodes.eos]: <README_cn.md>
[doc:nodes.isos.ui.input]: <../isos/ui/input_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:types.hardware.imageframev02]: <../../api/type/hardware_cn.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
