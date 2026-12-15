<a id="doc-nodes-eos-dispatcher"></a><a id="eos-dispatcher-节点"></a>

# Dispatcher 部件节点

[English][doc:node.eos-dispatcher.parts:en] | [系统架构][doc:system.overview] > Dispatcher 部件节点

**节点声明** [`part`](../../../../../crates/eos-builtin-nodes/dispatcher/parts/part.rs)、[`control_event`](../../../../../crates/eos-builtin-nodes/dispatcher/parts/control_event.rs), [`control_remote`](../../../../../crates/eos-builtin-nodes/dispatcher/parts/control_remote.rs)

Dispatcher 为绑定的机器人硬件执行命令准入。使用 `part` 实例检查单个硬件输入的命令，或用 `control_event` 实例检查同一机器人上多个具名部件的命令。

<a id="dispatcher_parts_cn"></a><a id="dispatcherparts-组"></a><a id="doc-nodes-eos-dispatcher-dispatcherparts-group"></a><a id="eosdispatcherpartspartv02"></a>

## `eos.dispatcher.parts.part@v0.2`

每个实例控制一个硬件部件。左臂、右臂、头部或其他选定执行器分别创建实例。该节点是在图中配置共用 Rust Dispatcher 准入模块的入口，不会建立第二条执行器路线。现有 `control_event` 实例继续支持多部件绑定，载荷语义保持不变。

节点只有一个输入和一个输出，均名为 `command`。输出始终使用选定硬件命令的精确契约。`direct` 模式的输入使用同一契约；`delta` 模式的输入使用 [`joint_delta_command@v0.2`][doc:types.hardware.jointdeltacommandv02]，准入后的输出为标准绝对关节位置目标。传输载体和交付模式来自硬件绑定。命令到达时处理，不隐含周期频率或默认运动。

| 设置 | 类型、用途及校验 | 默认值 |
| --- | --- | --- |
| `hardware_node` | 同一 EOS 实例中的硬件执行器节点路径；其他 Dispatcher 不得认领同一硬件。 | 必填 |
| `hardware_input` | 硬件声明的命令类输入的精确名称。 | 必填 |
| `input_mode` | `direct` 使用选定的命令表示；`delta` 根据新鲜观测位置转换关节增量，目前由内置模拟机械臂支持。不支持的硬件与模式组合在校验时拒绝。 | `direct` |
| `directions` | 以已声明关节名为键的对象；值为数值 `1` 或 `-1`。在 direct 模式反转对应关节目标，在 delta 模式反转增量。未知关节拒绝；非空方向映射目前要求内置模拟机械臂。 | 空对象；省略的关节使用 `1` |

不配置方向时 direct 模式保留硬件载荷；配置方向时，以零为原点乘以绝对关节目标，不应用校准偏移。方向转换目前要求内置模拟机械臂。

增量转换对每个关节计算 `target = observed_position + direction × delta_rad`，要求 ready 且新鲜的位置样本，拒绝非有限值或越界目标。它不积分底盘速度，不为归一化轴虚构反馈，也不从二值动作推测夹爪开度。这些硬件契约仍可使用 direct 模式。增量在持久准入内部、命令身份去重之后解析；相同重试返回保留结果，不会重复累加增量。结果不确定时禁止自动释放。

节点卡片提供硬件绑定和输入模式，详细方向设置编辑同一份已保存配置。把硬件命令输入绑定到本节点的 `command` 输出。当前可执行图生产者为 direct 模式下的内置演示技能。delta 模式通过所有者命令 API 使用，不连接图生产者；任意软件包接口或技能命令入口需要额外的所有者路由支持。设置阶段以 `unsupported_execution` 和 `part_graph_input_unavailable` 诊断拒绝此类已连接生产者。修改模式会改变输入契约，不兼容的生产者连线必须在 Apply 前修正。配置不包含私有服务端点。

