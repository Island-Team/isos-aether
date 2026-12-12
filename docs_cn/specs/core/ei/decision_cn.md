# 决策：从 Mission 语义到原语执行

[English][doc:design.ei.mission.decision:en] | [上下文、推理与任务执行][doc:design.ei] > 决策：从 Mission 语义到原语执行

Decision 将已准入的 `MissionRecord` 转为可编辑的语义 Plan、已验证的原语屏障和持久化的 `PlanRecord`。模型解释目标并提出变更，确定性代码解析、验证、调度、记录和发送动作。动作经 Decision、执行记账和连接链路送达 EOS，确认结果作为 `result` 观测经感知返回。

**运行范围。** 本页描述可复用领域机制。当前图 owner 及其显式节点组合见[运行时监督][doc:design.ei.runtime.runtime]；已退役的独立 Agent 不再自动启动这些服务。

## 设计与边界

该子系统保持五项不变量。

1. Mission 是目标，Plan 是可变工作状态。 模型可以新增、编辑、完成、重试、失败或删除符合条件的语义步骤，但不能改变已准入的 Mission。
2. 快速控制器是唯一的模型执行授权者。 它使用 `none` 推理模式，每次回复至多产生一个就绪屏障，并且是唯一能让输出变成 `ActionInvocation` 的模型通道。
3. 慢速推理器只提供语义建议。 它可以通过原子比较交换替换未来 Plan 结构，但不能输出原语，也不能结束 Mission。
4. 确认不等于物理事实证明。 EOS 接受只表示请求已被接收。必需结果会停留在 `verifying`，直至新鲜证据完成它们。
5. 记录只反映越过执行边界的工作。 尚未执行的建议可以丢弃；已接受屏障在发出前建立检查点，结果稳定后再次建立检查点。

```mermaid
flowchart LR
  ingress["Mission 队列"] --> serial["规划器"]
  ingress --> coord["协调器"]
  context["上下文"] --> serial
  controller["控制器"] --> serial
  reasoner["推理器"] -->|"仅语义编辑"| serial
  serial --> execution["ActionExecutor"]
  coord --> execution
  execution --> link["Link / EOS"]
  link --> results["结果观测"]
  results --> context
  serial --> memory["记忆"]
```

串行 `DecisionPlanner` 使用上下文、召回计划和观测，并将 `PlanRecord` 写入工作记忆和情景记忆。快速控制器和慢速推理器为规划器提供输入。可选协调器与规划器共用 `ActionExecutor`。

决策子系统不拥有 Mission 准入、感知保留、后端传输或记忆存储引擎。它通过 `MissionQueue`、`Admission`、`ContextBuilder`、`ActionExecutor`、`PrimitiveRegistry`、`DecisionModel` 和记忆存储接口消费这些契约。

## 数据模型

`core/mission/decision/decision.py` 拥有受监督的 `decision_entry` 循环，`planner.py` 编排单个 Mission。纯语义编辑、依赖准入及结果聚合归 `plan.py`，面向模型的上下文及有界结果渲染归 `context.py`。`decision/__init__.py` 显式导出现有入口。这些服务由所有者／操作员组合复用，保留在 Core，与尚不可执行的图规划器声明分开。

`MissionRecord` 提供身份、指令文本、来源/起源、优先级、可选模板身份和生命周期状态。规划器不会把其他待处理 Mission 复制进当前 Plan。

`PlanStep` 是带稳定 ID 的语义句子，状态为 `pending | running | verifying | done | failed`，并包含最新命令文本、可选原因与证据、`after` 依赖，以及两项约束：`required` 步骤禁止编辑或删除，`terminal` 步骤必须成功后才允许 `final`。

控制器回复被规范化为 `CommandReply`：零个或多个 `PlanEdit`、组成一个屏障的零个或多个独立 `ActionInvocation`、可选 `reason` 请求、可选的下一推理强度，以及 Plan 步骤 ID 或终结答案。解析是全有或全无的；格式错误的行不会产生部分执行。

