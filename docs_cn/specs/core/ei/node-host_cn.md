<a id="ei-单文件-sdk-运行时"></a>

# Python 节点发现与本地路由

[EI SDK][doc:sdk.ei.authoring] · [编写接口][doc:sdk.ei.authoring.node-authoring] · [English][doc:design.ei.runtime.sdk:en]

公开 `ei.lib.node` 将 Python 节点声明编译为既有目录，并通过 EI 所有者执行。[单文件示例][doc:ei.examples.singlefilepy]将载荷、设置、setup 与行为放在一个源文件中。全部 11 个可执行内置节点均采用 `ei.node` 中的 SDK 声明；7 个受门控或仅直接调用的条目也使用同一编译器，并保留执行拒绝码。公开身份、设置、精确路由与所有者输入限制保持不变。图声明、设置、直接适配器及节点专属推理／转换行为归 `ei/node/<layer>/<group>/`。可复用上下文构建器、模型客户端、EOS 客户端、Mission 服务及所有者组合留在 Core，通用 SDK 负责图生命周期。

## 设置、构建与发布

`@node` 执行不启动资源的 setup 探测，声明输入、输出、定时器和可选的本地精确路由。编译器检查设置能否表示为目录字段、处理函数签名、重复身份及载荷描述冲突。`Payload` 类型生成 JSON Schema，`Settings` 生成设置 schema 和目录字段。校验器和规范载荷描述在消息分发前缓存。运行时重新执行 setup，拒绝与发现阶段不同的声明。

**数据类型注册表：** `ei/lib/node/datatype.py` 负责声明、包导出和 System 目录的描述符组合与离线模式引用准入。它通过显式声明的 `jsonschema[format-nongpl]` 依赖检查模式方言和格式；类型适配器及归属语义验证仍独立。[共享数据类型契约][doc:sdk.node.unified-datatype-registration]拥有公开描述符和冲突规则。

已安装的 `ei.node` 模块是受信任的内置发现来源。发现过程导入带装饰器的类，但不启动资源，也不扫描任意工作目录。导入 Python 会执行模块代码，因此模块可信及 setup 无副作用仍是作者责任。部署继续由包验证和 Apply 控制。

## 图发布路由

共享[连接契约][doc:sdk.node.graph-edges]定义 `publication_router_v1` 准入。`contract/node/publication-router-v1.fixture.json` 下共享夹具供 Python 与 Rust 读取器复用。EI SDK 编译器在可执行本地定义上声明已实现能力；图不可用定义不声明该能力。IsOS 在 Apply 时检查端点兼容性；EI 验证投影并构建输出到输入的绑定，此路径不查找节点组合路由。旧精确路由保留给跨核心及其他明确支持的宿主。本实现不声明 EOS 通用路由器。

绑定选择单目标或扇出，为每个目标输入创建一个由全部生产者共享的逻辑 FIFO 积压。每个目标独立校验并拥有其值，处理器不能修改另一消费者的值。处理器只接收载荷。来源记录用于运行围栏及诊断，不要求应用检查发布者身份。多个生产者共享输入时，图不隐式增加 join 或按来源交接。此 FIFO 路径不实现优先级调度或交付限速，Apply 拒绝这些控制，最小速率偏好仍为建议值。

owner 在启动前通过 `Runtime.bind_input()` 编译图输入。图绑定调用 `Runtime.admit()`，不递归调用处理器；随后对这些已绑定端口显式调用 `Runtime.input()` 也使用相同 FIFO 准入。容量及字节上限来自目标实例已校验的执行设置；来源发布在准入等待期间共用其配置的截止时间。满队列等待可取消并受代次围栏约束。广播将剩余发布预算分配给尚未处理的目标，目标遭拒后继续处理后续目标。成功准入不等待回调完成；后续目标阻塞或失败时不重复已准入目标。慢消费者可能延迟生产者，部分扇出不回滚、不自动重试。Stop 唤醒等待准入并取消待处理工作。已有 owner 激活回执路径另行等待其既定输出证据；队列准入本身不是 EOS 接受回执。

EI 不增加硬件状态池：EOS 拥有观测保留，这些队列只是临时节点交付。**目标设计——尚未实现：** 异步外部 worker 发布、完整 service/action 协议及显式反馈边界仍属于 EI 后续工作。共享契约／夹具允许 Rust EOS 在实现自身准入、队列及 Stop 证明后采用相同兼容性与多连接规则。

## 所有权与并发

构造只准备节点，不调用 `on_start`。EI 所有者先构造全部节点并绑定路由，再启动 SDK 节点。启动输出等待图就绪，其暂存数量及字节分别受各来源实例的 `execution.queue_capacity` 与 `execution.queue_bytes` 约束；发布准入使用其配置超时。代次围栏拒绝旧运行输出，并在 Stop 前关闭发布准入；活动准入／回调必须静止，待处理队列项会取消，不保证交付。

