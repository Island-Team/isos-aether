# EOS 出口节点

[English][doc:node.eos-interface.egress:en] | [接收命令并导出 EOS 观测][doc:nodes.eos.interface] > EOS 出口节点

**节点声明** [`standard_vision_flow`](../../../../../crates/eos-builtin-nodes/interface/egress/standard_vision_flow.rs)、[`status_snapshot`](../../../../../crates/eos-builtin-nodes/interface/egress/status_snapshot.rs)、[`image_snapshot`](../../../../../crates/eos-builtin-nodes/interface/egress/image_snapshot.rs)

输出节点将选定图的观测送达声明的消费者。相机流连续传送帧，状态和图像快照节点从池中读取保留的样本。

<a id="interface_egress_cn"></a><a id="interface_egress_cn--interfaceegress-分组"></a><a id="interfaceegress-分组"></a><a id="interface_egress_cn--vision"></a><a id="vision"></a><a id="interface_egress_cn--eos-v2-vision-接口"></a><a id="eos-v2-vision-接口"></a><a id="interface_egress_cn--图中的-vision-传输图-021"></a><a id="图中的-vision-传输图-031"></a><a id="interface_egress_cn--camera-flow"></a><a id="camera-flow"></a><a id="interface_egress_cn--eosinterfaceegressvisionflowv02"></a><a id="eosinterfaceegresscamera_flowv02"></a><a id="interface_egress_cn--节点作用-1"></a><a id="interface_egress_cn--所有者与生命周期-1"></a><a id="doc-nodes-eos-interface-eosinterfaceegresscameraflowv02"></a>

## eos.interface.egress.standard_vision_flow@v0.2

新建 Vision 流节点时使用此类型。若已保存的节点图使用 `eos.interface.egress.camera_flow@v0.2`，修改出口节点的类型，保留其节点路径和 `frame` 连线。

| 方向／端口 | 类型 | 载体／交付 | 必需 |
| --- | --- | --- | --- |
| 输入 frame | image_frame@v0.2 | in_process / event | 是 |
| 输出 frame | image_frame@v0.2 | unix_socket / stream | 否 |

相机拥有服务及设备选择。Apply 和 Run 要求相机显式连接此传输节点，并具有已准入的 IsOS Monitor 路由。仅转发声明来源和活动运行的画面，Stop 关闭流。推送通道接受 JPEG；[图像类型][doc:types.hardware.imageframev02]中的其他编码不自动获得二进制订阅路由。

**时序：** 本节点没有设置或独立默认采集频率。在生产者配置采集，在接收端口配置交付上限。[EOS 订阅契约][doc:interfaces.server.eos.camera-frame-subscription]拥有私有封装、准入与上限，[IsOS][doc:interfaces.server.isos.vision-bindings-and-websocket-frames]拥有浏览器交付。

<a id="status_snapshot--组合机器人状态"></a><a id="doc-nodes-eos-interface-statussnapshot-combined-robot-status"></a>

## status_snapshot — 组合机器人状态

`eos.interface.egress.status_snapshot@v0.2` 没有图输入，只有一个 `snapshot` 输出（`robot_snapshot@v0.1`，Unix socket 事件 observation）。将 1–16 个命名 `resources` 绑定到已注册状态池；资源名成为稳定成员 ID。Core 池存储组合最新已准入值；接口不采集、不推进仿真、不推理、不驱动执行器。既有 `pool.ingest.writer` 保持兼容；池直接绑定硬件输出就已执行数据摄入，无需额外图节点。

**默认值。** `capabilities` 和 `warmup` 缺省为空对象，`capability_bindings` 可省略。

`settings.capabilities` 是有界对象，描述已准入机器人控制、物理单位、坐标系、正方向及 Dispatcher 绑定。它只提供上下文，命令仍由 EOS Dispatcher 准入。应从所选已验证硬件/控制器契约填充，不能根据字段名猜测方向。`settings.min_members` 为非负整数，默认 1，不得超过资源数。缺失、不可用或过期成员被省略，并附逐成员诊断；其余成员仍可使用。零允许仅诊断快照。成员保留完整类型化源载荷与源时钟、游标、来源标识和接收年龄；接收年龄不能证明测量年龄。

**生成能力绑定：** 可以设置 `settings.capability_bindings`，替代手写 `settings.capabilities`。它是逻辑控制 ID（1–128 个 UTF-8 字节，最多 32 项）到绑定的映射；省略时保留既有能力对象。每项必须提供选择同一 owner 现有 Dispatcher part 的 `dispatcher`、`part_port` 字符串，可选 `prerequisites`（默认空，最多 16 个不同资源名）；未知键拒绝。不要填写 `node`、`schema`、端点或权限，由 EOS 解析准确目标及注册的 [Proto 命令描述符][doc:sdk.eos.hardware.protobuf-commands]。不能与非空手写 `capabilities` 对象同时使用。解析后的能力描述上限为 16384 字节，同时受下文完整快照上限约束。

