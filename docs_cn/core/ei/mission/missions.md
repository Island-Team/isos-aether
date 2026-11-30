# 任务调度与生命周期

[English][doc:design.ei.mission.missions:en]

## 目录

[架构](missions.md#架构) · [SDK][doc:sdk.ei.library.missionqueue-missionstore] · [设计](missions.md#设计) · [验证][doc:contributing.verify-the-changed-boundary]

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

**命名任务模板：** 模板步骤携带稳定 ID、语义结果、`required`、`after` 与 `terminal` 元数据。规划器命令不能编辑或删除必需步骤。非终结的待执行步骤仅在所有依赖都为 `DONE` 时就绪；终结清理步骤可在依赖都已成为 `DONE` 或 `FAILED` 后运行。原语执行成功使必需步骤进入 `VERIFYING`；只有随后携带非空证据的显式 `plan complete` 才能使其成为 `DONE`。`plan retry` 使其回到 `PENDING`，`plan fail` 记录阻塞原因。结束计划要求所有必需步骤均为 `DONE` 或 `FAILED`，且所有终结步骤均为 `DONE`。

<a id="智能体提示中的任务状态"></a>

**智能体提示中的任务状态：** 任务表有两种投影。`bridge/operator` 向 TUI 和北向 `/missions/stream` 发布完整结构化表；模型通道收到紧凑且确定性的 `MISSION_TABLE`，运行中任务在前，待执行任务按调度顺序排列。每行明确给出 `role`、短 ID、生命周期 `state`、来源、优先级档、队列位置和带引号的指令。活动规划器还收到权威的 `MISSION role=active` 行、`CURRENT_STEP` 及每个语义结果的一条 `STEP` 行。步骤行使用运行时状态与派生角色 `current`、`ready`、`future`、`verify` 或 `settled`；原语结果包括机器人／设备目标。每次任务修改都会重建共享表，因此准入、开始、完成和失败无需等待感知更新即可反映。规划器保持串行；表用于状态感知，不是第二条执行通道，只有活动任务可发出动作。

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

**任务文档：** `MissionDocument` 包含 `mission_id`、`order`、动态 `priority`、类型化 `priority_band`、`revision`（从 1 开始，必须递增）、`state`（`MissionState`）、`result`／`reason` 及有序 `steps`。模型校验器要求步骤索引唯一且升序。若存在非空语义 Plan，`completeness` 使用已结算 Plan 步骤；否则使用已结算文档动作（`DONE` 或 `FAILED`）。空文档为 0.0。

**计划：** `MissionPlan` 包含 `plan_id`、标题、修订、计划状态、结果／原因、有序 `steps` 及递归 `subplans`。规划器在每个屏障后及结束时将活动 `PlanRecord` 同步到该结构。

**步骤：** `MissionStep` 包含 `index`（≥1）、可选稳定 `id`、`state`（`StepState`：`pending -> executing -> verifying -> done | failed`）、`required`、`after`、`terminal`、`evidence`、`result`／`reason` 及 `actions` 列表。校验器要求同一步中的 `robot_id` 只出现一次，动作索引唯一并按序排列。

**动作：** `MissionAction` 包含 `index`（≥1）、显式非空 `robot_id`（绝不从动作名称推断）、`action`、`arguments`、`intent`、`state`（`ActionState`：`pending`、`executing`、`done` 或 `failed`）、`result`、`reason`。

**修订：** `MissionRevision` 包含 `revision`、UTC `accepted_at` 及已接受 `document` 快照；表按从旧到新保留每次已接受编辑。

**编辑准入：** `validate_edit(current, proposed)` 在违反编辑契约时抛出 `ValueError`：`mission_id` 不得变化，`revision` 必须精确加一，已离开 `PENDING` 的步骤必须保持不变。必需 Plan 步骤即使仍待执行也不能修改，通用文档修订不能绕过模板保护；普通待执行工作仍可编辑。

<a id="39-优先级分数"></a>

**§3.9 优先级分数：** `score_mission` 是注入时钟、没有 I/O 的纯函数，按任务计算加权分数：

$$ \mathrm{score} = w_{\text{urgency}}\cdot\mathrm{urgency} + w_{\text{value}}\cdot\mathrm{value} - w_{\text{cost}}\cdot\mathrm{est\_cost} + w_{\text{age}}\cdot\min\!\Big(\tfrac{\mathrm{age}}{\tau_{\text{age}}},\ 1\Big) $$

<a id="来源是类别而不是分数项"></a>

**来源是类别，而不是分数项：** `class_rank("operator") = 0`、`class_rank("self") = 1`；`band_rank(low, normal, high, urgent) = (0, 1, 2, 3)`。待执行表按以下键升序排列，较小者先执行：

$$ \mathrm{key}(r) = \big(\mathrm{class\_rank}(r),\ -\mathrm{band\_rank}(r),\ -\mathrm{score}(r,\mathrm{now}),\ \mathrm{submitted\_at}(r)\big) $$

`MissionPriority.order_key` 返回这个四元组，`submitted_at` 确定同档同分的顺序。来源类别排在首位，因此自提议任务无论优先级档或分数多高都不能跨越类别边界。同类别内较高档始终胜出；动态分数和年龄只对同档工作排序。

<a id="选择时重新计算分数"></a>

**选择时重新计算分数：** 每次选择（`best_pending`、`wait_pending` 的 `_pop_best`）都重新排序待执行表，使用当前时钟重新计算年龄及分数，并写回 `record.priority`。`check_preemption` 对运行记录和刷新后的首项（`_entry`）都构建新的 `MissionPriority`，从不比较过时分数。客户端 `/missions/stream` 中的分数是上次表排序时的值，可能比实际选择顺序晚一次修改。等待任务积累的年龄在下次比较中有效；即使持续有略高分的新任务到达，等待者仍会持续增加年龄分，直到 `w_age` 饱和。年龄分也参与与较晚启动任务之间的 `preempt_margin` 比较。这种有界老化不能保证跨来源类别、优先级档或年龄项饱和后的无饥饿性。

<a id="步骤边界抢占"></a>

**步骤边界抢占：** `should_preempt(running, pending)` 先按字典序比较，再检查分数迟滞：较低来源类别始终胜出，较高类别不能抢占；同类别中较高档始终抢占，较低档不能抢占；同档要求：

$$ \mathrm{pending.score} - \mathrm{running.score} \ge \mathrm{preempt\_margin} $$

默认 `preempt_margin = 0.5` 通过迟滞防止接近同分时反复切换。规划器每步开始时检查抢占，不在原语调用期间检查。当前步骤对世界的影响保留，计划记录交接，任务通过 `resubmit` 返回。`max_preemptions` 限制往返次数，超过后任务失败。

待执行表已满时，重新进入也会以 `ResubmitOutcome.TABLE_FULL` 拒绝。容量检查先于修改，因此记录保持原有 `preempted_count`、`running` 状态和 `started_at`；`decision_entry` 将其结束为 `FAILED`，原因是 `"preempted: mission table full"`，并记录 WARNING `mission_resubmit_rejected`。拒绝重新进入不会新增历史条目，历史直接从运行中变为失败。

<a id="串行执行回压与历史"></a>

**串行执行、回压与历史：** 串行执行保持顺序：`decision_entry` 在单一循环中执行 `wait_pending -> mark_running -> planner.run`，两个指令不会交错调用同一机器人的原语。容量只限制待执行任务；满表拒绝新工作，不逐出等待者。

`history()` 最多保留 100 个任务，淘汰最久未更新者。每个任务只有一条记录，每次生命周期更新覆盖状态、时间和详情，再移动到最新位置。`/missions/stream` 投影完整有界历史，包括当前文档修订、步骤和动作，以及表中最近 20 个已结束任务。`records()` 本身在会话内无界，随每次准入增长；只有历史被裁剪。

全部操作在一个事件循环上运行，不加锁。`submit`、`resubmit` 与 `wait_pending` 的修改在检查与变更之间没有 `await`，因此在单次循环调度中原子完成，同步读取器不会看到半更新状态。`wait_pending` 使用单个 `asyncio.Event` 的先清除再等待模式，并与 `stop` 竞争。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [EI Core][doc:design.ei]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：core/ei/mission</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README.md)
- 同级文档：
  - [决策：从 Mission 语义到原语执行](decision.md)
  - [记忆与召回](memory.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.ei]: <../README.md>
[doc:design.ei.mission.missions:en]: <../../../../docs/core/ei/mission/missions.md>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.ei.library.missionqueue-missionstore]: <../../../api/sdk/ei/library_cn.md#doc-sdk-ei-library-missionqueue-missionstore>
<!-- doc-links:end -->
