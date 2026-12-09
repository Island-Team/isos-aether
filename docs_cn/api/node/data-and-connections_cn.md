# 节点端口连接

[节点概览][doc:sdk.node] · [数据类型描述符][doc:types.descriptors]

使用端口的精确数据类型和交付契约检查图连接。

<a id="edges"></a><a id="edges--图连接"></a><a id="doc-sdk-node-graph-edges"></a>

## 图连接

[English][doc:sdk.node.graph-edges:en] · [端口][doc:sdk.node.node-ports]

IsOS 客户端模型 0.1.3 将该元数据定义为可选，以兼容旧服务器。当前服务器返回的每条已验证边都包含 `reference`，其中包含有序的 `output` 和 `input` 两个端点。每个端点包含 `node`（`node_type` 和已编写的 `path`）、`direction`、`data_type` 和声明的 `port` 名称。引用由已验证的图和目录导出，无须为边分配独立标识，声明顺序变化时引用保持稳定。

输入引用格式为 `{"node":"core/layer/group/node","output":"out"}`，目标节点把它保存到已声明的输入名下。IsOS 检查两个实例是否存在于注册位置、端口是否匹配，以及图是否无环。如果两端都声明 `transport: "none"` 和 `delivery_mode: "declaration"`，则允许跨核心 `topology_link`；由于不跨边界传输载荷，不需要运行时桥接。

实时连接还要求两端的传输通道、投递模式、准确注册的负载 ID 和协议 `contract` 一致。两端都声明 `data_class` 时，类别不同会被 IsOS 以 `edge_data_class` 拒绝。对于两个节点类型均声明 `publication_router_v1` 的 EI 本地 `in_process` 事件连接，通用发布路由器提供路由证明，无需登记源类型／目标类型组合。其他实时连接要求可信归属方目录中的 `port_routes` 条目准确列出源节点类型与输出端口、目标节点类型与输入端口、传输通道、投递模式、负载 ID 和协议契约。跨核心 Unix 套接字桥接还要求两个端点配置均声明桥接端口，并且两个归属方均提供桥接适配器。缺少路由证明时，IsOS 拒绝连接。验证响应提供准确的 `source`、`output`、`target`、`input`，供客户端识别已准入连接。静态 `topology_link` 连接仍只是声明，不承载负载。

保留的 mock 控制示例包含按钮驱动的命令路径。按钮激活事件经过 EI 输入与意图节点后进入 EOS；EOS 演示技能在内部计算小幅变化，并输出绝对目标 `joint_position_command@v0.2`；Dispatcher 准入后交给模拟机械臂。状态池独立读取机械臂观测，因此无需返回连接。

内置目录为旧路径及跨核心边界保留演示图的精确 `port_routes`。通用 EI 发布能力不扩展到 EOS、Unix socket、原生插件或外部 worker；这些路径继续要求原有路由及适配器。执行器命令仍必须经过 EOS Dispatcher 准入。

EOS 可执行软件端点可声明 `eos_sdk_sync_v1`。EOS 目录为原生 v1 或编译 SDK 工厂支持的内部软件实现生成精确兼容的本地事件路由，要求载荷身份、协议契约、载体和数据类别均一致。该能力不授予硬件/Dispatcher 命令投递或跨所有者桥接，也不声明图 FIFO 宿主；其他 EOS 载体保留当前路由及资源要求。参见 [EOS 节点编写][doc:sdk.eos]。

输入端口可以将来源包装为 `{"sources":{"node":"<source-path>","output":"<port>"},"desired_rate_hz":{"min":10,"max":30}}`。两个速率边界均为可选的有限正数，单位为 Hz；省略包装表示端口无上限。对于实现交付限速的路径，IsOS 从 `max` 推导交付上限；通用 EI FIFO 路径按[连接][doc:sdk.node.graph-edges]说明拒绝此控制。如果注册的来源输出可选的官方 `frequency_hz` 小于 `min`，则发出警告。最小值只是期望，不会生成帧。边的 `frequency_hz` 不再由图作者设置。来源可以省略软件包输出端口的 `frequency_hz`；数据继续传递，直到后续输出端口声明官方频率时才进行频率比较。若来源采集频率可配置，应优先使用节点声明的 `settings.capture_frequency_hz`（包括注册默认值）；没有该设置声明的节点类型使用旧的 `node.adapter.settings.frequency_hz`，设为 `(0, 1000]` Hz 范围内的数值。v1 或 v2 原生 Vision 来源必须设置此值，才能采集画面并写入来源池；软件包的官方频率本身不会调度采集，缺少实例设置时不会生成池中画面。此自定义适配器设置控制来源，但不会成为软件包的官方频率。旧软件包中的 `expected_rate_hz` 声明须迁移为 `frequency_hz`。