`StepRecord` 记录一个已执行屏障：从 1 开始的序号、聚合结果、原因、令牌数、解析重试数、规划/执行时长、选中的语义步骤、已应用编辑，以及每个原语对应的 `ActionRecord`。`PlanRecord` 汇总 Mission 元数据、最终语义 Plan、全部已稳定屏障、注释、结果/错误、结局、修订号和模式版本，是 plans-as-memory 的持久化制品。

协调模式使用独立的 `Profile`：版本化 TOML 作业说明，包含不解析的语义 `intro` 和经过验证的 `ProfileStep` 有向无环图。每个步骤声明原语、依赖、标签、对象输入/输出、可选区域/工位、预计时长和参数。

## 串行流水线

1. **选择并标记 Mission：** 默认入口选择优先级最高的待处理 Mission 并标记为运行中。同一时间只执行一个串行 Mission。
2. **恢复持久状态：** 若启用预载且存在可恢复记录，则复制已稳定屏障和语义 Plan。原先处于 `running` 的 Plan 步骤转为 `verifying`；其结果未知，命令不得被盲目重放。
3. **初始化 Plan 并召回：** 选中的 Mission 模板可提供受保护的初始步骤。召回依次查询已审查的 reference plan、episodic plan、可用时的向量结果及相关文档摘录。记忆关闭或没有匹配项时省略该段，执行继续。
4. **识别确定性捷径：** 未模板化、未恢复且完整指令恰为一个带完整目标的原语命令时，先解析并通过注册表预检。有效命令无需控制器调用，直接成为带检查点的屏障；无效命令在发出前失败。自然语言和复合工作走常规循环。
5. **构造控制器请求：** 静态提示段组成 system message。受令牌预算约束的最后一条 user message 包含当前 Mission、Plan、召回、结果账本、感知、触发原因、存在时的陈旧对端参考，以及最新动态上下文。控制器始终使用 `none` 推理强度。
6. **推理期间持续监视：** 模型集群不可用时，可用性门会取消 completion，并在恢复后重试。调度器或后端健康中断可以取消推理或冷却等待。
7. **隔离陈旧输出：** 若推理期间 Plan 代次或动作上下文改变，则丢弃控制器/推理器回复。连续 `body` 遥测和决策自身产生的 result 记录不会单独使回复失效；其他相关上下文会。陈旧对端回复可作为有界建议文本出现一次，但绝不能作为可执行输入。
8. **原子解析与验证：** 命令语法、Plan 编辑规则、依赖/就绪规则、必需/终结约束、原语注册表、显式目标、参数形状、成功动作防重放及屏障独立性均在动作运行前检查。无效回复会把可操作的验证反馈送入下一次快速请求。
9. **按需启动推理：** `reason <cause>` 是进入慢速通道的唯一方式。控制器可以只请求推理，也可在请求推理的同时提供当前可安全执行的工作。推理器接收相同语义状态，并且只能返回完整的 Plan 编辑集合。
10. **发出前建立检查点：** 选中的 Plan 步骤变为 `running`，附上确切命令，并在调用执行接口前发布工作态和实时态。此时崩溃会恢复为未知屏障，而不是静默重放。
11. **执行屏障：** 仅当显式资源声明不重叠时，同一屏障内的调用才可并发；技能声明整个机器人。原语调用独立经过 `ActionExecutor`。技能必须使用精确的已发现版本，其依赖全部对规划器可见，参数与结果按公布模式验证，并受同一单步超时限制（不超过 EOS 的一小时上限）。
12. **回灌结果：** 每个动作产生 `ActionRecord`、活动更新和 `kind="result"` 观测。全部成功会把普通步骤置为 `done`，必需步骤置为 `verifying`；任何拒绝/失败都会置为 `failed`；超时是中止且未知的动作结果。失败屏障会使后续已缓冲屏障失效。
13. **继续或结束：** 下一次控制器请求可见已稳定账本和新鲜上下文。只有必需步骤已稳定、终结步骤已成功、编辑合法且答案不宣称未执行工作时，`final` 才被接受。若编辑明确使整个 Plan 失败，则 Mission 失败，而非仅因终结文本可解析就成功。可选的最终语音本身也是正常原语调用，失败时可使 Mission 失败。
14. **持久化并稳定 Mission：** 每种退出路径都会发布最终实时 Plan。启用记忆时，规划器写入 episodic/index 状态并清除 working 状态。Mission 入口随后在 Mission 表中标记成功、失败、挂起或抢占。

