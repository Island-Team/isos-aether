# 记忆与召回

[English][doc:design.ei.mission.memory:en] | [上下文、推理与任务执行][doc:design.ei] > 记忆与召回

## 图中的上下文日志

[Memory][doc:node.ei-mission.memory] 管理日志和实时 Mission 文件。所选 EI 图首次需要时，管理器创建空的 `config/mission.md`，已有文件则保留。Memory 读取精确的 UTF-8 字节，最多 1 MiB。模型编辑携带来源版本的摘要。EI 串行处理竞争写入，核对当前文件并原子发布新内容。并发修改时，上下文携带诊断恢复，模型可以基于新内容继续工作。

部署的 EI 数据目录包含 `mission/<部署名>/context.sqlite3`。日志按提交顺序追加已接纳的上下文、计划、单元、步骤结果及任务结果事件。已结束任务的正文用 zlib 压缩，并保存精简摘要。模型请求使用按顺序排列、有字节预算的近期投影，其中使用摘要并标记省略的正文。Context 可以为适配载体或模型预算进一步省略记录。已保存事件独立于每轮预算。上下文记录包含所选观测和可选图像引用，图像字节沿推理路径传输。

每次受监控的运行保存 Run ID、已应用的修订版本、UTC 提交时间戳及历史分代。分代划定了模型可召回的近期日志范围。开始新的历史时，在同一数据库中创建新分代，先前的分代仍可查阅。Memory 在发布上下文时及通过一秒定时器检查 Mission 文件，以便在图空闲时也可记录直接编辑。

**日志切换。** 写入端和监控均要求当前带运行标识的模式。引入运行标识前的日志应作为归档保留，并使用原版本打开。使用当前版本启动部署时，需要当前格式的日志或新的日志位置。

Stop 关闭 SQLite 日志。下次 Run 可以读取最新的实时目标和当前分代的历史。Plan 与执行会话从新状态开始。[上下文组装][doc:design.ei.cognition.context]

## 可复用的记忆服务

下列记忆存储和巩固算法适用于直接调用 EI 库。

**技能库。** [SkillLibrary 接口与示例][doc:sdk.ei.library.memory-stores-recall]供 Python 调用方查找可复用的操作说明。每次加载先验证全部文档，再按名称注册为独立快照。调用方在加载成功后替换原实例，失败时仍可查询旧实例。技能正文只供读取。[Environment][doc:nodes.ei.cognition.context] 可选取操作说明供模型参考。技能库不写入 History，也不执行技能。

**关键词检索。** 加载时根据元数据构建倒排索引。索引与查询均做 Unicode NFKC 规范化和大小写折叠，标点与下划线分词。过滤常见英文虚词，连续汉字取重叠双字，例如“观察场景”生成“观察、察场、场景”。每个查询词只取一次最高字段权重，名称为 3，标签为 2，描述为 1。检索依赖字面重合，中英文别名可写入标签。单个汉字不参与检索，短语重叠也可能误命中。

**检索回归集。** [查询样本](../../../../tests/ei/fixtures/skill_queries.jsonl)使用[测试元数据](../../../../tests/ei/fixtures/skill_metadata.jsonl)生成的临时目录。每行的 `group` 标明分组，`query` 是输入，`expected` 是预期首位名称或表示应返回空结果的 `null`。下方命令分别输出各组通过数。基线 `a337e358` 首位命中 8/23，无关查询正确返回空结果 5/8。仅更换算法后分别为 18/23 和 8/8，补充测试标签后为 23/23 和 8/8。这些样本用于调试，无法估算真实用户请求的准确率。

**验证技能库。** 在启用 EI 开发依赖的 Python 3.12 环境中，从仓库根目录运行以下命令。单元测试和临时目录冒烟测试均已通过，覆盖中英文检索、非法输入和加载失败后的恢复。

