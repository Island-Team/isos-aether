# Memory and recall

Mission memory retains working, episodic and reference records for recall. Consolidation persists admitted evidence, and the operator review route records judgments about past results.

**Runtime scope:** These are reusable library APIs. The graph owner does not start the retired pipeline or automatically wire its model, memory, queue or operation services. Explicit callers own construction and cleanup.

[中文][doc:design.ei.mission.memory:zh]

<a id="contents"></a>

[Architecture](memory.md#architecture) · [SDK][doc:sdk.ei.library.memory-stores-recall] · [Design](memory.md#design) · [Testing][doc:contributing.verify-the-changed-boundary]

<a id="overview"></a>

**Boundaries.** Memory never judges plan outcomes (the planner writes `succeeded`/`failed`/`aborted`; only the operator review path writes `effective`/`ineffective`), never calls the model, and never touches `core/bridge/eos`. Consumers are `decision` (planner writes and recalls, proposer estimates cost) and `bridge/operator` (the operator review route promotes); see [runtime supervision][doc:design.ei.runtime.runtime] for the layering and [mission decision design][doc:design.ei.mission.decision] for the planner's side of the loop.

## Architecture

```mermaid
flowchart LR
  q["perception admission"] -->|"wait_changed wake"| c["consolidate.py<br/>memory_consolidation_entry"]
  p["decision/planner.py<br/>DecisionPlanner"] -->|"upsert per executed step"| w["Working memory"]
  p -->|"drop at mission end"| w
  p -->|"save_plan at every mission end"| e["Episodic memory"]
  io["io/northbound.py<br/>review route"] -->|"get_plan"| e
  rs["recall.py<br/>RecallService"] --> e
  rs --> r["Reference memory"]
  docs["docs.py<br/>load_docs_corpus"] --> rs
  opt["core/mission/memory<br/>RecallIndex (optional)"] -.-> rs
  rs -->|"recall digest into prompt"| p
  rs -->|"top-1 plan duration"| pr["decision/proposer.py<br/>est_cost_s"]
```

Schemas (created with `CREATE TABLE IF NOT EXISTS` in each store module):

**Episodic observations.** `store.py` episodic `records`: `id` (PK), `ts`, `kind`, `source`, `text`, `metadata` (JSON string) — one row per admitted observation.

**Episodic plans.** `store.py` episodic `plans`: `id` (PK), `mission_id`, `order_text`, `outcome`, `started_at`, `finished_at`, `record_json` — the full `PlanRecord` as JSON; the typed columns exist for structured queries.

**Working plans.** `working.py` `plans`: `mission_id` (PK), `plan_json`, `updated_at` — one row per running mission.

**Reviewed plans.** `reference.py` `plans`: `plan_id` (PK), `order_text`, `outcome`, `reviewed_at`, `review_note` (nullable), `record_json`.

## Built-in call boundary

See [EI SDK][doc:sdk.ei.library.memory-stores-recall] for signatures, parameters, returns, and errors. This page focuses on structures, algorithms, and recovery limits.

## Design

<a id="three-tiers-three-files"></a>

**Three tiers, three files.** Working memory is a recall/diagnostic copy of the running mission's in-flight plan: one row, replaced per step, dropped at mission end. The versioned Mission JSON is authoritative for restart recovery. Startup removes working rows already claimed by restored mission checkpoints, preventing consolidation from misclassifying pending restored work as an aborted plan. Episodic memory is the append-only log of concluded work and observations. Reference memory is the distilled, human-reviewed subset.

<a id="plans-as-memory-lifecycle"></a>

**Plans-as-memory lifecycle:**

```mermaid
stateDiagram-v2
  [*] --> in_flight: mission start (recall digest built first)
  in_flight --> in_flight: executed step -> working upsert
  in_flight --> concluded: mission end -> episodic save_plan
  in_flight --> recovered: crash -> consolidation re-check
  recovered --> concluded: persisted as aborted + crash_recovery
  concluded --> indexed: recall.index_plan (order + per-step summary)
  concluded --> promoted: operator review -> reference.promote
```

At mission start, before the first model call, the planner recalls prior plans; failed plans remain counter-examples and an empty digest is omitted. During execution, each completed primitive step checkpoints the working record. Every exit path saves an episodic `PlanRecord`, indexes it for recall, and drops the working row. Records retain mission priority, revision, explicit robot targeting, and primitive result payloads. Steps never attempted are absent.

<a id="recall-digest-construction-exact-caps"></a>

**Recall digest construction (exact caps):**

$$r = \texttt{recall\_limit} \in [0, 16],\quad \text{plans shown} \le r,\quad \text{docs shown} \le r$$

Per recalled plan, the order text renders in full when $\lvert\texttt{order}\rvert \le 80$, else the first 77 characters plus `"..."`. At most the first 6 steps are rendered — each as `action names joined by "; " -> outcome`, or `final -> outcome` for a step that issued no actions — with a trailing `...` entry when the plan has more than 6. The `review_note` line appears when the promoted record carries one. Each docs excerpt spans ~200 characters, starting up to $\lfloor 200/4 \rfloor = 50$ characters before the earliest query-token match (else the file head). Recall is advisory: both planner and proposer wrap the service calls in `try/except sqlite3.ProgrammingError` — a store closed mid-shutdown logs `plan_recall_failed` and the mission proceeds without the digest.

<a id="index_plan-rendering"></a>

**index_plan rendering.** `RecallService.index_plan` builds the indexed text as the order plus one line per step:

```python
names = [action.action for action in step.actions]
label = "; ".join(names) if names else "final"
lines.append(f"{label} -> {step.outcome.value}")
```

<a id="consolidation-triggers-and-crash-recovery"></a>

**Consolidation triggers and crash recovery:** There is no timer: the loop wakes on every admission (`wait_changed(stop)`) and does two things per wake. First it drains `records()` (the current FIFO snapshot) into episodic with id-keyed `append` — an unchanged admission drains as a no-op, and the admission's capacity policy is reject-not-evict, so re-draining loses nothing (coalesced high-rate kinds degrade by design). Second it re-checks the working store — the MVP form of §3.3 plan re-checking. Rows reported by `list_stale` (every mission except the one `active_mission()` reports — the planner's `running_mission_id` provider in the caller) belong to missions that died mid-write: if the plan id is not already in episodic, it is saved with outcome `aborted`, `finished_at` = now, and a `crash_recovery` annotation (`source="memory"`, `event="crash_recovery"`, log `plan_crash_recovered`); the stale row is dropped either way.