## 控制器命令语言

Plan 编辑必须位于 `reason`、`step` 或 `final` 之前。允许空行及外围代码围栏；本通道不接受 JSON。

```text
effort none
plan add inspect "Inspect the target and retain observable evidence."
plan edit inspect "Inspect all visible sides of the target."
plan complete inspect "Fresh image confirms the target is intact."
plan retry inspect
plan fail inspect "The camera remains unavailable."
plan remove optional_note
reason occlusion requires a recovery route
step inspect
camera.capture@robot-a/camera-0 mode=rgb intent="collect verification evidence"
```

`final <supported outcome>` 必须是唯一终结命令，但之前可附带合法 Plan 编辑。它不能与 `reason`、`step` 或动作行共存。`step <id>` 必须至少包含一个动作。原语语法为 `name@robot/device key=value`；技能语法为 `skill name@version robot=alias key=value`。技能必须指定精确版本与机器人。标量布尔值、null、整数、浮点数、逗号列表和特殊列表字段会被确定性规范化。

解析器拒绝重复键、错误引号、多个终结形式、执行开始后的编辑、并发屏障中的共享资源及可证明存在依赖的调用。随后注册表与执行验证会拒绝未知／歧义原语、无效目标、参数形状错误及未授权的 operator-tier 命令。

## 控制器/推理器并发

```mermaid
stateDiagram-v2
  direction LR
  state "执行" as Execute
  state "规划" as Planning
  state "完成" as Finished
  state "失败" as Failed
  state "中止" as Aborted
  [*] --> Execute
  Execute --> Planning: reason
  Planning --> Planning: 独立屏障
  Planning --> Execute: 提交
  Planning --> Execute: 舍弃
  Execute --> Execute: 结算或纠正
  Execute --> Finished: 合法 final
  Execute --> Failed: 策略失败
  Execute --> Aborted: 关停或抢占
```

控制器输出 `reason` 后开始规划，期间仍可执行独立的当前屏障。推理器编辑提交，或回复无效、失败、陈旧时，均回到执行。屏障结算或回复纠正后继续执行。终结策略失败时结束任务。

推理器只能使用其独立绑定所支持并配置的 `low`、`medium` 或 `high` 模式。不支持的绑定能力会导致组合或 Mission 失败，而不会静默改变认知策略。

## 调用策略、预算与重试

每次调用都有触发类型：`mission_start`、`step`、`parse_retry` 或 `fault_interrupt`；提议器另使用 `proposal_event` 与 `proposal_idle`。待处理中断会把下一次规划器触发提升为 `fault_interrupt`。普通调用遵守 `min_call_interval_s`；中断绕过冷却，使紧急状态能及时重新判断。

`mission_token_budget = 0` 表示无限制。正预算由控制器和推理器共享。策略在调用进行前预留容量，完成后以服务商报告的 prompt 加 completion 用量替换预留。预算耗尽会拒绝包括中断在内的所有触发并使 Mission 失败；取消会释放预留。

成功返回但无效的控制器回复会增加连续计数，并携带验证反馈重试；有效回复重置计数。达到 `max_invalid_replies` 时 Mission 失败。模型传输失败则不同：同一逻辑请求以 `model_retry_initial_s` 到 `model_retry_max_s` 的指数退避无限重试；关停和中断可取消等待。模型不可用会暂停所有认知通道并取消活动 completion，直至恢复。

`max_steps = 0` 表示不限制已执行屏障数量；正上限只计恢复历史之后的新屏障，到达上限时 Mission 失败。`step_timeout_s` 限制每次执行／发出调用。超时不证明真实世界中的失败：它记录未知／中止的动作，并把不确定性返回规划。

## 抢占、取消、关停与重启