Stop 使用现有所有者局部停止操作，先关闭本节点的 Dispatcher 准入，再停止它拥有的硬件。其他部件节点保留独立准入状态，共用硬件工作进程仍是共同依赖。[所有者 API][doc:interfaces.server.eos.eos-package-node-contributions] 定义命令与 Stop 交换，[运行时设计][doc:design.eos.dispatcher] 定义预留与释放顺序。

<a id="eosdispatcherpartscontrolv02"></a>

## `eos.dispatcher.parts.control_event@v0.2`

`request` 和 `receipt` 端口使用 `robot_command@v0.2` 和 `command_receipt@v0.2`，携带同一个 `event_id`。Dispatcher 私有日志保留调用方提供的精确 ID。

```mermaid
flowchart LR
    I[接口] --> D[Dispatcher]
    I --> S[技能]
    S --> D
    D --> H[硬件]
```

一个 Dispatcher 服务一个机器人的多个硬件部件。每个所选部件具有同名输入与输出，例如 `base`、`arm_left`、`arm_right`、`torso`、`head` 和 `gripper`。这些名字是部件端口示例，不是固定端口集合。一个机器人可以有多个 Dispatcher；每个硬件部件只有一个 Dispatcher 所有者。

Dispatcher 的实时图命令输入只接受 EOS 接口或技能来源。所有实时、数据类为命令的硬件输入（包括名为 `mode` 的输入）都必须使用精确绑定到该硬件节点及输入的 Dispatcher 输出。载荷类型相同或软件包声明路线并不授予执行器准入。仅声明的节点库端口不提供可执行命令路线。

**设置。** `parts` 必填，可包含 1–256 个绑定。每项必须包含字符串 `port`、`hardware_node` 和 `hardware_input`。模式拒绝额外字段。

命令入口通过显式进程内图边，把标准 `robot_command@v0.2` 信封发布至本节点的固定 `request` 输入。Dispatcher 检查信封目标是本节点，且目标部件匹配配置的 `parts` 绑定，再交给 owner 现有准入机制处理。入口不以服务调用方式调用 Dispatcher。独立的 `receipt: command_receipt@v0.2` Unix 输出标识 owner 为 Execute 保留的实际结果。请求排队不表示已经运动。Stop 请求通过相同 `request` 输入，使用 `op: stop`。

**System 2 回执读取。** Execute 使用当前 Run ID、修订和归属方本地的 Dispatcher 路径调用私有接口 `POST /v1/observe`。归属方返回该 Dispatcher 保留的最新 `receipt`。Execute 核对 Dispatcher 身份和命令的 `event_id`，旧命令的回执不能确认新请求的结果。即使生产者失联，归属方也会保留最后一条回执，直到本次 Run 清理完毕。

`request` 输入是可选的：仅通过 API 控制或使用现有类型化部件输入的图无需连接它。通过 `request` 提交命令时，图 `inputs` 可省略硬件特定部件输入。现有类型化部件输入仍支持合格的直接生产者。各硬件输入仍绑定其精确 Dispatcher 输出。`parts` 中不得使用保留名 `request` 与 `receipt`；重复部件名或硬件归属会拒绝验证。

## `eos.dispatcher.parts.control_remote@v0.2`

将 EI Execute 的 `command` 输出直接连到可选的 `request` 输入，Dispatcher 与 Execute 的快照来源须位于同一 EOS 实例。此节点沿用 `control_event` 的 `parts`、回执和局部 Stop 契约。`request` 使用由 Run 和修订围栏保护的 Foundation Unix 数据会话。`settings.max_command_bytes` 限制序列化命令信封的大小，范围为 256 至 32768 字节，默认为 32768。归属进程只接受声明的来源和端口，Dispatcher 检查目标及部件后提交准入。

**验证。** 运行 `cargo test -p eos-owner direct_sdk_request_preserves_dispatcher_target_stop_and_byte_bound`，验证目标匹配、字节上限及 Stop 后拒绝输入。运行 `cargo test -p eos-owner execute_reads_dispatcher_outcome_without_a_reverse_link`，验证两种入口的回执关联及对过期 Run 或修订的拒绝。