每个节点共用一个串行回调通道。图交付使用上文 FIFO 准入路径。仅对未绑定独立输入的显式本地 `Runtime.input()` 调用，`direct` 在调用方同步执行并保留下游拒绝；`queue` 使用每输入有界积压，满时拒绝；`latest` 替换该输入尚未处理的值。两种后台策略共用一个工作线程，返回准入结果而非完成结果。后续回调失败会使 ready 为假。定时器共用该串行通道，并合并尚未执行的触发。频率是调度意图，不保证吞吐量。

`spawn` 数量由有效任务上限约束：非 null 的 `execution.task_limit` 覆盖装饰器，否则保留声明。任务获得取消事件并负责其 I/O 清理，可通过校验后的输出句柄发布。作者须同步任务与回调共享的可变状态。处理函数及生命周期钩子均为同步函数，异步函数或返回的 awaitable 会被拒绝；阻塞 I/O 使用可取消的受监督任务。

`Reject` 表示可恢复的领域拒绝；schema 错误及队列满也拒绝准入。其他回调异常记录失败、关闭后续工作并取消任务。诊断只记录异常类型及经审查身份，不记录原始载荷。所有者保留的输出历史有界。直接扇出顺序执行：后一个消费者拒绝时，前一个可能已接受，不提供原子事务。

## Stop 与时钟域

Stop 先关闭节点准入、取消任务、清空待处理工作，并运行 `on_stop` 中断自有 I/O，再于配置期限内等待回调、调度器、工作线程及任务退出。超时或清理失败属于未确认 Stop；所有者保留引用并返回失败，不宣称静止。作者必须确保 I/O 可取消，不留下未托管线程。非 null 的 `execution.stop_timeout_s` 优先于装饰器的常量或数值设置字段，范围为 (0, 60] 秒。

注入时钟保留源及本地测量域。生命周期期限使用宿主单调时钟，避免暂停的模拟时钟阻止取消。不能直接相减无映射关系的时钟域时间戳。

外部 `ei.owner.stage.v1` 工作进程适配器只支持直接同步交换；该协议无主动输出通道，因此拒绝定时器、queue/latest、spawn 和启动输出。包节点元数据无法保留所有者专用输入的图准入限制，因此 worker 也拒绝此类输入。不能将本地 SDK 能力视为每种工作进程载体都支持的能力。EI 到 EOS 的命令仍须经过配置路由及 EOS dispatcher 准入。

## 发现与组合

[运行时][doc:design.ei.runtime.runtime] · [English][doc:design.ei.runtime.sdk:en] · [内置节点 SDK][doc:sdk.ei.authoring.compiled-definitions] · [基础库 SDK][doc:sdk.ei.library.foundation]

System 在启动时仅递归从已安装的可信 `ei.node` 包发现装饰类，将无资源副作用的 setup 编译为 `NodeDefinition`，先排序校验再发布只读清单；无效声明阻止不完整清单。setup 目录、位置查找、设置准入、图可用性、桥接/路由/结构声明与运行时构造都消费同一清单。贡献节点仍仅来自 IsOS 验证的包存储，保持既有 ABI/worker 协议。

每次 Run 校验不可变图投影，使用当前运行/修订和有效设置构造选定实例并检查就绪。可用性代码保留规划器与仅直接调用拒绝。owner 回调保持既有输出路由，元数据不会合成边。启动回滚与 Stop 保持既有清理和未确认停止语义。发现不探测后端，也不加载原生库或模型权重。

## 本地投递与激活

**范围：** 以下阶段组合属于可复用的进程内 StageRuntime，不是当前编排的 Mission→EOS 图。值与直接调用契约属于 [worker SDK][doc:sdk.ei.worker]。

<a id="阶段组合与运行时值"></a>

**阶段组合与运行时值：** 发现 → 证据准入 → 上下文 → Mission 选择 → 规划提案 → 执行记账 → Link → EOS构成闭环。EOS 结果返回证据和 Mission 状态；监控报告后端健康与降级状态。共享值、目录和端口位于[worker 与阶段参考][doc:sdk.ei.worker]，默认运行配置位于各节点页。

<a id="准入错误与兼容行为"></a>

**准入、错误与兼容行为：**

**正常：** 完整发现代际使 link ready；证据经过 perception/context；已选 Mission 产生提案；执行接口解析并验证精确 primitive，再经 Link 提交；EOS 终结结果回到证据链：**空输入：** 没有 Mission 或可选观测时阶段等待，不编造数据：**错误、重复、过期：** 所属阶段用稳定事件码、节点 ID 和关联 ID 拒绝：**不可用、部分结果：** 必需的发现阻止 ready，可选模型/记忆可降级：**超时、取消：** 在 EOS 终结证据到来前保留 pending/failed，不能推断物理完成：**重启：** 读取 checkpoint，创建新的 run ID，重新发现 EOS 并核对未决操作，不重放。

图边调度器可以优先和限速传递证据，执行使用当前注册表并保留持久操作身份。有界 observation/context 队列溢出时要计数并记录日志；终结结果事件不能被静默丢弃。EI 不再拥有安全阶段或紧急旁路。

