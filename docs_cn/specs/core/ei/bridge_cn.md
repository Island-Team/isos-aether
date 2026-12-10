<a id="ei-bridge-设计"></a>

**运行范围：** 本页描述可复用领域机制。当前图 owner 及其显式节点组合见[运行时监督][doc:design.ei.runtime.runtime]；已退役的独立 Agent 不再自动启动这些服务。

# 外部服务发现与观测准入

Bridge 负责外部观测准入、EOS 发现与操作交换、操作端投影和后端健康。Cognition、Mission 消费经过验证的领域值；System 组合这些服务。线格式由共享契约及服务端、SDK 参考定义。

[上下文、推理与任务执行][doc:design.ei] · [服务端契约][doc:interfaces.server.ei] · [EOS 客户端 SDK][doc:sdk.ei.library.eos-client-calls]

<a id="link"></a><a id="fleet"></a><a id="registry"></a><a id="doc-design-ei-runtime-bridge-discovery-and-registry"></a>

## 发现与注册表

Link 为每个配置的稳定机器人别名持有一个 EOS 客户端。初始化发布完整的运行身份、设备、资源和带版本能力代次。强制重新发现原子替换该别名，同时保留其他别名。初始化前依赖发现的读取会失败，不返回具有权威含义的空数据。必要发现失败阻止执行；EI 不隐式启动模拟器或替换失败端点。关闭客户端时，先使发现结果及注册绑定失效，再释放 gRPC 通道；复用时必须重新完成完整发现。

注册表将发现绑定与规范动作 schema 关联。只有 ready 绑定进入可执行查找；降级和不可用绑定仍供诊断使用。未知版本、无效目标、缺少必要限值和重复复合身份均拒绝。解析保留机器人别名、作用域及设备身份，拒绝歧义。规范 schema 本身不能创造设备或可执行能力。

操作端和规划器可见性分别过滤。仅供操作端的 primitive 不进入模型提示。原生 EOS skill 使用独立元数据目录：发现不可用时以降级快照替换旧声明，无效元数据拒绝，依赖规划器隐藏 primitive 的 skill 不进入规划提示。协调使用同一当前注册表选择 ready 候选。

**限制。** 第一个配置端点提供聚合场景投影。发现尚不能推导区域或站点可达性。

<a id="contracts"></a><a id="perception"></a><a id="doc-design-ei-runtime-bridge-observation-admission"></a>

## 观测准入

Link 先启动资源 watch，再执行首次读取；通知后重读，并以有界周期重读覆盖丢失通知。相机采集由显式请求触发。只有通过规范 schema 的类型化快照进入准入。契约加载器只读根契约资源；重复 schema 身份、无效注册表以及类型与 schema 不一致均在状态变更前失败。

准入同时限制待处理队列和各类历史。可替换状态按种类和来源合并；首次出现的新身份若超容量则拒绝。语音、故障、primitive 结果保持事件语义。分发只暴露只读投影，不转移队列所有权。排空为每个出队项标记完成；关闭取消阻塞等待，不生成最终观测。

断连保留最后的类型化快照，但不会使其重新变新。来源序列、测量时钟及归属在准入后保留。空历史、缺失设备、禁用传感器和空场景含义不同。面向模型的语义渲染及省略规则属于[上下文组装][doc:design.ei.cognition.context]，不改变来源快照。栅格地图只有已检查类型，尚无生产者或准入路径。

### 统一证据窗口

内部 `EvidenceSample` 和带版本的 `EvidenceWindow` 表示保留模态、来源与标定信息、坐标系、单位、采集及到达时间、序号、不确定度、有效性，以及经过模态校验的载荷。数值载荷保留其形状；浮点数值必须处于声明 dtype 的有限取值范围内。语义事件最多包含 64 个属性，字符串属性值最多为 4,096 个 Unicode 字符。图像和深度资源使用内容寻址引用，不读取资源字节。

`align_evidence` 围绕显式决策时间，在有界采集时间窗内组织异步样本。它排除过期样本、拒绝未来样本和重复来源身份；缺失的请求模态以 `present=false` 和空样本表示。它不执行插值、不将模态强制转换为相同数值形状、不读取引用资源，也不执行学习式融合。此类型化基础不替换当前 EOS 摄取路径，也不准入执行器命令。

<a id="execution"></a><a id="doc-design-ei-runtime-bridge-operation-identity-and-reconciliation"></a>

## 操作身份与协调恢复

ActionExecutor 解析精确的当前能力并验证参数，再由 Link 提交。提交前持久化仅属该 owner 的操作身份。接受提交仍属待定；只有匹配的 EOS 终态回执才能结算。拒绝、失败、取消、超时和结果未知均不能变成成功。

