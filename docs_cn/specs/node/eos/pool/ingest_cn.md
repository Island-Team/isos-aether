# 池写入

[English][doc:node.eos-pool.ingest:en] | [在 EOS 池中写入与读取有类型的样本][doc:nodes.eos.pool] | [writer](../../../../../crates/eos-builtin-nodes/pool/ingest/writer.rs)

EOS Rust 宿主运行 `eos.pool.ingest.writer@v0.2`，将已准入的图数据发布到池。实例路径为 `eos/<instance>/pool/ingest/<id>`。

<a id="poolingest"></a>

## 端口

Apply 从输入来源派生完整描述符。支持已注册的进程内 image、observation、state 和 event 输出。

**`data`**，输入，必须连接同一 EOS 实例中的一个来源，类型由来源决定\
接收上游生产者样本，保留源时间戳及宿主原始接收时间。

**`data`**，输出，由目标池选择，类型与输入相同\
原样转发载荷，保留精确契约、数据类与载体。

## 类型

以下 protobuf 文本记法用于展示字段，线上格式由各载荷的 JSON v1 契约定义。 以下以 EOS 相机类型为例，实际契约随精确来源类型变化。

**输入 `data`**, [`image_frame@v0.2`][doc:types.hardware.imageframev02].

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

**输出 `data`**, [`image_frame@v0.2`][doc:types.hardware.imageframev02].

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

## 限制与安全

Stop 封闭发布和获取、取消待处理工作并隔离迟到结果。已持有的不可变样本在释放前仍计入预算。

**输入 `data`**。Apply 拒绝多义或缺失输入、跨实例来源、环路、不兼容描述符及预算不足。命令、不透明类型、未注册类型及直接所有者注入均不获准。生产者决定采集频率。

**输出 `data`**。格式错误、过期或不可用来源不会生成新鲜快照。来源故障使下游写入器池失效。状态池接受观测或状态类型。游标标识写入器与池生产者代次。

节点没有设置和读取资源。目标池通过 `source_node` 及 `source_port: data` 选择唯一写入器。多个池可选择同一输出，但各自占用预留预算。

## 链接与验证

例如，`agent_image_0` 写入器从 `agentview-left` 接收 `frame`，`model_image` 读取该写入器发布到池中的缓存样本。按 SDK 契约核对预算，按运行时设计核对存储与复制。 [池 SDK][doc:sdk.eos.pools]，[池运行时][doc:design.eos.pools]

<!-- doc-links:start -->
[doc:design.eos.pools]: <../../../core/eos/pools_cn.md>
[doc:node.eos-pool.ingest:en]: <../../../../../docs/specs/node/eos/pool/ingest.md>
[doc:nodes.eos.pool]: <../pool_cn.md>
[doc:sdk.eos.pools]: <../../../core/eos/pool-sdk_cn.md>
[doc:types.hardware.imageframev02]: <../../../../api/type/hardware/camera_cn.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