<a id="激活数据传递-mvp"></a>

**激活数据传递 MVP：** IsOS 触发的演示路径从私有所有者 `/v1/activate` 路由进入 EI。所有者按选定图和运行依次执行输入 → 意图节点。这些阶段原样传递激活封套；EI 不选择关节数值。现有受管工作进程继续提供进程就绪状态和生命周期。只有在该进程存活且本次运行的 EOS 所有者套接字可用时，所有者才转发事件。随后由 EOS 负责命令接纳及模拟机械臂运动。所有者套接字串行处理 Activate 和 Stop，因此 Stop 在结束工作进程前关闭新事件接纳。EOS 传输结果不确定时，EI 向 IsOS 报告且不重试。

保存图保持意图 → EOS。[IsOS 投影适配器][doc:interfaces.server.isos.ei-to-eos-projection-compatibility]通过受限来源标签兼容未修改的 EOS 读取器，不执行 EI 安全阶段。

<a id="机械臂状态观测"></a>

**机械臂状态观测：** EI 机械臂状态节点可通过本地图边处理显式交付的带类型观测。所有者不再轮询 EOS，也不提供 `/v1/monitor`；当前演示通过 IsOS 读取 EOS 状态池。缺少阶段输入时不构成边，节点也不会收到值。所有者在向 EOS 转发前仍检查完整的激活路径。

目标主链是逻辑认知闭环，不是已实现的循环静态图。当前本地阶段组合是 DAG；反馈需要明确状态／事件归属与有界 Mission 迭代。全局神经网络模型管理、工具、学习式 EI 技能、信念及独立评估仍是源码占位，不是图节点。

<a id="注册上下文链"></a>

**注册上下文链：** 当前注册图路径为部件状态 → 部件上下文 → 上下文编译器 → 模型推理 → 语义动作转换器 → 原语提案。编译和推理轮询由 owner 显式输入驱动，遥测更新不会自行触发模型调用。编译请求同时为转换器建立请求/上下文围栏。此路径尚未接通 Mission 执行与 EOS 提交。上文进程内组合保留独立的内部观测存储和阶段格式；新图链不依赖已移除的公共准入、意图上下文和机械臂状态节点。

**调试快照：** System 归属方的 node_debug.py 在启动前注册所选运行时端口，从正常发布回调中为每个输出保留一个有界不可变快照，并在短锁内分配每端口序号。读取不调用节点回调；媒体/大载荷只保留摘要。调试发布要求实例允许列表，并使用普通类型化运行时输入准入。访问前检查生命周期围栏和 worker 存活；IsOS 在投递后复查 run。[服务器契约][doc:interfaces.server.isos.post-apiisosv1nodesdebug]拥有精确字段和错误定义。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [上下文、推理与任务执行][doc:design.ei]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core/ei</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [外部服务发现与观测准入](bridge_cn.md)
  - [上下文与提示词组装](context_cn.md)
  - [决策：从 Mission 语义到原语执行](decision_cn.md)
  - [模型客户端与推理生命周期](inference_cn.md)
  - [EI 库接口](library_cn.md)
  - [记忆与召回](memory_cn.md)
  - [任务调度与生命周期](mission-queue_cn.md)
  - [EI 节点编写与发现](node-sdk_cn.md)
  - [任务运行时的监督与恢复](supervision_cn.md)
  - [EI worker 与宿主接口](worker_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.ei]: <../ei_cn.md>
[doc:design.ei.runtime.runtime]: <supervision_cn.md>
[doc:design.ei.runtime.sdk:en]: <../../../../docs/specs/core/ei/node-host.md>
[doc:ei.examples.singlefilepy]: <../../../../ei/examples/README_cn.md#doc-ei-examples-singlefilepy>
[doc:interfaces.server.isos.ei-to-eos-projection-compatibility]: <../../../api/server/isos_cn.md#doc-interfaces-server-isos-ei-to-eos-projection-compatibility>
[doc:interfaces.server.isos.post-apiisosv1nodesdebug]: <../../../api/server/isos_cn.md#doc-interfaces-server-isos-post-apiisosv1nodesdebug>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.ei.authoring]: <node-sdk_cn.md>
[doc:sdk.ei.authoring.compiled-definitions]: <node-sdk_cn.md#doc-sdk-ei-authoring-compiled-definitions>
[doc:sdk.ei.authoring.node-authoring]: <node-sdk_cn.md#doc-sdk-ei-authoring-node-authoring>
[doc:sdk.ei.library.foundation]: <library_cn.md#doc-sdk-ei-library-foundation>
[doc:sdk.ei.worker]: <worker_cn.md>
[doc:sdk.node.graph-edges]: <../../../api/node/data-and-connections_cn.md#doc-sdk-node-graph-edges>
[doc:sdk.node.unified-datatype-registration]: <../../../api/type/descriptors_cn.md#doc-sdk-node-unified-datatype-registration>
<!-- doc-links:end -->