回复或 watch 丢失后查询原身份。协调恢复失败保留不确定性并阻止后续写入；重启查询待定身份而不重提。显式取消仅用于可取消操作，最多等待五秒终态边界。Link 保留 EOS 传输状态并在关闭时释放连接。Mission 负责 Plan 修订与调度；Bridge 负责操作交换和持久执行记账。EI 不增加物理安全门，也不绕过 EOS Dispatcher。

## 操作端投影

每个可替换存储持有不可变快照及进程内递增版本。订阅先读当前值，再接收更新替换。空存储不虚构领域值；Stop 结束等待而不伪造最终帧。稳定机器人、设备键防止同名设备混合。目录确定性排序，保留来源归属，并区分空场景与尚未收到场景。

外部类型化处理器与序列化位于 core/bridge/operator；领域记录留在 Cognition、Mission、Bridge。请求先验证再修改状态。监听绑定失败则启动失败。客户端断开取消流等待。有效 EOS 否定确认仍是操作结果；传输或无效确认是交换失败。队列饱和丢弃后续观测不能改变已返回的确认。

Ink TUI 使用 IsOS 的进程、就绪及日志投影，通过 IsOS 发出生命周期请求；不直接连接 EI 操作端流，也不监督 EI 子进程。客户端显示及协调恢复算法属于[工作台][doc:design.isos.ui.webui]。

<a id="health"></a>

## 后端与进度监控

受监督心跳依次探测后端，在跨过阈值的失败周期只报告一次故障，并在失败后强制完整重新发现。恢复清除计数并发出恢复观测。活动 Mission 的本地结果年龄与 Mission 年龄均达到停滞阈值后才报告。持续时间使用本地单调时钟，不使用 EOS 时间戳或墙钟变化。新结果或 Mission 完成重新启用检测。每周期只中断一次认知，不发出物理 Stop。

<a id="cpu-owner-data-lane"></a><a id="eos-ei-dataflow-results"></a><a id="doc-design-ei-runtime-bridge-cpu-owner-data-lane"></a>

## CPU owner 数据通道

System 分离数据会话机制、私有 Unix 交换和有界日志。具体激活及回执路径策略位于 trigger 节点旁；Core 接收 owner 状态与回调，不嵌入内置 ID。

Linux owner 适配器通过 isos-foundation 和 isos_foundation.transport 复用持久 Unix 流及密封不可变 memfd 快照。[基础设施契约][doc:sdk.infra]定义帧、对端与运行准入、描述符、预算及回退。各 owner 使用独立有界数据监听，残缺帧和空闲客户端不占用生命周期 socket。分发仍遵守 owner 锁和串行状态修改；独立传输不代表领域执行并行。

EI 按 owner 路径及运行／修订缓存一条出站通道。首次并发发布共享正在进行的握手。短时缓存锁保护替换及移除，不覆盖 socket I/O；Stop 清空缓存并关闭 socket 收发，唤醒阻塞的握手与回复等待。失败只能移除原通道，不能移除之后的替代通道。

接收映射在领域分发与确认前释放。连接及帧等待均有界。Stop 关闭准入及全部会话，新运行使用新身份。不确定交换不经旧 socket 重放。不可变快照避免可变复用竞争，但仍付出分配、复制、密封及映射成本。当前适配器解析 JSON，尚无通用原始张量、图像节点端口或 GPU carrier。

**资格范围。** 真实 owner、进程及本地 EOS stub 检查覆盖操作身份、协调恢复、栅栏和 Stop，不证明物理运动或整部署延迟。复现见[开发检查][doc:contributing.verify-the-changed-boundary]。通用二进制图投递及已安装后端持续运行资格仍属后续工作。

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core/ei</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [上下文与提示词组装](context_cn.md)
  - [决策：从 Mission 语义到原语执行](decision_cn.md)
  - [模型客户端与推理生命周期](inference_cn.md)
  - [EI 库接口](library_cn.md)
  - [记忆与召回](memory_cn.md)
  - [任务调度与生命周期](mission-queue_cn.md)
  - [Python 节点发现与本地路由](node-host_cn.md)
  - [EI 节点编写与发现](node-sdk_cn.md)
  - [EI Agent 运行时的监督与恢复](supervision_cn.md)
  - [EI worker 与宿主接口](worker_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.ei]: <../ei_cn.md>
[doc:design.ei.cognition.context]: <context_cn.md>
[doc:design.ei.runtime.runtime]: <supervision_cn.md>
[doc:design.isos.ui.webui]: <../isos/workbench_cn.md>
[doc:interfaces.server.ei]: <../../../api/server/ei_cn.md>
[doc:sdk.ei.library.eos-client-calls]: <library_cn.md#doc-sdk-ei-library-eos-client-calls>
[doc:sdk.infra]: <../../../api/node/infra_cn.md>
<!-- doc-links:end -->
