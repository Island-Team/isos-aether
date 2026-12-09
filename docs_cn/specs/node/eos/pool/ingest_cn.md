# 池写入节点

<a id="poolingest"></a>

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

写入器原样传递完整领域载荷，不执行图像转换、聚合或推理。池保留精确的已注册类型。status 池接受观测或状态类型。类型化读取使用已准入的匹配导出或资源消费者。

将生产者输出连接到 `data`，再在写入器卡片选择或创建目标池。这会编辑 EOS 实例的普通 `pools` 声明，将 `source_node` 设为写入器、`source_port` 设为 `data`。声明仍是唯一发布绑定。一个池不能同时由多个写入器拥有；同一输出可以供给多个池，各自计入预留预算。

在[演示图](../../../../../config/graph-pool/demo-mujoco.nodes.json)中，`agent_image_0` 写入器从 `agentview-left` 相机接收 `frame`，池选择写入器的 `data` 输出。`model_image` 出口节点读取该池，模型因而得到保留原始时间戳的缓存相机样本。

Apply 拒绝多义或缺失输入、不兼容描述符、环路、跨实例来源及预算不足。所有者的直接输入不能向写入器注入数据，发布必须来自获准图路线。转发保留源时间戳及原始宿主接收年龄。池游标标识配置的写入器及池生产者代次，不额外暴露原始硬件代次字段。

格式错误、过期或不可用来源不会产生新鲜快照。来源故障会使下游写入器池失效。Stop 封闭发布与获取、取消待处理工作并隔离迟到结果；已持有的不可变样本在释放之前持续计费。

资源大小和预算归 [SDK 契约][doc:sdk.eos.pools]，存储与复制行为归[运行时设计][doc:design.eos.pools]。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [在 EOS 池中写入与读取有类型的样本][doc:nodes.eos.pool]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/node/eos/pool</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [只读池导出节点](export_cn.md)
  - [点云池导出](point_cloud_cn.md)
  - [状态池导出](status_cn.md)
  - [视觉池导出](vision_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos.pools]: <../../../core/eos/pools_cn.md>
[doc:nodes.eos.pool]: <../pool_cn.md>
[doc:nodes.eos.pool:en]: <../../../../../docs/specs/node/eos/pool.md>
[doc:project]: <../../../../../README_cn.md>
[doc:sdk.eos.pools]: <../../../core/eos/pool-sdk_cn.md>
<!-- doc-links:end -->