抢占只在安全边界检查：另一模型调用或屏障开始之前；不会重放动作，也不会假装撤销正在进行的物理动作。更高优先级胜者会中止当前 Plan，写入调度器注释；`MissionQueue` 根据容量和 `max_preemptions` 决定该 Mission 是否能回到 pending。operator 来源 Mission 始终高于 self-proposed Mission；同类替换使用配置的差值和老化分数。

调度器或后端健康中断会取消陈旧推理，把来源与详情写入历史及注释，再从快速通道重新进入。EI 没有安全模型哨兵或紧急锁存。

正常关闭取消子模型任务、记录中止 Plan，并挂起符合条件的 Mission。启用 `mission_preload = true` 时，重启恢复该状态，已结算屏障绝不重放。技能启动后及每次快照后立即保存执行身份与最新 watch 序列；重启使用 `GetExecution` 并恢复 `WatchExecution`，不再调用 `StartExecution`。EOS 执行缺失时记录未知，其语义步骤保持 `verifying`；检查点中处于 `running` 的原语步骤同样转为 `verifying`。关闭预载时，新启动会清除持久化的非终态 Mission 历史。

## 提议器流程

提议器是可选的非推理通道，把感知转换为候选 Mission，但绝不执行动作。它在出现新的 `hearing` 或 `detection` 时唤醒；仅在无运行中或待处理 Mission 时由空闲计时器唤醒。突发事件经防抖后合并处理。若没有非 body 观测或 Mission 生命周期变化，重复空闲 tick 不会再次消耗调用。

回复是一个紧凑 JSON 对象。提议的 urgency/value 会被限幅，成本由召回估计，同时检查 self-origin pending 容量，并由 Mission 准入去重后以 `self` 起源提交。启用模板时，只接受精确的白名单模板 ID，并以规范 Mission/Plan 替换模型措辞；未知 ID 被丢弃。只需一个已公布原语即可完全满足的请求可变为精确目标命令并使用确定性直达路径；复合意图保持自然语言。格式错误、空、噪声、重复或能力不支持的感知可不产生提议。模型错误退化到下一次事件/空闲机会，不阻塞 operator Mission。

## Profile 与协调模式

当 `[decision.coordination].enabled = true` 时，协调器替换串行规划器入口，而不是与其并列的额外执行器。

1. Profile writer 把 Mission 文本、实时原语目录和最新有效 Profile 目录发给绑定推理器的模型。
2. 它提取围栏内或原始 TOML，禁止未知字段，并验证名称/步骤 ID、非空步骤、唯一 ID、已知依赖、无环依赖图、正时长和已注册原语名。
3. 无效输出最多按 writer 尝试上限重试，并反馈最后一条精确错误。耗尽后 Mission 失败且不存储任何内容。有效 Profile 保存为 `<name>.v<version>.toml`；相同版本保存会覆盖该文件。
5. 有界 task board 实例化 Profile。根步骤从 `ready` 开始，有依赖步骤保持 `waiting`。board 已满会使准入失败，而不会逐出其他作业。
6. EOS discovery 为每个公布原语且 alive/admitted 的设备生成一个 bidder。设备不健康、缺少原语或无法服务显式工位时，bidder 弃权。空工位元数据表示未知/任意，并把最终准入留给 EOS。
7. 每轮拍卖使用执行时长、区域切换、原语切换、当前价格和拥塞负载，将依赖已就绪步骤分配给不同空闲 bidder。平局结果确定。没有可行 bidder 或达到 64 轮上限时，步骤保持 ready，等待后续 tick；系统绝不虚构可行性。
8. zone lease 防止共享工作区被并发占用。当前协调器在区域已被持有时推迟申请者；该路径不启用运行步骤 lease 抢占。非持有者释放 lease 是幂等无操作。
9. 每个 bidder 有一个串行 executor 队列；不同 bidder 和 Mission 可以并发。协调器在需要时注入 `part_id`，并通过同一执行接口发送调用，受 `step_timeout_s` 限制。
10. 接受会把步骤置为 `done`、释放已承诺负载/区域、开放新的依赖就绪步骤，并在所有步骤完成时完成 Mission。超时、执行拒绝或后端拒绝会把步骤与 Mission 置为失败；下游步骤永远不会就绪。每个结果也会作为决策 `result` 观测准入。
11. 重发现可以新增执行器、把消失的执行器标为不健康、刷新能力，并在恢复后替换降级的默认 bidder。消失 bidder 上已排队工作允许继续排空；新拍卖排除不健康 bidder。重发现错误按 best-effort 处理，并在下一周期重试。