```bash
python -m pytest -q -s tests/ei/ei/test_skill_library.py tests/ei/ei/test_skill_retrieval.py
```

<a id="目录"></a>

[架构](memory_cn.md#架构) · [设计](memory_cn.md#设计)

<a id="概述"></a>

**边界。** 记忆不判断计划结果：规划器写入 `succeeded`／`failed`／`aborted`，只有操作员审阅路径可写入 `effective`／`ineffective`。记忆不调用模型，也不接触 `core/bridge/eos`。消费者是 `decision`（规划器写入并召回，提议器估算成本）与 `bridge/operator`（操作员审阅路径提升记录）。依赖分层见[运行时设计][doc:design.ei.runtime.runtime]，规划器循环见[决策设计][doc:design.ei.mission.decision]。

## 架构

```mermaid
flowchart LR
  q["感知"] -->|"wait_changed 唤醒"| c["整理"]
  p["规划器"] -->|"每个执行步骤 upsert"| w["工作记忆"]
  p -->|"任务结束时删除"| w
  p -->|"保存计划"| e["情景记忆"]
  io["操作员审阅"] -->|"get_plan"| e
  rs["召回"] --> e
  rs --> r["参考记忆"]
  docs["文档语料"] --> rs
  opt["召回索引"] -.-> rs
  rs -->|"召回摘要进入提示"| p
  rs -->|"首个计划时长"| pr["提议器"]
```

`consolidate.py` 中的 `memory_consolidation_entry` 由感知变化唤醒。规划器为每个已执行步骤建立检查点，每次任务结束时保存情景计划并删除工作行。`RecallService` 使用可选的 `RecallIndex` 和 `load_docs_corpus` 提供的语料，将首个匹配计划的时长提供给提议器作为 `est_cost_s`。

各存储模块使用 `CREATE TABLE IF NOT EXISTS` 建立以下内部表：

**情景观测。** `store.py` 情景 `records`：`id`（主键）、`ts`、`kind`、`source`、`text`、`metadata`（JSON 字符串），每条已准入观测一行。

**情景计划。** `store.py` 情景 `plans`：`id`（主键）、`mission_id`、`order_text`、`outcome`、`started_at`、`finished_at`、`record_json`；完整 `PlanRecord` 保存为 JSON，类型化列用于结构化查询。

**工作计划。** `working.py` 的 `plans`：`mission_id`（主键）、`plan_json`、`updated_at`，每个运行中任务一行。

**已审查计划。** `reference.py` 的 `plans`：`plan_id`（主键）、`order_text`、`outcome`、`reviewed_at`、可空的 `review_note` 与 `record_json`。

## 内置调用边界

签名、参数、返回值与错误见 [EI SDK][doc:sdk.ei.library.memory-stores-recall]。本页解释结构、算法及恢复限制。

## 设计

<a id="三层存储与三个文件"></a>

**三层存储与三个文件。** 工作记忆是运行中任务计划的召回／诊断副本，每个任务一行，每步替换，任务结束删除。带版本的 Mission JSON 才是重启恢复的权威来源。启动时删除已由恢复任务检查点认领的工作行，防止整理过程把待恢复工作误判为中止计划。情景记忆保存已结束工作和观测；参考记忆是经人工审阅提炼的子集。

<a id="计划即记忆的生命周期"></a>

```mermaid
stateDiagram-v2
  direction LR
  state "执行中" as in_flight
  state "已恢复" as recovered
  state "已结束" as concluded
  state "已索引" as indexed
  state "已晋升" as promoted
  [*] --> in_flight: 任务开始
  in_flight --> in_flight: 步骤检查点
  in_flight --> concluded: 任务结束
  in_flight --> recovered: 崩溃恢复
  recovered --> concluded: 保存中止计划
  concluded --> indexed: 索引计划
  concluded --> promoted: 操作员审阅
```

崩溃恢复时，整理过程复查工作记录，并以 `aborted` 状态和 `crash_recovery` 原因保存。`recall.index_plan` 索引指令和逐步摘要，操作员审阅可调用 `reference.promote`。

任务开始时，在首次模型调用前，规划器召回过去计划；失败计划仍作为反例，空摘要省略。执行期间，每个完成的原语步骤更新工作记录。每条退出路径都保存情景 `PlanRecord`、建立召回索引并删除工作行。记录保留任务优先级、修订、显式机器人目标和原语结果载荷。未尝试的步骤不写入。

<a id="召回摘要的精确上限"></a>

**召回摘要的精确上限：**

$$r = \texttt{recall\_limit} \in [0, 16],\quad \text{显示计划数} \le r,\quad \text{显示文档数} \le r$$

每个召回计划的指令长度不超过 80 字符时完整显示，否则显示前 77 字符加 `"..."`。最多渲染前 6 步：动作名用 `"; "` 连接后加 `-> outcome`，没有动作的步骤显示 `final -> outcome`；超过 6 步时追加 `...`。提升记录携带 `review_note` 时显示该行。每个文档片段约 200 字符，最多从最早查询词匹配前 50 字符开始，无匹配时从文件开头开始。召回仅为建议：规划器与提议器捕获 `sqlite3.ProgrammingError`；存储在关闭期间已关闭时记录 `plan_recall_failed`，任务继续且不带摘要。

<a id="index_plan-渲染"></a>

**index_plan 渲染。** `RecallService.index_plan` 将指令与每步一行的摘要组合成索引文本：

```python
names = [action.action for action in step.actions]
label = "; ".join(names) if names else "final"
lines.append(f"{label} -> {step.outcome.value}")
```

<a id="整理触发与崩溃恢复"></a>

**整理触发与崩溃恢复。** 整理没有定时器，每次准入通过 `wait_changed(stop)` 唤醒，每次执行两项工作。首先把 `records()` 当前 FIFO 快照通过按 ID 的 `append` 写入情景记忆；未变化的准入重复排空无效果，容量策略是拒绝而非逐出，因此重复处理不会丢失记录，高频类别的合并则是有意降级。然后复查工作存储，即最小实现的计划复查。`list_stale` 返回除 `active_mission()` 所报告任务外的工作行；活动身份由组合层的规划器 `running_mission_id` 提供。若残留计划尚未在情景记忆中，保存为 `aborted`、将结束时间设为当前时间，并添加 `source="memory"`、`event="crash_recovery"` 的注释，记录 `plan_crash_recovered`。无论是否已有情景记录，都删除残留工作行。

## 可选向量索引

`core/mission/memory/vec.py` 在记忆层的 `RecallIndex` 协议后提供可选 sqlite-vec 索引。缺少 `vec` 依赖时，仍可安全导入 `ei.core.mission.memory`；组合层退化为关键词召回。

<a id="架构"></a>

```mermaid
flowchart LR
  root["索引设置"] -->|"禁用或导入失败"| none["关键词召回"]
  idx["召回索引"] --> svc["召回服务"]
  corpus["文档语料"] --> launch["语料索引"]
  launch --> idx
  svc --> planner["规划器"]
```

调用方用 `load_docs_corpus` 加载 `[memory].docs_corpus` 并传给 `index_docs_corpus`。`RecallService` 向规划器提供过去的计划和文档片段。如果禁用索引或导入失败，则只使用关键词召回，关闭文档检索。

**ID 映射。** `plans_ids`／`documents_ids`：`id TEXT PRIMARY KEY`，把调用方选定的字符串 ID 映射到整数 rowid。

**向量表。** `plans_vec`／`documents_vec`：`CREATE VIRTUAL TABLE ... USING vec0(embedding float[<dim>])`，两张 `vec0` 虚表。

<a id="内置调用边界"></a>

**内置调用边界。** 签名、参数、返回值与错误见 [EI SDK][doc:sdk.ei.library.sqlitevecindex-embedtext]。本页解释结构、算法及恢复限制。

<a id="doc-design-ei-mission-memory-design"></a><a id="设计"></a>

**设计：**

<a id="嵌入输入的构建"></a>

**嵌入输入的构建。** 索引不解释文本，调用方提供字符串。文档整体建立索引。计划文本由指令及每步一行的 `primitive action(s) -> outcome` 组成；只有结束结果而无动作的步骤显示 `final -> outcome`。文档检索与持久计划形状相互独立。

<a id="哈希嵌入器"></a>

**哈希嵌入器。** `embed_text` 是确定性的本地有符号哈希嵌入器，用于离线最小实现。词元是小写字母数字连续段（`[a-z0-9]+`）；每个词元在一个哈希槽贡献 $\pm 1$，随后对向量进行 L2 归一化：

$$ \text{slot}(t) = \operatorname{int}(\text{sha256}(t)[:4]) \bmod d,\qquad v_{\text{slot}(t)} \mathrel{+}= \begin{cases}+1 & \text{sha256}(t)[4]\ \text{为偶数}\\ -1 & \text{为奇数}\end{cases},\qquad \hat{v} = \frac{v}{\lVert v\rVert_2} $$

没有词元时返回零向量。该方法匹配共享词汇而不保证语义理解，不能可靠处理同义词；中文文本若不含匹配的字母数字词元可能得到零向量。当前实现不下载模型或请求网络，真实语义嵌入可在未来通过相同协议替换。

<a id="查询路径"></a>

**查询路径。** `_search` 使用相同嵌入器编码查询，每张表执行一次 KNN 查询：

```sql
SELECT v.rowid, i.id FROM {table}_vec v
JOIN {table}_ids i ON i.rowid = v.rowid
WHERE v.embedding MATCH ? AND k = ?
ORDER BY v.distance
```

查询向量通过 `sqlite_vec.serialize_float32` 序列化。非零的索引与查询向量已归一化，因此按 L2 距离排序等价于按余弦相似度排序，单位向量满足 $\lVert u-v\rVert^2 = 2 - 2\cos(u,v)$。`limit <= 0` 直接返回 `[]`。

<a id="替换语义"></a>

**替换语义。** `_index` 保持 ID 映射 rowid 与 `vec0` rowid 配对：删除已有 ID 的向量及映射行，插入新的映射行，再以其 `cursor.lastrowid` 写入嵌入。同 ID 重新索引会替换条目，不积累旧向量，这也是协议要求。

<a id="缺少可选依赖时的降级"></a>

**缺少可选依赖时的降级。** sqlite-vec 不可用时，组合层不构建索引。`RecallService` 继续关键词计划查询、禁用文档检索，并把 `index_plan` 作为空操作；启动不会因此失败。

<a id="验证入口"></a>

**验证入口。** 可复现检查见 [EI 开发验证][doc:contributing.verify-the-changed-boundary]，历史结果见[变更记录][doc:versions]。

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.ei]: <../ei_cn.md>
[doc:design.ei.cognition.context]: <context_cn.md>
[doc:design.ei.mission.decision]: <decision_cn.md>
[doc:design.ei.mission.memory:en]: <../../../../docs/specs/core/ei/memory.md>
[doc:design.ei.runtime.runtime]: <supervision_cn.md>
[doc:node.ei-mission.memory]: <../../node/ei/mission/memory_cn.md>
[doc:nodes.ei.cognition.context]: <../../node/ei/cognition/context_cn.md>
[doc:sdk.ei.library.memory-stores-recall]: <library_cn.md#doc-sdk-ei-library-memory-stores-recall>
[doc:sdk.ei.library.sqlitevecindex-embedtext]: <library_cn.md#doc-sdk-ei-library-sqlitevecindex-embedtext>
[doc:versions]: <../../../changelog_cn.md>
<!-- doc-links:end -->
