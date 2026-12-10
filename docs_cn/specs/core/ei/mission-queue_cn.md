# 任务调度与生命周期

Mission 调度已准入的任务并跟踪生命周期。队列排序待办任务，决策循环每次选择一个 Mission，工作会话保留目标、Plan 和 Turn 状态。

**运行范围：** 本页描述可复用领域机制。当前图 owner 及其显式节点组合见[运行时监督][doc:design.ei.runtime.runtime]；已退役的独立 Agent 不再自动启动这些服务。

[English][doc:design.ei.mission.missions:en]

<a id="目录"></a>

[架构](mission-queue_cn.md#架构) · [SDK][doc:sdk.ei.library.missionqueue-missionstore] · [设计](mission-queue_cn.md#设计) · [验证][doc:contributing.verify-the-changed-boundary]

## 架构

`core/mission/queue/queue.py` 拥有 `MissionQueue`，`queue/__init__.py` 显式导出现有队列、存储、文档及变更接口。持久记录与计划继续作为 Core 中可复用的所有者／操作员服务。`core/mission/decision/decision.py` 拥有串行 `decision_entry` 循环，独立的优先级图节点仍位于 `node/mission/queue/`。

```mermaid
flowchart LR
  proposer["decision proposer／内部来源"] -->|"submit"| table
  prop["decision proposer<br/>source=self.proposer"] -->|"submit origin=self<br/>受 self_pending_count 限制"| table
  table["MissionQueue<br/>有界待执行表<br/>按类别、优先级档、分数和年龄排序"]
  table -->|"wait_pending 弹出首项"| loop["decision_entry 循环<br/>串行执行"]
  loop -->|"mark_running"| planner["planner.run<br/>每次一个任务"]
  planner -->|"每个步骤边界 check_preemption"| table
  loop -->|"resubmit／finish"| table
  table -->|"add_listener 与 snapshot"| stream["bridge/operator /missions/stream WS"]
```

## 内置调用边界

签名、参数、返回值与错误见 [EI SDK][doc:sdk.ei.library.missionqueue-missionstore]。本页解释结构、算法及恢复限制。

## 设计

<a id="命名任务模板"></a>

**命名任务模板。** 模板步骤携带稳定 ID、语义结果、`required`、`after` 与 `terminal` 元数据。规划器命令不能编辑或删除必需步骤。非终结的待执行步骤仅在所有依赖都为 `DONE` 时就绪；终结清理步骤可在依赖都已成为 `DONE` 或 `FAILED` 后运行。原语执行成功使必需步骤进入 `VERIFYING`；只有随后携带非空证据的显式 `plan complete` 才能使其成为 `DONE`。`plan retry` 使其回到 `PENDING`，`plan fail` 记录阻塞原因。结束计划要求所有必需步骤均为 `DONE` 或 `FAILED`，且所有终结步骤均为 `DONE`。

<a id="智能体提示中的任务状态"></a>

**智能体提示中的任务状态。** 任务表有两种投影。`bridge/operator` 向 TUI 和北向 `/missions/stream` 发布完整结构化表；模型通道收到紧凑且确定性的 `MISSION_TABLE`，运行中任务在前，待执行任务按调度顺序排列。每行明确给出 `role`、短 ID、生命周期 `state`、来源、优先级档、队列位置和带引号的指令。活动规划器还收到权威的 `MISSION role=active` 行、`CURRENT_STEP` 及每个语义结果的一条 `STEP` 行。步骤行使用运行时状态与派生角色 `current`、`ready`、`future`、`verify` 或 `settled`；原语结果包括机器人／设备目标。每次任务修改都会重建共享表，因此准入、开始、完成和失败无需等待感知更新即可反映。规划器保持串行；表用于状态感知，不是第二条执行通道，只有活动任务可发出动作。

<a id="任务表生命周期"></a>

**任务表生命周期：**

```mermaid
stateDiagram-v2
  [*] --> pending : submit 准入
  pending --> running : wait_pending 交接与 mark_running
  running --> succeeded : finish SUCCEEDED
  running --> failed : finish FAILED
  pending --> cancelled : 匹配修订的 cancel
  running --> pending : 步骤边界让出后 resubmit
  succeeded --> [*]
  failed --> [*]
  cancelled --> [*]
```

任务没有 `preempted` 或 `aborted` 状态。`CANCELLED` 是持久终态，仅用于任务实际处于待执行状态时的显式取消。抢占通过 `resubmit` 执行 `running -> pending`；中止结果属于**计划记录**而不是任务记录。任务执行中关闭时，当前计划保存为 `aborted` 检查点，任务回到持久 `PENDING`；后续启动仅在启用任务预载时恢复。计划是任务保留的执行产物：模型编辑待执行语义工作，运行时拥有步骤状态，任务表拥有准入和排序。

重新提交的任务再次胜出时，依据已同步进 Mission 文档的最新 Plan 开始新的规划器运行。已结算屏障保留为执行历史，待执行语义工作继续可用；情景计划记忆提供额外召回，不是唯一的连续性机制。

<a id="任务文档"></a>

**任务文档：**

**任务文档。** `MissionDocument` 包含 `mission_id`、`order`、动态 `priority`、类型化 `priority_band`、`revision`（从 1 开始，必须递增）、`state`（`MissionState`）、`result`／`reason` 及有序 `steps`。模型校验器要求步骤索引唯一且升序。若存在非空语义 Plan，`completeness` 使用已结算 Plan 步骤；否则使用已结算文档动作（`DONE` 或 `FAILED`）。空文档为 0.0。

**Plan。** `MissionPlan` 包含 `plan_id`、标题、修订、计划状态、结果／原因、有序 `steps` 及递归 `subplans`。规划器在每个屏障后及结束时将活动 `PlanRecord` 同步到该结构。

**步骤。** `MissionStep` 包含 `index`（≥1）、可选稳定 `id`、`state`（`StepState`：`pending -> executing -> verifying -> done | failed`）、`required`、`after`、`terminal`、`evidence`、`result`／`reason` 及 `actions` 列表。校验器要求同一步中的 `robot_id` 只出现一次，动作索引唯一并按序排列。

**动作。** `MissionAction` 包含 `index`（≥1）、显式非空 `robot_id`（绝不从动作名称推断）、`action`、`arguments`、`intent`、`state`（`ActionState`：`pending`、`executing`、`done` 或 `failed`）、`result`、`reason`。

**修订。** `MissionRevision` 包含 `revision`、UTC `accepted_at` 及已接受 `document` 快照；表按从旧到新保留每次已接受编辑。

**编辑准入。** `validate_edit(current, proposed)` 在违反编辑契约时抛出 `ValueError`：`mission_id` 不得变化，`revision` 必须精确加一，已离开 `PENDING` 的步骤必须保持不变。必需 Plan 步骤即使仍待执行也不能修改，通用文档修订不能绕过模板保护；普通待执行工作仍可编辑。

<a id="39-优先级分数"></a>

**§3.9 优先级分数。** `score_mission` 是注入时钟、没有 I/O 的纯函数，按任务计算加权分数：

$$ \mathrm{score} = w_{\text{urgency}}\cdot\mathrm{urgency} + w_{\text{value}}\cdot\mathrm{value} - w_{\text{cost}}\cdot\mathrm{est\_cost} + w_{\text{age}}\cdot\min\!\Big(\tfrac{\mathrm{age}}{\tau_{\text{age}}},\ 1\Big) $$

<a id="来源是类别而不是分数项"></a>

**来源是类别，而不是分数项。** `class_rank("operator") = 0`、`class_rank("self") = 1`；`band_rank(low, normal, high, urgent) = (0, 1, 2, 3)`。待执行表按以下键升序排列，较小者先执行：

$$ \mathrm{key}(r) = \big(\mathrm{class\_rank}(r),\ -\mathrm{band\_rank}(r),\ -\mathrm{score}(r,\mathrm{now}),\ \mathrm{submitted\_at}(r)\big) $$

`MissionPriority.order_key` 返回这个四元组，`submitted_at` 确定同档同分的顺序。来源类别排在首位，因此自提议任务无论优先级档或分数多高都不能跨越类别边界。同类别内较高档始终胜出；动态分数和年龄只对同档工作排序。

<a id="选择时重新计算分数"></a>

**选择时重新计算分数。** 每次选择（`best_pending`、`wait_pending` 的 `_pop_best`）都重新排序待执行表，使用当前时钟重新计算年龄及分数，并写回 `record.priority`。`check_preemption` 对运行记录和刷新后的首项（`_entry`）都构建新的 `MissionPriority`，从不比较过时分数。客户端 `/missions/stream` 中的分数是上次表排序时的值，可能比实际选择顺序晚一次修改。等待任务积累的年龄在下次比较中有效；即使持续有略高分的新任务到达，等待者仍会持续增加年龄分，直到 `w_age` 饱和。年龄分也参与与较晚启动任务之间的 `preempt_margin` 比较。这种有界老化不能保证跨来源类别、优先级档或年龄项饱和后的无饥饿性。

<a id="步骤边界抢占"></a>

**步骤边界抢占。** `should_preempt(running, pending)` 先按字典序比较，再检查分数迟滞：较低来源类别始终胜出，较高类别不能抢占；同类别中较高档始终抢占，较低档不能抢占；同档要求：

$$ \mathrm{pending.score} - \mathrm{running.score} \ge \mathrm{preempt\_margin} $$

默认 `preempt_margin = 0.5` 通过迟滞防止接近同分时反复切换。规划器每步开始时检查抢占，不在原语调用期间检查。当前步骤对世界的影响保留，计划记录交接，任务通过 `resubmit` 返回。`max_preemptions` 限制往返次数，超过后任务失败。

待执行表已满时，重新进入也会以 `ResubmitOutcome.TABLE_FULL` 拒绝。容量检查先于修改，因此记录保持原有 `preempted_count`、`running` 状态和 `started_at`；`decision_entry` 将其结束为 `FAILED`，原因是 `"preempted: mission table full"`，并记录 WARNING `mission_resubmit_rejected`。拒绝重新进入不会新增历史条目，历史直接从运行中变为失败。

<a id="串行执行回压与历史"></a>

**串行执行、回压与历史。** 串行执行保持顺序：`decision_entry` 在单一循环中执行 `wait_pending -> mark_running -> planner.run`，两个指令不会交错调用同一机器人的原语。容量只限制待执行任务；满表拒绝新工作，不逐出等待者。

`history()` 最多保留 100 个任务，淘汰最久未更新者。每个任务只有一条记录，每次生命周期更新覆盖状态、时间和详情，再移动到最新位置。`/missions/stream` 投影完整有界历史，包括当前文档修订、步骤和动作，以及表中最近 20 个已结束任务。`records()` 本身在会话内无界，随每次准入增长；只有历史被裁剪。

全部操作在一个事件循环上运行，不加锁。`submit`、`resubmit` 与 `wait_pending` 的修改在检查与变更之间没有 `await`，因此在单次循环调度中原子完成，同步读取器不会看到半更新状态。`wait_pending` 使用单个 `asyncio.Event` 的先清除再等待模式，并与 `stop` 竞争。

<a id="mission-working-session"></a>

**Mission 工作会话。** `MissionSession` 是独立于旧规划器 `MissionRecord` 的进程内工作记忆生命周期。它拥有当前目标代际、轮次身份、不透明 Plan 快照及有界 Plan／Turn 历史；不调用模型、不解析硬件命令、不向 Bridge 或 EOS 提交，也不替换现有 DecisionPlanner。

**生命周期与身份。** 会话从 `pending` 开始；`begin()` 进入 `running`，`wait()` 在保留开放轮次的同时进入 `waiting`，`resume()` 回到 `running`。`completed`、`failed` 和 `stopped` 是终态；`uncertain` 阻止自动推进，直到显式 Stop。会话消费当前 IsOS `run_id`，不自行创建 Run 身份。目标代际单调增加，每个轮次获得确定性 `request_id`、单调 `turn_index` 和当前 `goal_generation`。替换目标要求前一轮已经结算。

**Plan 与 Turn 历史。** `record_plan()` 将模型原始 Plan 作为不透明载荷保存，并记录精确 UTF-8 字节数及 SHA-256。同一轮次重复记录相同 Plan 是幂等操作；记录不同 Plan 则拒绝。Plan 历史最多保留 64 个修订和 256 KiB。`settle_turn()` 记录有界执行结果、Bridge 状态、Plan 修订及唯一的 action、receipt 和 observation 引用。Turn 历史最多保留 64 条和 64 KiB；两类历史均提供裁剪条数计数。

**完成与连续性。** `completed` 只表示 Mission 协议进入有效终态，不证明物理成功；当前 `complete()` 入口始终令 `verified_success` 保持 false。该字段由进程内的[验证完成门控](#verified-completion)管理。默认图与串行 `DecisionPlanner` 尚未通过此会话自动迭代、与 Bridge 交换或执行 EOS 操作。

**验证。** `ei/tests/ei/test_missions.py` 覆盖生命周期转换、确定性身份、过期与冲突轮次、Plan 幂等与冲突、字节上限、历史裁剪及终态行为。这些是领域测试，不代表真实模型、Bridge 或 EOS 边界已取得资格。

<a id="mission-working-todo"></a>

**Working Todo 投影。** `replace_todos()` 为当前 Plan 修订安装调用方提供的语义 Todo 投影。Mission 将原始 Plan 保存为不透明文本，不会据此自动推导 Todo。草稿 ID 必须唯一，依赖必须存在，自依赖和循环依赖均拒绝。新投影最多包含 128 个当前事项，被替换事项历史最多保留 256 条。同一 Plan 修订重复安装相同投影是幂等操作；不同投影或绑定其他修订则拒绝。

**Todo 生命周期。** 事项状态为 `pending`、`blocked`、`ready`、`executing`、`waiting_receipt`、`verifying`、`done`、`failed` 或 `superseded`。只有所有前置事项均为 `done` 时依赖项才进入 `ready`；前置事项失败时，下游保持 `dependency_failed` 阻塞。同一时刻最多一个 Todo 处于 active 状态，完成事项必须经过显式 `verifying`。所有 required 事项完成前，Mission 不得进入 `completed`。存在 active Todo 时，不得记录新 Plan 或替换目标。记录新 Plan 或替换目标会归档上一组 Todo：未终态事项变为 `superseded`，`done`／`failed` 结果继续保留。因此新 Plan 不会携带陈旧 Todo，等待调用方安装下一组投影。

**Attention 投影。** Mission 处于 `running` 时，唯一 Focus 依次优先选择 active Todo、required ready Todo、首个普通 ready Todo、blocked 工作和无 ready 工作状态。其他生命周期阶段只报告对应原因，不聚焦待办。视图发布确定性的 Ready／Blocked ID、当前代际的近期事件 ID、新鲜观测引用、省略计数和单调 revision。Attention 是进程内派生缓存，不进入 Session 序列化状态，也不授予执行权限。

**Mission 会话工作事件。** `MissionSession.working_memory` 是当前 Mission 使用的有界任务事件列表，最多保留 64 条、32,768 UTF-8 字节、五分钟。它独立于受保护的 `ei/core/mission/memory/` 记忆服务，不持久化，不替代 Plan／Turn 历史，也尚未接入下一轮 Context 消费者。

**生命周期耦合。** Plan 变化、目标替换、Todo 状态变化和 Mission 终态转换会使 Attention 失效；调用方提供 `now` 时，这些变化同时写入有界任务事件。Mission 完成仍是协议结果，不代表物理成功。

<a id="mission-turn-budget_cn"></a>

**Turn 预算。** `MissionSession` 接收 `max_turns`，默认 64，并公开剩余预算。预算耗尽后再次打开 Turn 会使 Mission 进入 `failed`，并抛出稳定的 `mission_turn_budget_exhausted` 领域错误。系统不会额外打开 Turn，也不会重放工作。

<a id="mission-turn-result_cn"></a>

**规范化 Turn 结果。** `MissionTurnResult` 是 Mission 自有结果值，与 Bridge `ExecutionResult` 分离。它绑定 `run_id`、Mission 身份、目标代际、Turn／request 身份、精确 Plan 修订和 SHA-256、可选 active Todo ID、outcome、Bridge 状态、action／receipt／observation 引用、原因及带时区的 `recorded_at`。未知字段、重复引用、非法身份以及跨 Mission／Run 值都会拒绝。

**原子结果应用。** `apply_turn_result()` 要求当前 active Turn 和当前不透明 Plan。结果携带 Todo 时必须绑定唯一的 active Todo 及其当前 Plan 修订。completed 把该 Todo 推进到 `verifying`；rejected 或 failed 使其失败；uncertain 或 stopped 终止 active Todo 并禁止自动推进。规范化结果与 Turn 记录在同一操作中更新。相同结果重放幂等，冲突重放拒绝，迟到或过期结果不能结算其他 Turn。

<a id="mission-context-view_cn"></a>

**MissionContextView。** `build_mission_context()` 返回确定性的 `MissionContextView`，不是 Prompt。内容包括 Run 与 Mission 身份、目标代际和文本、Turn 预算、Mission 阶段与有界原因、Attention、聚焦 Todo、required／ready／blocked Todo ID、最新保留 Plan 身份与有界预览、近期 Turn、近期事件 ID 及省略计数。

**上下文预算。** 上下文字段顺序固定，并具有明确的总字节、Plan、原因、Todo、近期 Turn、引用和近期事件上限。默认总预算为 16,384 UTF-8 字节。裁剪按确定顺序丢弃低优先级 Plan 预览、近期 Turn、近期事件、blocked ID、ready ID、required ID 和 Focus 详情，同时保留身份、目标、安全阶段与状态原因。若最小安全上下文仍超出预算，则直接拒绝，不静默截断必需状态。该值不包含图片正文、Prompt、秘密、硬件载荷或完整对话。

**进程内派生状态。** Attention 和 MissionContextView 都是进程内派生缓存，不进入 MissionSession 序列化状态，也不能由输入快照注入。有界内容变化时 context revision 增加。Task 5 不连接 Cognition Context、图节点、Bridge 或 EOS 消费者。

<a id="mission-adapter-ports_cn"></a>

**Mission adapter 端口。** `core/mission/ports.py` 定义两个异步替换缝。`MissionPlanDispatchPort.dispatch_plan(run_id, plan)` 接收外部 Run 身份和一个完整 `MissionPlanEnvelope`；后者已经绑定 Mission、目标代际、Turn、request、Plan 修订、精确 UTF-8 大小、SHA-256 及不透明 Plan 文本。相同分发重复提交是幂等操作；同一 Turn 身份下更换 Run 或 Plan 则拒绝。

`MissionExecutionResultPort.receive(result)` 只接收 Mission 自有的 `MissionTurnResult`，不接收 Bridge `ExecutionResult`。结果 adapter 必须保留 Run、Mission、代际、Turn、request、Plan 修订／哈希、可选 Todo 以及 action、receipt 和 observation 引用。`MissionSession.apply_turn_result()` 仍是关联、重复和迟到结果检查的权威：活动 Turn 只能被一个结果结算，相同重放幂等，冲突或过期结果不能替换已保留的结算。同模块中的进程内 fake 可在不导入 Bridge 的情况下验证两个替换缝。

**Adapter 归属。** 不透明 Plan 的语义解释、目标选择、参数校验及 EOS 提交属于具体 Node/System adapter，不属于 Mission Core，也不属于通用 Bridge transport。硬件载荷不包含目标或授权字段；所选 graph port 与 owner admission context 提供这些边界。因此 Mission Core 只携带身份和不透明字节。当前不增加独立 `MissionEvidencePort`，因为 `MissionTurnResult.observation_refs` 已能标识观测；下述执行 Gate 消费这些引用。

<a id="mission-execution-gates_cn"></a>

**执行 Gate。** `core/mission/gates.py` 拥有 `evaluate_frame_gate()` 与 `evaluate_next_turn_gate()`。两者只读取 Mission 状态，返回冻结的 `MissionGateDecision`，其中包含 `allowed`、稳定的 `MissionGateReasonCode`、可选建议 phase 及有界诊断 detail；不会修改 Session、Attention、Plan、Todo 或 Turn 历史。当 Mission 自身无法判断下层操作状态时，`MissionGateFence` 接收调用方提供的有界未结算 action ID。

Frame Gate 要求 Mission 为 `running`、存在精确 active Turn、已结算 Turn 连续、当前保留 Plan 身份匹配、active Todo 的 Plan／Focus 一致、action fence 为空且 Turn 预算有效。Next-turn Gate 要求上一 Turn 已结算且仍被保留，拒绝 rejected、failed、uncertain 和 stopped，要求带动作的 completed 结果同时携带 observation 引用，并检查剩余 Turn 预算。任何建议 phase 都必须由调用方执行；Gate 结果不是执行授权。

**终态协调。** `coordinate_terminal_status()` 在不导入 Bridge 或 EOS 的前提下映射 Mission 自有的下游终态。succeeded 或 receipt completed 只把单 Turn 结算为 `completed`；rejected 和 failed 保持明确结果；timed out、unknown 与 `stop_uncertain` 映射为 `uncertain`。cancelled 或 stopped 只有在明确 Stop 确认时才映射为 `stopped`，否则保持 failed 或 uncertain。

<a id="verified-completion"></a>

**验证完成。** 普通 `complete()` 仍只完成协议，并保持 `verified_success` 为 false。`MissionCompletionEvidence` 绑定当前 Run、Mission、目标代际、最后已结算 Turn、Plan revision/hash 及每个 required Todo 的保留 observation 引用。`apply_verified_completion()` 先运行无副作用完成 Gate，只有所有引用和 required Todo 都匹配后才完成 Mission 并设置 `verified_success`。快照注入 true 仍会拒绝；verified success 是受控的进程内结果，不是 durable recovery 证据。

<a id="mission-validation-matrix_cn"></a>

**Task 8 验证矩阵。** `ei/tests/ei/test_mission_validation.py` 在不增加测试依赖的前提下增加确定性 seed 操作序列。固定 seed 重放生命周期、Plan、Todo、Working Memory、结果与 Gate 操作；每个成功操作后检查身份、历史、active 工作数量、容量、TTL、Context 分区和终态不变量。拒绝操作必须保持序列化 Session 状态完全不变。

矩阵联合压测 Plan、Turn、Todo、Working Memory 与 Context 接近各自上限的组合；覆盖连续十二个目标代际；注入重复、冲突、迟到、跨 Mission 和跨 Run 结果；拒绝伪造 Attention、Context 与 `verified_success` 快照；确认终态和预算耗尽的写入 fail closed；使用注入时间运行 bounded soak。Mission Core seam 文件同时检查不导入具体 Bridge、System 和 Node。真实硬件、物理 Stop 延迟、Bridge/EOS 端到端、模型质量与 durable restart recovery 仍不属于 Task 8。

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
  - [Python 节点发现与本地路由](node-host_cn.md)
  - [EI 节点编写与发现](node-sdk_cn.md)
  - [EI Agent 运行时的监督与恢复](supervision_cn.md)
  - [EI worker 与宿主接口](worker_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.ei.mission.missions:en]: <../../../../docs/specs/core/ei/mission-queue.md>
[doc:design.ei.runtime.runtime]: <supervision_cn.md>
[doc:sdk.ei.library.missionqueue-missionstore]: <library_cn.md#doc-sdk-ei-library-missionqueue-missionstore>
<!-- doc-links:end -->