<a id="端口接口"></a>

## 端口接口

| 方向 | 端口 | 使用的契约 | 行为 |
| --- | --- | --- | --- |
| 输入 | `request` | `robot_command@v0.2`，`in_process`，事件 | 接收目标为本 Dispatcher 及所绑定部件的命令信封，或指定 Stop。 |
| 输出 | `receipt` | `command_receipt@v0.2`，`unix_socket`，事件 | 报告实际准入结果。 |
| 输入 | 所选部件名 `P` | 该部件硬件命令输入的精确类型描述符 | 接收一个类型化命令并执行准入检查。 |
| 输出 | 同名 `P` | 与输入相同的命令类型和载荷模式 | 准入后向对应硬件部件释放命令。 |

每对端口继承硬件输入的类型 ID、版本、数据类别、媒体类型、编解码、大小限制、传输与交付方式，不通过重命名改变这些契约。以下命令数据类别为 `command`，使用 JSON 对象，媒体类型 `application/json`，编解码 `json_v1`。硬件页及共享类型页拥有精确字段模式；字段与示例见对应契约。

硬件特定输入与输出对携带相同的运动命令形状。部件输出表示准入后的命令，不代表执行完成。运动载荷不会自动附加回执字段；实际准入结果使用独立 `receipt` 输出。不存在内置 `stop`、`cancel`、`enable` 或 `result` 端口。运行身份、截止时间、授权与持久命令 ID 由准入上下文处理，不应添加到拒绝未知字段的运动载荷中。硬件状态使用独立的[状态节点][doc:nodes.eos.hardware]。

<a id="验证与失败行为"></a>
**验证与失败行为：** 类型模式拒绝未知字段和无效数值。EOS 还检查硬件声明的关节、轴、坐标系、租约、健康、新鲜度与限值。准入关闭、过期上下文或无法确认的先前释放不会变成新的运动输出；不确定结果不能自动重试。

节点未定义多个生产者的仲裁或优先级选择，也不提供同步多部件事务。当前实现每个部件仅选择一个硬件输入，并拒绝重复选择同一硬件，因此同时具有 `command` 与 `mode` 的硬件不会自动得到两条受支持的路由。Run 要求每个执行器硬件节点均有所有者，并仅向命令 API 开放该所有者选定的输入。即使类型声明了 `mode`，未选中的 `mode` 输入仍不可调用。多个部件端口不保证并行执行或独立锁；同一 EOS owner 内可能共享硬件 worker。

每个 Dispatcher 拥有独立的准入子进程与持久日志。Stop 关闭准入并停止所拥有部件；它属于 owner 生命周期操作。[运行时设计][doc:design.eos.dispatcher]说明通用日志和释放机制；[EOS API][doc:interfaces.server.eos]定义 owner 请求和结果。端口定义见[注册表](../../../../../crates/eos-profile/src/registry.rs)和[有效端口派生](../../../../../crates/eos-profile/src/lib.rs)。

<a id="配置及时序"></a>
**配置及时序：** 所选硬件绑定决定命名端口集合；不存在通用默认部件列表。每对端口继承所选硬件载体和交付契约。命令到达时准入，没有周期输出频率或生成的默认命令。图边频率上限、适配器命令限制和命令期限分别检查；频率上限不授予运动权威。

<!-- doc-links:start -->
[doc:design.eos.dispatcher]: <../../../core/eos/dispatcher_cn.md>
[doc:interfaces.server.eos]: <../../../../api/server/eos_cn.md>
[doc:interfaces.server.eos.eos-package-node-contributions]: <../../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:node.eos-dispatcher.parts:en]: <../../../../../docs/specs/node/eos/dispatcher/parts.md>
[doc:nodes.eos.hardware]: <../hardware_cn.md>
[doc:system.overview]: <../../../../architecture_cn.md>
[doc:types.hardware.jointdeltacommandv02]: <../../../../api/type/hardware/manipulator_cn.md#doc-types-hardware-jointdeltacommandv02>
<!-- doc-links:end -->