协调模式目前不持久化实时 board、拍卖或 lease 状态，也不使用串行规划器的语义 `PlanRecord` 恢复路径。因此进程重启会从 Mission/Profile 输入重新构造协调工作，而非恢复精确的运行中 board。

## 条件与结局

**空或缺失数据。** 无召回、无 Profile 目录、无就绪步骤，都是合法的无操作/等待状态。空模型回复、空 Profile、空屏障或空终结答案无效。

**格式错误或超大数据。** 严格的 Pydantic/TOML/命令解析拒绝错误形状。动态提示段按优先级排序并受令牌预算约束；必需段始终保持权威。服务商截断通常表现为无效回复，并遵循纠错上限。

**重复数据。** 重复命令键、Profile 步骤 ID、Plan 无效编辑、相同成功 primitive/target/arguments 的重放及重复 Mission 提议，在各自所属边界被拒绝或抑制。重复流式帧更新同一个 exchange，不增加请求总数。

**陈旧或部分数据。** Plan/上下文变化隔离模型输出；失败屏障丢弃依赖的缓冲工作；部分命令解析不会执行任何内容。连续 body 遥测有意不触发失效，但发出时仍执行执行和注册表检查。

**依赖不可用或降级。** 缺少可选记忆只移除召回/持久化；缺少向量索引退化到关键词召回；模型丢失暂停/重试认知；bidder 丢失停止新分配。

**取消。** 关停、可用性丢失、中断和胜出的推理器提交会取消或隔离子工作并排空任务。发出前取消不产生动作记录；发出前检查点之后取消则恢复为未知/verifying。

**终结行为。** 串行模式成功需要合法最终答案，协调模式成功需要所有 Profile 步骤完成。验证耗尽、令牌/步骤上限、显式全 Plan 失败、最终语音失败、Profile/board 失败或协调步骤被拒绝都会失败。关停与调度器抢占是中止/挂起，不会虚假成功。

## 配置与可观测性

`ei.toml` 读取器为显式组合决策服务的调用方提供以下默认值。托管图节点从已 Apply 的图中解析自身设置。相应字段设为零时，分别禁用任务步骤上限、模型 token 预算或普通调用冷却时间。

```toml
[decision]
max_steps = 0
max_invalid_replies = 3
model_retry_initial_s = 1.0
model_retry_max_s = 30.0
temperature = 0.2
step_timeout_s = 30.0
mission_capacity = 8
mission_preload = false
load_mission_templates = false
recall_limit = 3
mission_token_budget = 0
min_call_interval_s = 0.0

[decision.controller]
model = "gemma4-fast"
max_tokens = 128
reasoning_effort = "none"

[decision.reasoner]
model = "gemma4-reasoning"
max_tokens = 8192
reasoning_effort = "high"

[decision.priority]
w_urgency = 1.0
w_value = 1.0
w_cost = 0.001
w_age = 0.25
age_tau_s = 300.0
default_cost_s = 60.0
operator_urgency = 0.8
operator_value = 0.8
preempt_margin = 0.5
max_preemptions = 2

[decision.proposer]
enabled = true
idle_reflect_interval_s = 30.0
min_proposal_interval_s = 5.0
max_self_pending = 4
proposal_token_budget = 0
proposal_max_tokens = 256

[decision.coordination]
enabled = false
epsilon = 0.25
congestion = 0.1
board_capacity = 8
rediscovery_interval_s = 30.0
```

`ModelIOStore` 保留全局及每个 agent 的最新 exchange，以及每个 agent 最新原语活动。流式更新增加其 version，但同一个 `(agent_id, mission_id, exchange_id)` 只计数一次。Agent 状态为 `thinking`、`working`、`error` 或 `idle`。这是观测投影，不是持久执行状态。

