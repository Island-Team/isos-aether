# EOS 资源节点

<a id="eos-资源导出层"></a>

## EOS 资源导出层

池层将已接纳资源中的样本导出为类型化只读输出。它不采集传感器、不变换坐标、不执行推理，也不授予命令权限。源节点拥有域载荷；EOS 核心拥有存储、生命周期和租约。

ingest writer 将已准入的图数据发布到池；vision、status 与 point-cloud export 提供只读的类型化访问。

资源声明、选择、配额和自定义扩展接口见 [SDK][doc:sdk.eos.pools]. 运行机制见 [pool design][doc:design.eos.pools].

<a id="poolingest"></a>

## pool/ingest

[English][doc:nodes.eos.pool:en]

`eos.pool.ingest.writer@v0.2` 是由 EOS Rust 宿主执行的内置软件节点，保存位置为 `eos/<instance>/pool/ingest/<id>`。

| 接口 | 契约 |
| --- | --- |
| 输入 `data` | 同一 EOS 实例中恰好一个图来源；Apply 派生完整的已注册描述符。 |
| 输出 `data` | 与输入保持相同的精确类型、契约、数据类及载体。 |
| 支持数据 | 已注册的进程内 image、observation、state 或 event 输出；拒绝 command、opaque 和未注册数据。 |
| `settings` | `{}`；通过图输入连线选择硬件和来源。 |
| 资源 | 写入器自身不绑定读取资源；目标池声明选择该节点的 `data` 输出。 |
| 频率 | 事件驱动，无轮询线程或默认采集频率；上游节点负责采集。 |
| 可用性 | EOS 内部宿主实现，不需要原生库或 ABI 入口。 |

写入器原样传递完整领域载荷，不执行图像转换、聚合或推理。池保留精确的已注册类型；status 池接受 observation/state 类型，现有 status 导出仍保留机械臂专用类型。通用类型读取使用已接纳的匹配导出贡献或资源消费者。

将生产者输出连接到 `data`，再在写入器卡片选择或创建目标池。这会编辑 EOS 实例的普通 `pools` 声明，将 `source_node` 设为写入器、`source_port` 设为 `data`。声明仍是唯一发布绑定。一个池不能同时由多个写入器拥有；同一输出可以供给多个池，各自计入预留预算。

Apply 拒绝多义或缺失输入、不兼容描述符、环路、跨实例来源及预算不足。所有者的直接输入不能向写入器注入数据，发布必须来自获准图路线。转发保留源时间戳及原始宿主接收年龄。池游标标识配置的写入器及池生产者代次，不额外暴露原始硬件代次字段。

格式错误、过期或不可用来源不会产生新鲜快照。来源故障会使下游写入器池失效。Stop 封闭发布与获取、取消待处理工作并隔离迟到结果；已持有的不可变样本在释放之前持续计费。

资源大小和预算归 [SDK 契约][doc:sdk.eos.pools]，存储与复制行为归[运行时设计][doc:design.eos.pools]。

<a id="poolvision"></a><a id="poolstatus"></a><a id="poolpoint_cloud"></a>

## 只读导出

| 节点类型 | 资源 data 与输出 data 的类型 |
| --- | --- |
| eos.pool.vision.export@v0.2 | image_frame@v0.2 |
| eos.pool.status.export@v0.2 | arm_monitor_state@v0.2 |
| eos.pool.point_cloud.export@v0.2 | point_cloud@v0.2 |

三个节点均无图输入或可编辑设置，输出采用进程内只读事件。资源必须来自同一 EOS 实例中已准入的相应类型。字段与校验见[硬件载荷][doc:types.hardware]。主机封装保留运行、来源与生产者 epoch；借用和复制不改变载荷含义。

选择支持 latest、newer 或已准入的有界历史。资源缺失、类型不匹配或预算不足会拒绝 Apply。过期、无效、取消、超时或来源变化不产生数据。读取不会触发采集，也没有固定频率；选择策略及可选 max_rate_hz 决定输出节奏。

**Stop：** 取消等待、封锁发布并拒绝迟到结果。跨核心交付仍需兼容的准入路由；导出不创建通用 HTTP 端点。EI 路由要求 max_sample_bytes 不超过 32768，且仅支持 latest/newer；中间值可能丢弃。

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
  - [EOS 接口节点](interface_cn.md)
  - [EOS 演示技能](skill_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos.pools]: <../../core/eos/pools_cn.md>
[doc:nodes.eos]: <README_cn.md>
[doc:nodes.eos.pool:en]: <../../../docs/node/eos/pool.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.eos.pools]: <../../api/sdk/eos/pools_cn.md>
[doc:types.hardware]: <../../api/type/hardware_cn.md>
<!-- doc-links:end -->
