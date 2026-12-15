# 节点端口连接

[English][doc:sdk.node.data-and-connections:en] | [API][doc:interfaces] > 节点端口连接

图边连接一个已声明的输出端口和一个已声明的输入端口。IsOS 在准入承载数据的连接前检查精确载荷类型、交付契约和归属方路由。

<a id="edges"></a><a id="edges--图连接"></a><a id="doc-sdk-node-graph-edges"></a>

## 图连接

当前服务器返回的每条已验证边都包含 `reference`，其中包含有序的 `output` 和 `input` 两个端点。每个端点包含 `node`（`node_type` 和已编写的 `path`）、`direction`、`data_type` 和声明的 `port` 名称。引用由已验证的图和目录导出，无须为边分配独立标识，声明顺序变化时引用保持稳定。

输入引用格式为 `{"node":"core/layer/group/node","output":"out"}`，目标节点把它保存到已声明的输入名下。IsOS 检查两个实例是否存在于注册位置、端口是否匹配，以及图是否无环。如果两端都声明 `transport: "none"` 和 `delivery_mode: "declaration"`，则允许跨核心 `topology_link`；由于不跨边界传输载荷，不需要运行时桥接。

实时连接还要求两端的传输通道、投递模式、准确注册的负载 ID 和协议 `contract` 一致。两端都声明 `data_class` 时，类别不同会被 IsOS 以 `edge_data_class` 拒绝。对于两个节点类型均声明 `publication_router_v1` 的 EI 本地 `in_process` 事件连接，通用发布路由器提供路由证明，无需登记源类型／目标类型组合。其他实时连接要求可信归属方目录中的 `port_routes` 条目准确列出源节点类型与输出端口、目标节点类型与输入端口、传输通道、投递模式、负载 ID 和协议契约。跨核心 Unix 套接字桥接还要求两个端点配置均声明桥接端口，并且两个归属方均提供桥接适配器。缺少路由证明时，IsOS 拒绝连接。验证响应提供准确的 `source`、`output`、`target`、`input`，供客户端识别已准入连接。静态 `topology_link` 连接仍只是声明，不承载负载。

保留的 mock 控制示例包含按钮驱动的命令路径。按钮激活事件经过 EI 输入与意图节点后进入 EOS；EOS 演示技能在内部计算小幅变化，并输出绝对目标 `joint_position_command@v0.2`；Dispatcher 准入后交给模拟机械臂。状态池独立读取机械臂观测，因此无需返回连接。

内置目录为旧路径及跨核心边界保留演示图的精确 `port_routes`。通用 EI 发布能力不扩展到 EOS、Unix socket、原生插件或外部 worker；这些路径继续要求原有路由及适配器。执行器命令仍必须经过 EOS Dispatcher 准入。

EOS 可执行软件端点可声明 `eos_sdk_sync_v1`。EOS 目录为原生 v1 或编译 SDK 工厂支持的内部软件实现生成精确兼容的本地事件路由，要求载荷身份、协议契约、载体和数据类别均一致。该能力不授予硬件/Dispatcher 命令投递或跨所有者桥接，也不声明图 FIFO 宿主；其他 EOS 载体保留当前路由及资源要求。参见 [EOS 节点编写][doc:sdk.eos]。

输入绑定接受来源对象、来源数组，或通过 `sources` 包装这两种形式。端口速率是当前运行的观测数据。有实测数据时，Workbench 可分别在连线两端显示输出的发布速率和输入的投递速率。图准入及启动无须声明端口速率。要调整来源的调度频率，请配置节点声明的设置，例如原生视觉来源的 `settings.capture_frequency_hz`。没有声明该设置的节点类型使用 `node.adapter.settings.frequency_hz`，取值范围为 `(0, 1000]` Hz。

<a id="publication-multiplicity"></a><a id="doc-sdk-node-publication-multiplicity"></a>

### 发布的连接数量

一个输出可连接多个目标输入：各目标收到相同逻辑值，而不是竞争取走一条消息。每个目标输入拥有一个有界 FIFO 队列，所有连接的生产者共同向它写入。处理器只接收声明的载荷；应用需要来源时应把来源放入载荷。运行时的来源／run／revision 记录独立保留。单个来源的顺序被保留；并发生产者按准入顺序合并，不保证来源间的全局顺序。

声明 `cardinality: many` 的输入可列出多个引用。Apply 校验连接。EI 自动选择单目标或广播交付，以及单生产者或合并输入模式。连接变更后需要再次 Apply。单连线优化保留准入、队列和 Stop 语义。在通用 EI FIFO 路线上，Apply 拒绝非零连线 `priority`。

通用 EI 路由器使用有界反压，队列及发布限制由用户通过[节点执行设置][doc:sdk.ei.authoring.graph-connections-and-execution-settings]配置。目标队列满时，在来源发布截止时间内等待，不静默丢弃值。发布成功表示所有已连接目标均已准入，不表示处理器执行完成。因此慢消费者可能拖慢生产者。扇出不是原子操作：后续目标超时或失败前，先前目标可能已收到值。同一次发布不会重发已准入目标；调用方不得自动重试整条发布。这不提供事务扇出或恰好一次处理。Stop 中断待处理等待并取消排队工作。

发布端口使用上述投递语义。[节点类型][doc:sdk.node]的端点声明将服务与动作绑定到类型化端口，归属方负责准入和执行。

使用 [Protobuf 包数据类型][doc:sdk.node.protobuf]，在 Build 阶段从类型和结构化约束生成包描述符。

可信的 EI 内置节点可声明动作结果绑定。单条进程内连接选定提供方的动作结果端口，调用方通过 SDK 操作接口发送目标并读取关联结果。Workbench 与归属方使用这条连接识别动作。

<!-- doc-links:start -->
[doc:interfaces]: <../../api_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../specs/core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.eos]: <../../specs/core/eos/node-sdk_cn.md>
[doc:sdk.node]: <../../api_cn.md#doc-api-nodes>
[doc:sdk.node.data-and-connections:en]: <../../../docs/api/node/data-and-connections.md>
[doc:sdk.node.protobuf]: <protobuf_cn.md>
<!-- doc-links:end -->
