# 记忆与召回

[English][doc:design.ei.mission.memory:en]

## 目录

[架构](memory_cn.md#架构) · [SDK][doc:sdk.ei.library.memory-stores-recall] · [设计](memory_cn.md#设计) · [验证][doc:contributing.verify-the-changed-boundary]

## 概述

记忆不判断计划结果：规划器写入 `succeeded`／`failed`／`aborted`，只有操作员审阅路径可写入 `effective`／`ineffective`。记忆不调用模型，也不接触 `core/bridge/eos`。消费者是 `decision`（规划器写入并召回，提议器估算成本）与 `bridge/operator`（操作员审阅路径提升记录）。依赖分层见[运行时设计][doc:design.ei.runtime.runtime]，规划器循环见[决策设计][doc:design.ei.mission.decision]。

## 架构

```mermaid
flowchart LR
  q["感知准入"] -->|"wait_changed 唤醒"| c["consolidate.py<br/>memory_consolidation_entry"]
  p["decision/planner.py<br/>DecisionPlanner"] -->|"每个执行步骤 upsert"| w["工作记忆"]
  p -->|"任务结束时删除"| w
  p -->|"每次任务结束 save_plan"| e["情景记忆"]
  io["io/northbound.py<br/>审阅路径"] -->|"get_plan"| e
  rs["recall.py<br/>RecallService"] --> e
  rs --> r["参考记忆"]
  docs["docs.py<br/>load_docs_corpus"] --> rs
  opt["core/mission/memory<br/>可选 RecallIndex"] -.-> rs
  rs -->|"召回摘要进入提示"| p
  rs -->|"首个计划时长"| pr["decision/proposer.py<br/>est_cost_s"]
```

各存储模块使用 `CREATE TABLE IF NOT EXISTS` 建立以下内部表：

**情景观测：** `store.py` 情景 `records`：`id`（主键）、`ts`、`kind`、`source`、`text`、`metadata`（JSON 字符串），每条已准入观测一行。

**情景计划：** `store.py` 情景 `plans`：`id`（主键）、`mission_id`、`order_text`、`outcome`、`started_at`、`finished_at`、`record_json`；完整 `PlanRecord` 保存为 JSON，类型化列用于结构化查询。

**工作计划：** `working.py` 的 `plans`：`mission_id`（主键）、`plan_json`、`updated_at`，每个运行中任务一行。

**已审查计划：** `reference.py` 的 `plans`：`plan_id`（主键）、`order_text`、`outcome`、`reviewed_at`、可空的 `review_note` 与 `record_json`。

## 内置调用边界

签名、参数、返回值与错误见 [EI SDK][doc:sdk.ei.library.memory-stores-recall]。本页解释结构、算法及恢复限制。

## 设计

<a id="三层存储与三个文件"></a>

**三层存储与三个文件：** 工作记忆是运行中任务计划的召回／诊断副本，每个任务一行，每步替换，任务结束删除。带版本的 Mission JSON 才是重启恢复的权威来源。启动时删除已由恢复任务检查点认领的工作行，防止整理过程把待恢复工作误判为中止计划。情景记忆保存已结束工作和观测；参考记忆是经人工审阅提炼的子集。

<a id="计划即记忆的生命周期"></a>

**计划即记忆的生命周期：**

```mermaid
stateDiagram-v2
  [*] --> in_flight: 任务开始，先构建召回摘要
  in_flight --> in_flight: 已执行步骤，更新工作记忆
  in_flight --> concluded: 任务结束，保存情景计划
  in_flight --> recovered: 崩溃后整理复查
  recovered --> concluded: 保存 aborted 与 crash_recovery
  concluded --> indexed: recall.index_plan，指令与逐步摘要
  concluded --> promoted: 操作员审阅，reference.promote
```

任务开始时，在首次模型调用前，规划器召回过去计划；失败计划仍作为反例，空摘要省略。执行期间，每个完成的原语步骤更新工作记录。每条退出路径都保存情景 `PlanRecord`、建立召回索引并删除工作行。记录保留任务优先级、修订、显式机器人目标和原语结果载荷。未尝试的步骤不写入。

<a id="召回摘要的精确上限"></a>

**召回摘要的精确上限：**

$$r = \texttt{recall\_limit} \in [0, 16],\quad \text{显示计划数} \le r,\quad \text{显示文档数} \le r$$

每个召回计划的指令长度不超过 80 字符时完整显示，否则显示前 77 字符加 `"..."`。最多渲染前 6 步：动作名用 `"; "` 连接后加 `-> outcome`，没有动作的步骤显示 `final -> outcome`；超过 6 步时追加 `...`。提升记录携带 `review_note` 时显示该行。每个文档片段约 200 字符，最多从最早查询词匹配前 50 字符开始，无匹配时从文件开头开始。召回仅为建议：规划器与提议器捕获 `sqlite3.ProgrammingError`；存储在关闭期间已关闭时记录 `plan_recall_failed`，任务继续且不带摘要。

<a id="index_plan-渲染"></a>

**index_plan 渲染：** `RecallService.index_plan` 将指令与每步一行的摘要组合成索引文本：

```python
names = [action.action for action in step.actions]
label = "; ".join(names) if names else "final"
lines.append(f"{label} -> {step.outcome.value}")
```

<a id="整理触发与崩溃恢复"></a>

**整理触发与崩溃恢复：** 整理没有定时器，每次准入通过 `wait_changed(stop)` 唤醒，每次执行两项工作。首先把 `records()` 当前 FIFO 快照通过按 ID 的 `append` 写入情景记忆；未变化的准入重复排空无效果，容量策略是拒绝而非逐出，因此重复处理不会丢失记录，高频类别的合并则是有意降级。然后复查工作存储，即最小实现的计划复查。`list_stale` 返回除 `active_mission()` 所报告任务外的工作行；活动身份由组合层的规划器 `running_mission_id` 提供。若残留计划尚未在情景记忆中，保存为 `aborted`、将结束时间设为当前时间，并添加 `source="memory"`、`event="crash_recovery"` 的注释，记录 `plan_crash_recovered`。无论是否已有情景记录，都删除残留工作行。

## 可选向量索引

`core/mission/memory/vec.py` 在记忆层的 `RecallIndex` 协议后提供可选 sqlite-vec 索引。缺少 `vec` 依赖时，仍可安全导入 `ei.core.mission.memory`；组合层退化为关键词召回。

<a id="架构"></a>

**架构：**

```mermaid
flowchart LR
  root -->|"禁用或导入失败"| none["None<br/>仅关键词召回，关闭文档检索"]
  idx --> svc["core/mission/memory<br/>RecallService"]
  corpus["[memory] docs_corpus<br/>load_docs_corpus"] --> launch["core.launch<br/>index_docs_corpus"]
  launch --> idx
  svc --> planner["decision/planner.py<br/>摘要：过去计划与文档片段"]
```

**ID 映射：** `plans_ids`／`documents_ids`：`id TEXT PRIMARY KEY`，把调用方选定的字符串 ID 映射到整数 rowid。

**向量表：** `plans_vec`／`documents_vec`：`CREATE VIRTUAL TABLE ... USING vec0(embedding float[<dim>])`，两张 `vec0` 虚表。

<a id="内置调用边界"></a>

**内置调用边界：** 签名、参数、返回值与错误见 [EI SDK][doc:sdk.ei.library.sqlitevecindex-embedtext]。本页解释结构、算法及恢复限制。

<a id="doc-design-ei-mission-memory-design"></a><a id="设计"></a>

**设计：**

<a id="嵌入输入的构建"></a>

**嵌入输入的构建：** 索引不解释文本，调用方提供字符串。文档整体建立索引。计划文本由指令及每步一行的 `primitive action(s) -> outcome` 组成；只有结束结果而无动作的步骤显示 `final -> outcome`。文档检索与持久计划形状相互独立。

<a id="哈希嵌入器"></a>

**哈希嵌入器：** `embed_text` 是确定性的本地有符号哈希嵌入器，用于离线最小实现。词元是小写字母数字连续段（`[a-z0-9]+`）；每个词元在一个哈希槽贡献 $\pm 1$，随后对向量进行 L2 归一化：

$$ \text{slot}(t) = \operatorname{int}(\text{sha256}(t)[:4]) \bmod d,\qquad v_{\text{slot}(t)} \mathrel{+}= \begin{cases}+1 & \text{sha256}(t)[4]\ \text{为偶数}\\ -1 & \text{为奇数}\end{cases},\qquad \hat{v} = \frac{v}{\lVert v\rVert_2} $$

没有词元时返回零向量。该方法匹配共享词汇而不保证语义理解，不能可靠处理同义词；中文文本若不含匹配的字母数字词元可能得到零向量。当前实现不下载模型或请求网络，真实语义嵌入可在未来通过相同协议替换。

<a id="查询路径"></a>

**查询路径：** `_search` 使用相同嵌入器编码查询，每张表执行一次 KNN 查询：

```sql
SELECT v.rowid, i.id FROM {table}_vec v
JOIN {table}_ids i ON i.rowid = v.rowid
WHERE v.embedding MATCH ? AND k = ?
ORDER BY v.distance
```

查询向量通过 `sqlite_vec.serialize_float32` 序列化。非零的索引与查询向量已归一化，因此按 L2 距离排序等价于按余弦相似度排序，单位向量满足 $\lVert u-v\rVert^2 = 2 - 2\cos(u,v)$。`limit <= 0` 直接返回 `[]`。

<a id="替换语义"></a>

**替换语义：** `_index` 保持 ID 映射 rowid 与 `vec0` rowid 配对：删除已有 ID 的向量及映射行，插入新的映射行，再以其 `cursor.lastrowid` 写入嵌入。同 ID 重新索引会替换条目，不积累旧向量，这也是协议要求。

<a id="缺少可选依赖时的降级"></a>

**缺少可选依赖时的降级：** sqlite-vec 不可用时，组合层不构建索引。`RecallService` 继续关键词计划查询、禁用文档检索，并把 `index_plan` 作为空操作；启动不会因此失败。

<a id="验证入口"></a>

**验证入口：** 可复现检查见 [EI 开发验证][doc:contributing.verify-the-changed-boundary]，历史结果见[变更记录][doc:versions]。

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
  - [任务调度与生命周期](mission-queue_cn.md)
  - [Python 节点发现与本地路由](node-host_cn.md)
  - [EI 节点编写与发现](node-sdk_cn.md)
  - [任务运行时的监督与恢复](supervision_cn.md)
  - [EI worker 与宿主接口](worker_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.ei]: <../ei_cn.md>
[doc:design.ei.mission.decision]: <decision_cn.md>
[doc:design.ei.mission.memory:en]: <../../../../docs/specs/core/ei/memory.md>
[doc:design.ei.runtime.runtime]: <supervision_cn.md>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.ei.library.memory-stores-recall]: <library_cn.md#doc-sdk-ei-library-memory-stores-recall>
[doc:sdk.ei.library.sqlitevecindex-embedtext]: <library_cn.md#doc-sdk-ei-library-sqlitevecindex-embedtext>
[doc:versions]: <../../../changelog_cn.md>
<!-- doc-links:end -->