## 协调执行

<a id="所有权与数据"></a>

**所有权与数据：**

**竞标设备。** `bidders.py` 为每个至少公布一个 primitive 的设备生成 `BidderProfile`，身份为 `backend:device_id`，可变状态为健康、承诺时长、当前 zone、上一 primitive。

**拍卖。** `auction.py` 输入 ready step 与 bidder 快照，输出 award、价格、bid 和未分配 step。

**任务板。** `board.py` 拥有有界 job 与 `WAITING -> READY -> RUNNING -> DONE | FAILED` 状态，依赖仅限同一个 job。

**租约。** `leases.py` 只管理内存中的互斥 zone claim，不是物理锁。

**协调器。** `coordinator.py` 管理 intake、tick、执行队列、再发现、结果观测和 mission 结算。

<a id="完整流程"></a>

```mermaid
flowchart TD
  mq["任务队列"] --> run["运行中"]
  run --> writer["配置编写器"]
  writer --> board["任务板"] --> ready["就绪步骤"]
  discovery["EOS 发现"] --> bidders["竞标方"] --> auction
  ready --> auction["竞价"] --> lease["区域租约"]
  lease --> queue["竞标队列"] --> execution["执行器"]
  execution --> result["结算"] --> ready
```

`MissionQueue.wait_pending` 将任务交给 `ProfileWriter`，后者将指令转换为经验证的 DAG 并放入有界 `TaskBoard`。设备发现为逐步提高 epsilon 的竞价提供竞标方。

Intake 取出 pending mission、标记 running，并发构建 profile。writer 失败即失败任务； board 满则以 `coordination board full` 失败。根步骤初始 `READY`，其余等待所有 `after` 依赖变为 `DONE`。

带 zone 的 award 必须取得区域租约。当前协调器使用优先级 `1.0` 且只接受 `ACQUIRED`；区域已被持有时推迟申请者，尽管通用租约类型能够表示抢占。bidder 提交负载、区域及原语，其专用 executor 串行处理 FIFO，不同 bidder 并行运行。

执行器复制参数，为非 fallback 设备补充 `part_id`，构造显式目标调用，并在 `step_timeout_s` 内调用执行接口。成功要求执行验证通过、存在确认且 `ack.accepted=true`。结果以 `kind=result` 进入感知。成功释放租约、结算负载、完成步骤并开放依赖；最后一步完成后 Mission 成功并移除 job。执行拒绝、EOS 拒绝、缺失确认或超时会使步骤与 Mission 失败，下游不执行。

<a id="刷新关闭与边界条件"></a>

**刷新、关闭与边界条件。** 强制发现构建初始 bidder；后端失败时不提供 bidder。刷新间隔为零时禁用周期刷新。新设备获得队列与 executor，返回设备在刷新能力时保留负载及区域历史，消失设备标为不健康并排除新 award。已排队工作不终止也不重新分配。刷新失败保留既有市场状态。

无 mission、无 ready 工作、无可用 bidder、无可行 bid、zone 被占用时都等待而不虚构 分配。未知或重复状态转换抛错。空 profile 无法满足 `BoardJob.finished()`，必须由上游 profile 校验拒绝。意外 executor 退出只记录日志，不单独重启。关闭会取消并 drain intake、tick、discovery、executor 与 mission task，绝不把取消标成成功。

任务接纳见 [Missions][doc:design.ei.mission.missions]，profile 校验见 [Decision](decision_cn.md)，最终权限见 [Execution][doc:design.ei.runtime.bridge.operation-identity-and-reconciliation]。

<!-- doc-links:start -->
[doc:design.ei]: <../ei_cn.md>
[doc:design.ei.mission.decision:en]: <../../../../docs/specs/core/ei/decision.md>
[doc:design.ei.mission.missions]: <mission-queue_cn.md>
[doc:design.ei.runtime.bridge.operation-identity-and-reconciliation]: <bridge_cn.md#doc-design-ei-runtime-bridge-operation-identity-and-reconciliation>
[doc:design.ei.runtime.runtime]: <supervision_cn.md>
<!-- doc-links:end -->
