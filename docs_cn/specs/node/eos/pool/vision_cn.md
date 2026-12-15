# 视觉

[English][doc:node.eos-pool.vision-group:en] | [EOS 池][doc:nodes.eos.pool] | [`export`](../../../../../crates/eos-builtin-nodes/pool/vision/export.rs)、[`image_snapshot`](../../../../../crates/eos-builtin-nodes/pool/vision/image_snapshot.rs)

`eos.pool.vision.export@v0.2` 由 EOS 内置池宿主运行，将匹配池中的相机帧导出为只读数据。 `eos.pool.vision.image_snapshot@v0.2` 通过 Unix 套接字导出保留的相机帧。

## 端口

两个节点均从同一 EOS 实例内已准入的资源取样。`data` 输出投递进程内事件，`frame` 通过 Unix 套接字提供缓存媒体。采集节奏由来源节点决定，宿主保留运行标识、来源和生产者代际。

**`data`**（`export`），输出，可选连接，`image_frame@v0.2`\
发布与声明类型匹配的不可变池样本。

**`frame`**，输出，可选连接，`image_frame@v0.2`\
从 `data` 资源绑定的视觉池导出最新图像。可连接 Workbench 相机的 `frame` 或 EI Observations 的 `image`。Workbench 也支持已准入的相机直连与视觉池导出。

## 类型

注册的 EOS 数据类型定义 JSON 编码。示例使用 protobuf 文本记法展示字段，数组和空值按 JSON 结构表示。

**`data`**（`export`），EOS 类型 `image_frame@v0.2`。[相机载荷契约][doc:types.hardware.imageframev02]

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 7
  frame_id: "camera_optical"
}
width_px: 1
height_px: 1
encoding: "rgb8"
data: "AAAA"
```

**`frame`**（`image_snapshot`），EOS 类型 `image_frame@v0.2`。此 RGB8 示例适用于 Workbench。[相机载荷契约][doc:types.hardware.imageframev02]

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 7
  frame_id: "camera_optical"
}
width_px: 1
height_px: 1
encoding: "rgb8"
data: "AAAA"
```

## 限制与安全

确认 Stop 后，宿主取消等待、封锁发布并拒绝迟到结果。Apply 会拒绝资源缺失、类型不匹配和预算不足。

**`data`**。样本过期、无效、取消、超时或来源变化时，端口不发布数据。跨核心投递须经单独准入。

**`frame`**。Workbench 流保留来源的 JPEG 或 RGB8 编码；EI Observations 只接受 JPEG，读取一帧即关闭订阅。图像路线使用有界二进制 `vision_subscribe`。对于 `image_snapshot`，票据的两个路径均为接口节点，源端口为 `frame`。worker 按资源的新鲜度与复制额度取样，发送前释放不可变样本。保留分辨率和 JPEG 质量。超限帧被拒绝；池样本预算、来源限制及模型图像和请求限制分别生效。状态快照的 32768 字节上限不适用于媒体流。既有本地 `eos.pool.vision.export@v0.2.data` 仍使用进程内契约。

节点没有可编辑设置。资源选择与可选导出速率限制由池读取契约定义。

## 链接与验证

对照声明核验输出类型，并根据池契约核验准入、选择、预算和跨核心交付。[池 SDK][doc:sdk.eos.pools]

核对所有者与浏览器的分帧契约。 [EOS 订阅][doc:interfaces.server.eos.camera-frame-subscription]，[IsOS 浏览器交付][doc:interfaces.server.isos.vision-bindings-and-websocket-frames]

<!-- doc-links:start -->
[doc:interfaces.server.eos.camera-frame-subscription]: <../../../../api/server/eos_cn.md#doc-interfaces-server-eos-camera-frame-subscription>
[doc:interfaces.server.isos.vision-bindings-and-websocket-frames]: <../../../../api/server/isos_cn.md#doc-interfaces-server-isos-vision-bindings-and-websocket-frames>
[doc:node.eos-pool.vision-group:en]: <../../../../../docs/specs/node/eos/pool/vision.md>
[doc:nodes.eos.pool]: <../pool_cn.md>
[doc:sdk.eos.pools]: <../../../core/eos/pool-sdk_cn.md>
[doc:types.hardware.imageframev02]: <../../../../api/type/hardware/camera_cn.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
