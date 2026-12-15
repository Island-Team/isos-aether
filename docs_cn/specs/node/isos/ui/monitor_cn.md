<a id="isos-监视与相机控制"></a>

# 监控

[English][doc:nodes.isos.ui.monitor:en] | [IsOS UI 节点][doc:node.isos-ui] | [相机实现](../../../../../crates/isos-builtin-nodes/ui/monitor/camera.rs)

<a id="isos-monitor-相机"></a>

Workbench 节点 `isos.ui.monitor.camera@v0.2` 位于 `isos/ui/monitor/<id>`，显示来自兼容 EOS 相机或类型化 Vision 池导出的画面，并可向独立的 MuJoCo 相机控制节点发送视角请求。

<a id="vision"></a><a id="vision--视觉分组接口"></a><a id="视觉分组接口"></a><a id="端口简要模式与默认值"></a>

## 端口

两个方向可独立工作。如果两个端口都接线，须通过同一个 EOS 实例和仿真服务选择同一台相机。Apply 拒绝无效路由。两个端口均使用 `unix_socket`。

**`frame`**，输入，可选连接，`image_frame@v0.2`\
通过 `eos/camera-flow-to-isos/1` 接收选定图像源的流。

**`control`**，输出，可选连接，`camera_control@v0.1`\
以事件发送已准入的虚拟相机会话及位姿请求。固定相机保持只读。

## 类型

注册数据类型定义 JSON 编码。示例使用 protobuf 文本记法展示字段。Vision 二进制分帧由服务端契约定义。

**`frame`**，EOS 类型 `image_frame@v0.2`。采样时间戳保留原始时钟域。RGB8 字节紧密排列，JSON 字段使用 base64 文本。[相机载荷契约][doc:types.hardware.imageframev02]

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
data: "AAAAAAAAAAAAAAAA"
```

**`control`**，IsOS 类型 `camera_control@v0.1`。位姿请求包含三个以米为单位的世界坐标，以及以度为单位的偏航角和俯仰角。[控制模式](../../../../../contract/foundation/schemas/node/camera_control.v0.1.schema.json)

```textproto
operation: "pose"
session_id: "view-1"
sequence: 1
position: [0.4, 0, 0.5]
yaw_deg: 0
pitch_deg: -15
```

## 限制与安全

每个订阅绑定当前运行、已应用修订、监控节点、转发路径和来源路径。Stop 或绑定变化使流失效。

**`frame`**。图像源决定流速率。帧编码与监控设置冲突时，订阅结束。帧表示和字节校验遵循精确的相机载荷及传输契约。

<a id="doc-nodes-isos-ui-monitor-camera-control-source"></a>

**`control`**。服务校验所选虚拟相机会话，仅授予视角控制权限。EOS 以 `camera_rate_limited` 拒绝超过 30 Hz 准入上限的新位姿请求，释放操作不受该上限限制。不兼容或未准入的绑定无法控制相机。[相机控制服务][doc:interfaces.server.isos.post-apiisosv1visioncontrol]

`encoding` 默认值为 `any`，接受 JPEG 或紧密排列的 RGB8。设为 `jpeg` 或 `rgb8` 可要求特定编码。Apply 拒绝冲突的显式相机设置。节点使用 Workbench 内部管理的 `isos.ui.node.v1` 生命周期。

## 链接与验证

根据 Vision 路由核对二进制分帧、订阅截止时间和运行围栏。[IsOS 服务端契约][doc:interfaces.server.isos]

参阅 Workbench 渲染和其他监控节点组。[Workbench 设计][doc:design.isos.ui.webui]、[模型][doc:node.isos-ui.model]、[文本][doc:node.isos-ui.text]

<!-- doc-links:start -->
[doc:design.isos.ui.webui]: <../../../core/isos/workbench_cn.md>
[doc:interfaces.server.isos]: <../../../../api/server/isos_cn.md>
[doc:interfaces.server.isos.post-apiisosv1visioncontrol]: <../../../../api/server/isos_cn.md#doc-interfaces-server-isos-post-apiisosv1visioncontrol>
[doc:node.isos-ui]: <../ui_cn.md>
[doc:node.isos-ui.model]: <model_cn.md>
[doc:node.isos-ui.text]: <text_cn.md>
[doc:nodes.isos.ui.monitor:en]: <../../../../../docs/specs/node/isos/ui/monitor.md>
[doc:types.hardware.imageframev02]: <../../../../api/type/hardware/camera_cn.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