## Optional vector index

`core/mission/memory/vec.py` supplies the optional sqlite-vec index behind the memory layer's `RecallIndex` protocol. Importing `ei.core.mission.memory` remains safe when the `vec` extra is absent; composition degrades to keyword recall.

<a id="architecture"></a>

**Architecture:**

```mermaid
flowchart LR
  root -->|"disabled or import failed"| none["None<br/>keyword-only recall, docs off"]
  idx --> svc["core/mission/memory<br/>RecallService"]
  corpus["[memory] docs_corpus<br/>load_docs_corpus"] --> launch["caller<br/>index_docs_corpus"]
  launch --> idx
  svc --> planner["decision/planner.py<br/>digest: prior plans + docs excerpts"]
```

**ID mapping.** `plans_ids` / `documents_ids`: `id TEXT PRIMARY KEY` — the id-mapping tables bridging caller-chosen string ids to integer rowids.

**Vector tables.** `plans_vec` / `documents_vec`: `CREATE VIRTUAL TABLE ... USING vec0(embedding float[<dim>])` — the two `vec0` virtual tables.

<a id="built-in-call-boundary"></a>

**Built-in call boundary.** See [EI SDK][doc:sdk.ei.library.sqlitevecindex-embedtext] for signatures, parameters, returns, and errors. This page focuses on structures, algorithms, and recovery limits.