```json
{
  "capability_bindings": {
    "posture": {
      "dispatcher": "eos/dispatcher/parts/control",
      "part_port": "body",
      "prerequisites": ["posture"]
    }
  }
}
```

生成视图包含 `format:"protobuf_capabilities/1"`、固定的 `controls` 和实时 `availability`。每个可用性条目包含 `control_id`、`state`（`eligible` 或 `unavailable`）、`reason_code`（null 或 `observation_unavailable`）和 `missing_members`。eligible 只表示所选前置观测已由池准入，不授予 Dispatcher 准入，也不表示 Stop 已确认。前置观测缺失或过期时，保留能力说明并给出不可用原因。可用性参与快照身份，描述符和绑定身份则保持到重新 Apply 为止。

`settings.warmup` 可设置 `required_members`（已准入资源 ID 数组）与 `timeout_ms`（0–60000，默认 0）。截止前所需成员未齐时，以 `pool_snapshot_warming_up` 抑制局部快照；所有者不会阻塞控制通道等待传感器。截止后按 `min_members` 导出可用成员。资源 `max_age_ms` 独立设置新鲜度。快速配置使用零预热、直接读取最新缓存；需要同步的应用应在预热时要求相关成员，并检查源时钟和仿真步标识。快照是有界最新值向量，不能证明来自同一个原子仿真步。

完整 JSON 输出（含能力和诊断）上限为 32768 字节。每个资源使用 latest 选择和 copy 访问，且必须绑定单样本上限不超过 32768 字节的状态池。每个绑定至少预留 262144 复制字节，用于组合 JSON 工作区和短暂源读取；默认配额也可使用。超限快照返回 `pool_snapshot_size_exceeded`。不可变媒体放在独立图像池中；用 `eos.interface.egress.image_snapshot@v0.2` 通过独立准入的二进制媒体通道将图像传给 EI。Stop 同样阻止仅诊断读取和晚到发布。状态输出不能授予执行器权限。

**System 2。** 将同一个 `snapshot` 输出绑定到 `ei.cognition.context.observations@v0.2` 与 `ei.bridge.command.execute@v0.2` 的 `snapshot` 输入。Observations 将快照转发给 Environment，Execute 从同一来源检查最新观测。资源就绪时，池发布并缓存首个获准快照。新观测、可用性变化或诊断变化会生成新快照。重复读取相同证据不会再次发布。交付使用最新一代值，慢速消费者可能略过中间状态。

**检查。** 所有者私有 `POST /v1/observe` 对已准入接口节点返回 `outputs[].output.payload`；`latest_output` 读取已发布的 `snapshot`。二者要求当前 run/revision 并保持既有所有者准入。预热读取不会触发硬件采集。

<a id="image_snapshot--缓存图像桥接"></a>

## image_snapshot — 缓存图像桥接

`eos.interface.egress.image_snapshot@v0.2` 只有一个 `frame` 输出（`image_frame@v0.2`，Unix socket 事件，image 类），没有图输入或设置，要求 `data` 资源绑定到视觉池。通用池宿主读取 latest/newer 缓存并保留完整图像载荷；读取此接口不会触发硬件采集或推进仿真。在 System 2 中，将 `frame` 连接到 Observations 节点的可选 `image` 输入，再将该节点的 `image` 输出连接到 Environment。既有 `eos.pool.vision.export@v0.2.data` 保持本地进程内契约。跨 EI 图像绑定使用独立准入的二进制媒体通道，只允许 latest/newer；超限图像返回拒绝而不静默丢弃。Stop 和新鲜度遵循池契约。

模型相机媒体复用 UI 媒体通道有界二进制 `vision_subscribe` 帧格式。对于 `image_snapshot`，票据的两个路径都是接口节点自身，源端口为 `frame`；EOS 校验活动运行及已准入接口。原生 worker 按资源的新鲜度与复制额度读取绑定的 vision pool，并在发送 JPEG 字节前释放不可变资源。EI 读取一帧后关闭订阅，再执行推理。相机分辨率与 JPEG 质量保持原样。32768 字节语义／状态导出上限不适用于此二进制图像通道；pool 样本上限、源输出上限和模型节点的图像／请求限制仍然生效。图像绑定不会持续向 EI 推送 base64 JSON。

<!-- doc-links:start -->
[doc:interfaces.server.eos.camera-frame-subscription]: <../../../../api/server/eos_cn.md#doc-interfaces-server-eos-camera-frame-subscription>
[doc:interfaces.server.isos.vision-bindings-and-websocket-frames]: <../../../../api/server/isos_cn.md#doc-interfaces-server-isos-vision-bindings-and-websocket-frames>
[doc:node.eos-interface.egress:en]: <../../../../../docs/specs/node/eos/interface/egress.md>
[doc:nodes.eos.interface]: <../interface_cn.md>
[doc:sdk.eos.hardware.protobuf-commands]: <../../../core/eos/adapters_cn.md#doc-sdk-eos-hardware-protobuf-commands>
[doc:types.hardware.imageframev02]: <../../../../api/type/hardware/camera_cn.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
