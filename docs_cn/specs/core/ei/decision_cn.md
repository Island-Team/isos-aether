# 决策：从 Mission 语义到原语执行

[English][doc:design.ei.mission.decision:en] | [上下文、推理与任务执行][doc:design.ei] > 决策：从 Mission 语义到原语执行

Decision 将已准入的 `MissionRecord` 转为可编辑的语义 Plan、已验证的原语屏障和持久化的 `PlanRecord`。模型解释目标并提出变更，确定性代码解析、验证、调度、记录和发送动作。动作经 Decision、执行记账和连接链路送达 EOS，确认结果作为 `result` 观测经感知返回。

## 图中的 Mission Python 执行

[Mission][doc:node.ei-mission.decision] 通过请求、Run 和修订标识关联模型的终态结果与 Environment 轮次。编码提示要求在回复末尾提供一个标记为 `isos-python` 的 Markdown 代码块。该代码块为整条回复中唯一的围栏块且位于末尾时，Mission 将其中的 Python 源码送入沙盒，丢弃前面的说明。Mission 也接受裸 Python，以及占据整条回复的单个 `python` 或 `py` 代码块。说明与未明确标记的代码混杂，或代码块边界不明确时，Python 校验会拒绝该回复。每个单元在全新的 CPython 3.10–3.14 进程和命名空间中运行。运行时提供当前上下文和已应用机器人参考生成的动作构造函数。模块级语句先执行，再调用可选的 `main()`。`display` 的值、`print` 写出的各行和 `main()` 的非 None 返回值按顺序形成兼容 JSON 的输出。Python 定义和变量只在一个单元内有效。下一轮通过 Memory 获得状态与已发布记录。

单元可以提出对实时目标、任务列表和待执行步骤的编辑。进程将这些编辑作为数据返回。求值成功后，Plan 应用有序编辑批次并将目标替换请求发给 Memory。EOS 路由和凭据由 Python 进程外的组件管理。动作构造函数返回动作描述，由 Execute 在派发时验证。

单元使用 EI 当前解释器。根据版本选择标准库模块，识别内置或独立的 resource，仅只读挂载允许的库和系统加载器。若已有绑定，准入时校验解释器路径、版本及记录的二进制摘要。

单元工作进程在 Linux x86-64 和 aarch64 上使用 Bubblewrap、隔离命名空间、seccomp 过滤器及只读的最小 Python 运行时。EI 在准入 Mission 图前检测沙箱。编码后的请求预算为 256 KiB，回复预算为 64 KiB，地址空间上限为 256 MiB。Mission 可配置截止时间，默认为五秒。超时、沙箱故障和 Python 异常都产生有大小限制的诊断。推理未提供可执行回复时，诊断使用结果状态以及可用的错误码、结束原因或 HTTP 状态。失败单元的编辑会丢弃，已捕获的输出可以保留。Stop 终止活动单元并隔离其结果。

[Plan 生命周期][doc:design.ei.mission.missions] · [上下文组装][doc:design.ei.cognition.context]

**验证。** 从仓库根目录运行 `ei/.venv/bin/python -m pytest -q tests/ei/ei/test_mission_cutover.py tests/ei/ei/test_mission_journal.py tests/ei/ei/test_python_cell.py`。测试检查带前置说明的末尾 `isos-python` 代码块，并验证边界不明确的回复会被拒绝。所有者测试从空目标开始，将 Python 错误反馈给模型，拒绝非法命令，关联有效的 EOS 回执，并检查压缩后的任务记录。隔离的 MuJoCo 运行使用回环模型夹具，确认了仿真动作、精确目标字节、任务归档和两个所有者的 Stop。

**MuJoCo 实时检查。** 用待测提示词对已保存的 `demo-mujoco` 修订执行 Apply，再用已配置的模型 Launch。在 Workbench Chat 中提问并确认收到语音回复。请求夹爪执行一次动作，并用 `isos node echo eos/primary/pool/status/status snapshot --once` 对比动作前后的 EOS 读数。将 Mission 提交的步骤与 Dispatcher 回执对应起来，再根据读数确认最终位置。随后请求按顺序执行多个夹爪动作并语音报告，检查步骤是否按指令排序，以及 Mission 是否在收到语音回执后记录任务完成。

测试底盘位移目标时，在提交指令前记录起始位置和航向。逐步对照已应用的控制参考，检查每条动作提案的坐标系字段。根据最终位置和起始航向计算沿请求方向的位移。Dispatcher 完成回执确认命令已送达，距离目标以实测位移和 Mission 的任务完成记录判定。若仿真已超出目标距离且任务仍在提议运动，停止测试。结束时执行 `isos deployment stop`，核对两个所有者均确认同一次 Run 的 Stop。

## 可复用的决策服务

下列规划器、任务提议器和推理器细节适用于直接调用 EI 库。其命令语法与预算属于该接口。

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

控制器回复被规范化为 `CommandReply`：零个或多个 `PlanEdit`、可选的 `ActionInvocation`、可选 `reason` 请求、可选的下一推理强度，以及 Plan 步骤 ID 或终结答案。解析是全有或全无的；格式错误的行不会产生部分执行。

`StepRecord` 记录一个已执行屏障：从 1 开始的序号、聚合结果、原因、令牌数、解析重试数、规划/执行时长、选中的语义步骤、已应用编辑，以及每个原语对应的 `ActionRecord`。`PlanRecord` 汇总 Mission 元数据、最终语义 Plan、全部已稳定屏障、注释、结果/错误、结局、修订号和模式版本，是 plans-as-memory 的持久化制品。

## 串行流水线