<a id="doc-design-ei-mission-memory-design"></a><a id="design"></a>

**Design:**

<a id="embedding-input-construction"></a>

**Embedding input construction.** The index is text-agnostic: callers provide a string. Documents are indexed whole. Plan text is assembled from the order plus one `primitive action(s) -> outcome` line per step; a final-only step renders `final -> outcome`. Document retrieval is independent of the persisted plan shape.

<a id="the-hashing-embedder"></a>

**The hashing embedder.** `embed_text` is a deterministic local signed-hashing embedder — the offline MVP. Tokens are lowercase alphanumeric runs (`[a-z0-9]+`); each token contributes $\pm 1$ at one hashed slot, then the vector is L2-normalized:

$$ \text{slot}(t) = \operatorname{int}(\text{sha256}(t)[:4]) \bmod d,\qquad v_{\text{slot}(t)} \mathrel{+}= \begin{cases}+1 & \text{sha256}(t)[4]\ \text{even}\\ -1 & \text{odd}\end{cases},\qquad \hat{v} = \frac{v}{\lVert v\rVert_2} $$

Tokenless text returns the zero vector. This method matches shared vocabulary rather than semantic meaning and does not reliably capture synonyms; Chinese text without matching alphanumeric tokens can map to zero. The current implementation downloads no model and performs no network requests. A semantic embedder would require a separately qualified implementation behind the same protocol.

<a id="query-path"></a>

**Query path.** `_search` embeds the query with the same embedder and runs one KNN query per table:

```sql
SELECT v.rowid, i.id FROM {table}_vec v
JOIN {table}_ids i ON i.rowid = v.rowid
WHERE v.embedding MATCH ? AND k = ?
ORDER BY v.distance
```

with the query vector serialized via `sqlite_vec.serialize_float32`. Because nonzero indexed and query vectors are L2-normalized, ordering by L2 distance is cosine-equivalent ($\lVert u-v\rVert^2 = 2 - 2\cos(u,v)$ for unit vectors). `limit <= 0` short-circuits to `[]`.

<a id="replace-semantics"></a>

**Replace semantics.** `_index` keeps the id-mapping rowid and the `vec0` rowid paired: an existing id's vec row and mapping row are deleted, a fresh mapping row is inserted, and the embedding is written under its `cursor.lastrowid`. Re-indexing an id therefore replaces its entry — the Protocol contract — without accumulating stale vectors.

<a id="degradation-without-the-extra"></a>

**Degradation without the extra.** If sqlite-vec is unavailable, composition builds no index. `RecallService` continues with keyword plan search, disables docs retrieval, and treats `index_plan` as a no-op; startup does not fail.

<a id="verification-entry"></a>

**Verification entry.** Commands and historical results are recorded in [EI development verification][doc:contributing.verify-the-changed-boundary].

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/core/ei</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [External discovery and observation admission](bridge.md)
  - [Context and prompt assembly](context.md)
  - [Decision: from Mission meaning to primitive execution](decision.md)
  - [Model clients and inference lifecycle](inference.md)
  - [EI library interfaces](library.md)
  - [Mission scheduling and lifecycle](mission-queue.md)
  - [Python node discovery and local routing](node-host.md)
  - [EI node authoring and discovery](node-sdk.md)
  - [EI Agent runtime supervision and recovery](supervision.md)
  - [EI worker and hosting interfaces](worker.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.ei.mission.decision]: <decision.md>
[doc:design.ei.mission.memory:zh]: <../../../../docs_cn/specs/core/ei/memory_cn.md>
[doc:design.ei.runtime.runtime]: <supervision.md>
[doc:sdk.ei.library.memory-stores-recall]: <library.md#doc-sdk-ei-library-memory-stores-recall>
[doc:sdk.ei.library.sqlitevecindex-embedtext]: <library.md#doc-sdk-ei-library-sqlitevecindex-embedtext>
<!-- doc-links:end -->