<a id="publication-multiplicity"></a><a id="doc-sdk-node-publication-multiplicity"></a>

### 发布的连接数量

一个输出可连接多个目标输入：各目标收到相同逻辑值，而不是竞争取走一条消息。每个目标输入拥有一个有界 FIFO 队列，所有连接的生产者共同向它写入。处理器只接收声明的载荷；应用需要来源时应把来源放入载荷。运行时的来源／run／revision 记录独立保留。单个来源的顺序被保留；并发生产者按准入顺序合并，不保证来源间的全局顺序。

保存图的输入引用形式不变：声明 `cardinality: "many"` 的输入可列出多个引用。Apply 校验连接，不改变载荷类型；EI 绑定自动选择单目标／广播交付及单生产者／合并输入操作。修改连接后需要重新 Apply。单链接优化保持相同的准入、队列及 Stop 语义。通用 EI FIFO 路由器没有优先级或限速调度器：Apply 拒绝非零连接 `priority` 及 `desired_rate_hz.max` 请求（或 owner 投影中的交付上限），不会静默忽略。`desired_rate_hz.min` 仍是建议偏好，不保证吞吐；输出标称 `frequency_hz` 描述来源，不是交付上限。

通用 EI 路由器使用有界反压，队列及发布限制由用户通过[节点执行设置][doc:sdk.ei.authoring.graph-connections-and-execution-settings]配置。目标队列满时，在来源发布截止时间内等待，不静默丢弃值。发布成功表示所有已连接目标均已准入，不表示处理器执行完成。因此慢消费者可能拖慢生产者。扇出不是原子操作：后续目标超时或失败前，先前目标可能已收到值。同一次发布不会重发已准入目标；调用方不得自动重试整条发布。这不提供事务扇出或恰好一次处理。Stop 中断待处理等待并取消排队工作。

发布端口使用上述投递语义。[节点类型][doc:sdk.node]的端点声明将服务与动作绑定到类型化端口，归属方负责准入和执行。

使用 [Protobuf 包数据类型][doc:sdk.node.protobuf]，在 Build 阶段从类型和结构化约束生成包描述符。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [节点编写概览][doc:sdk.node]

**深入阅读：**

- [Protobuf 包数据类型][doc:sdk.node.protobuf]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/node</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [编写节点与软件包扩展](authoring_cn.md)
  - [节点声明](declaration_cn.md)
  - [IsOS 共享基础](foundation_cn.md)
  - [共享 CPU 桥接基础设施](infra_cn.md)
  - [原生插件 C ABI](native_cn.md)
  - [Protobuf 包数据类型](protobuf_cn.md)
  - [节点注册表与检查](registry-and-inspection_cn.md)
  - [保存的节点实例](saved-instances_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:project]: <../../../README_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../specs/core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.eos]: <../../specs/core/eos/node-sdk_cn.md>
[doc:sdk.node]: <../node_cn.md>
[doc:sdk.node.graph-edges]: <data-and-connections_cn.md#doc-sdk-node-graph-edges>
[doc:sdk.node.graph-edges:en]: <../../../docs/api/node/data-and-connections.md#doc-sdk-node-graph-edges>
[doc:sdk.node.node-ports]: <declaration_cn.md#doc-sdk-node-node-ports>
[doc:sdk.node.protobuf]: <protobuf_cn.md>
[doc:types.descriptors]: <../type/descriptors_cn.md>
<!-- doc-links:end -->