1. **选择并标记 Mission：** 默认入口选择优先级最高的待处理 Mission 并标记为运行中。同一时间只执行一个串行 Mission。
2. **恢复持久状态：** 若启用预载且存在可恢复记录，则复制已稳定屏障和语义 Plan。原先处于 `running` 的 Plan 步骤转为 `verifying`；其结果未知，命令不得被盲目重放。
3. **初始化 Plan 并召回：** 选中的 Mission 模板可提供受保护的初始步骤。召回依次查询已审查的 reference plan、episodic plan、可用时的向量结果及相关文档摘录。记忆关闭或没有匹配项时省略该段，执行继续。
4. **识别确定性捷径：** 未模板化、未恢复且完整指令恰为一个带完整目标的原语命令时，先解析并通过注册表预检。有效命令无需控制器调用，直接成为带检查点的屏障；无效命令在发出前失败。自然语言和复合工作走常规循环。
5. **构造控制器请求：** 静态提示段组成 system message。受令牌预算约束的最后一条 user message 包含当前 Mission、Plan、召回、结果账本、感知、触发原因、存在时的陈旧对端参考，以及最新动态上下文。控制器始终使用 `none` 推理强度。
6. **推理期间持续监视：** 模型集群不可用时，可用性门会取消 completion，并在恢复后重试。调度器或后端健康中断可以取消推理或冷却等待。
7. **隔离陈旧输出：** 若推理期间 Plan 代次或动作上下文改变，则丢弃控制器/推理器回复。连续 `body` 遥测和决策自身产生的 result 记录不会单独使回复失效；其他相关上下文会。陈旧对端回复可作为有界建议文本出现一次，但绝不能作为可执行输入。
8. **原子解析与验证：** 命令语法、Plan 编辑规则、依赖/就绪规则、必需/终结约束、原语注册表、显式目标、参数形状、成功动作防重放及单次调用限制均在动作运行前检查。无效回复会把可操作的验证反馈送入下一次快速请求。
9. **按需启动推理：** `reason <cause>` 是进入慢速通道的唯一方式。控制器可以只请求推理，也可在请求推理的同时提供当前可安全执行的工作。推理器接收相同语义状态，并且只能返回完整的 Plan 编辑集合。
10. **发出前建立检查点：** 选中的 Plan 步骤变为 `running`，附上确切命令，并在调用执行接口前发布工作态和实时态。此时崩溃会恢复为未知屏障，而不是静默重放。
11. **执行屏障：** 每个屏障针对已配置的机器人执行一个原语或技能。原语调用经过 `ActionExecutor`。技能必须使用精确的已发现版本，其依赖全部对规划器可见，参数与结果按公布模式验证，并受同一单步超时限制（不超过 EOS 的一小时上限）。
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

`final <supported outcome>` 必须是唯一终结命令，但之前可附带合法 Plan 编辑。它不能与 `reason`、`step` 或动作行共存。`step <id>` 必须且只能包含一个动作。原语语法为 `name@robot/device key=value`；技能语法为 `skill name@version robot=alias key=value`。技能必须指定精确版本与机器人。标量布尔值、null、整数、浮点数、逗号列表和特殊列表字段会被确定性规范化。

解析器拒绝重复键、错误引号、多个终结形式、执行开始后的编辑、同一步中的多个调用。随后注册表与执行验证会拒绝未知／歧义原语、无效目标、参数形状错误及未授权的 operator-tier 命令。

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

## 条件与结局

**空或缺失数据。** 无召回或无就绪步骤时可以等待。空模型回复、空屏障或空终结答案无效。

**格式错误或超大数据。** 严格的 Pydantic/TOML/命令解析拒绝错误形状。动态提示段按优先级排序并受令牌预算约束；必需段始终保持权威。服务商截断通常表现为无效回复，并遵循纠错上限。

**重复数据。** 重复命令键、Plan 无效编辑、相同成功 primitive/target/arguments 的重放及重复 Mission 提议，在各自所属边界被拒绝或抑制。重复流式帧更新同一个 exchange，不增加请求总数。

**陈旧或部分数据。** Plan/上下文变化隔离模型输出；失败屏障丢弃依赖的缓冲工作；部分命令解析不会执行任何内容。连续 body 遥测有意不触发失效，但发出时仍执行执行和注册表检查。

**依赖不可用或降级。** 缺少可选记忆只移除召回/持久化；缺少向量索引退化到关键词召回；模型不可用时暂停认知，等待重试。

**取消。** 关停、可用性丢失、中断和胜出的推理器提交会取消或隔离子工作并排空任务。发出前取消不产生动作记录；发出前检查点之后取消则恢复为未知/verifying。

**终结行为。** 成功需要合法最终答案。验证耗尽、令牌或步骤上限、显式全 Plan 失败或最终语音失败都会使 Mission 失败。关停与调度器抢占是中止/挂起，不会虚假成功。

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
```

`ModelIOStore` 保留全局及每个 agent 的最新 exchange，以及每个 agent 最新原语活动。流式更新增加其 version，但同一个 `(agent_id, mission_id, exchange_id)` 只计数一次。Agent 状态为 `thinking`、`working`、`error` 或 `idle`。这是观测投影，不是持久执行状态。

<!-- doc-links:start -->
[doc:design.ei]: <../ei_cn.md>
[doc:design.ei.cognition.context]: <context_cn.md>
[doc:design.ei.mission.decision:en]: <../../../../docs/specs/core/ei/decision.md>
[doc:design.ei.mission.missions]: <mission-queue_cn.md>
[doc:node.ei-mission.decision]: <../../node/ei/mission/decision_cn.md>
<!-- doc-links:end -->
