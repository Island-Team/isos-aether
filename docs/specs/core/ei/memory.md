# Memory and recall

[中文][doc:design.ei.mission.memory:zh] | [Context, inference and mission execution][doc:design.ei] > Memory and recall

## Graph context journal

[Memory][doc:node.ei-mission.memory] owns the journal and the live Mission file. The manager creates an empty `config/mission.md` when the selected EI graph first needs it and preserves an existing file. Memory reads exact UTF-8 bytes up to 1 MiB. A model edit carries the digest of its source version. EI serializes competing writers, checks the current file and publishes the replacement atomically. A concurrent change resumes context with a diagnostic so the model can work from the new contents.

The deployment's EI data directory contains `mission/<deployment>/context.sqlite3`. The journal appends accepted context, plan, cell, step-result and task-outcome events in commit order. Finished task bodies are compressed with zlib and have a compact summary. For model requests, Memory builds a byte-bounded recent projection in order, using the summaries and marking omitted bodies. Context may further omit records to fit the carrier or model budget. The stored events stay available independently of those per-turn budgets. Context records include selected observations and optional image references, while image bytes remain on the inference path.

Each monitored run records its run ID, applied revision, UTC commit timestamp, and history epoch. An epoch is the portion of the journal eligible for recent model recall. Starting fresh opens a new epoch in the same database and leaves earlier epochs readable for inspection. Memory observes Mission edits during context publication and on a one-second timer so direct file edits can enter the journal while the graph is idle.

**Journal cutover.** The writer and Monitor require the current run-aware schema. Keep journals from before run identity was recorded as archives and open them with their original release. Starting a deployment on the current release requires a current journal or a new journal location.

Stop closes the SQLite journal. The latest live goal and eligible history are available on the next Run. Plan and execution session state start afresh. [Context assembly][doc:design.ei.cognition.context]

## Reusable memory services

The remaining memory stores and consolidation algorithms describe direct EI library use.

**Skill library.** The [SkillLibrary interface and examples][doc:sdk.ei.library.memory-stores-recall] let Python callers find reusable instructions. Each load validates all documents before returning a self-contained snapshot indexed by name. Replace the previous instance only on success so it remains usable after a failed refresh. Instructions are read-only. The [Skill node][doc:node.ei-mission.memory] uses the catalog for lookup and owns the selection for each operator order, including which instructions to send to the model and when a request expires. The library neither writes History nor executes skills.

**Keyword retrieval.** Loading builds an inverted index over metadata. Indexing and queries use Unicode NFKC normalization and case folding. Punctuation and underscores split words. Common English function words are skipped. Consecutive Han characters yield overlapping pairs, so 观察场景 yields 观察, 察场 and 场景. Each distinct query term contributes only the strongest matching field weight, 3 for name, 2 for tags and 1 for description. Retrieval needs lexical overlap. Use tags for bilingual aliases. Isolated Han characters do not match and shared pairs can cause false positives.

**Retrieval regression set.** The [queries](../../../../tests/ei/fixtures/skill_queries.jsonl) use a temporary catalog built from [test metadata](../../../../tests/ei/fixtures/skill_metadata.jsonl). Each row gives the group in `group`, the input in `query` and the expected first name or `null` for no results in `expected`. The command below prints passes per group. Baseline `a337e358` returned the correct first name for 8/23 queries and no results for 5/8 unrelated queries. Changing only retrieval yielded 18/23 and 8/8. Adding test tags yielded 23/23 and 8/8. These are development cases and do not estimate accuracy on real traffic.

**Verify the skill library.** Run the following command from the repository root with the EI development dependencies active on Python 3.12. Unit tests and the temporary catalog smoke test passed for English and Chinese lookup, invalid inputs and recovery after a failed load.

```bash
python -m pytest -q -s tests/ei/ei/test_skill_library.py tests/ei/ei/test_skill_retrieval.py
```

<a id="contents"></a>

[Architecture](memory.md#architecture) · [Design](memory.md#design)

<a id="overview"></a>

**Boundaries.** Memory never judges plan outcomes (the planner writes `succeeded`/`failed`/`aborted`; only the operator review path writes `effective`/`ineffective`), never calls the model, and never touches `core/bridge/eos`. Consumers are `decision` (planner writes and recalls, proposer estimates cost) and `bridge/operator` (the operator review route promotes); see [runtime supervision][doc:design.ei.runtime.runtime] for the layering and [mission decision design][doc:design.ei.mission.decision] for the planner's side of the loop.

## Architecture

```mermaid
flowchart LR
  q["Perception"] -->|"wait_changed wake"| c["Consolidation"]
  p["Planner"] -->|"upsert per executed step"| w["Working memory"]
  p -->|"drop at mission end"| w
  p -->|"save plan"| e["Episodic memory"]
  io["Operator review"] -->|"get_plan"| e
  rs["Recall"] --> e
  rs --> r["Reference memory"]
  docs["Docs corpus"] --> rs
  opt["Recall index"] -.-> rs
  rs -->|"recall digest into prompt"| p
  rs -->|"top-1 plan duration"| pr["Proposer"]
```

`consolidate.py` hosts `memory_consolidation_entry`, which wakes on perception changes. The planner checkpoints each executed step, saves the episodic plan at every mission end, then drops its working row. `RecallService` uses the optional `RecallIndex` and the corpus from `load_docs_corpus`; its top match supplies the proposer’s `est_cost_s`.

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

```mermaid
stateDiagram-v2
  direction LR
  [*] --> in_flight: mission start
  in_flight --> in_flight: step checkpoint
  in_flight --> concluded: mission end
  in_flight --> recovered: crash recovery
  recovered --> concluded: save aborted plan
  concluded --> indexed: index plan
  concluded --> promoted: operator review
```

On crash recovery, consolidation rechecks the working record and persists it as `aborted` with `crash_recovery`. `recall.index_plan` indexes the order and per-step summary, and operator review can call `reference.promote`.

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

```mermaid
flowchart LR
  root["Index setup"] -->|"disabled or import failed"| none["Keyword recall"]
  idx["Recall index"] --> svc["Recall service"]
  corpus["Docs corpus"] --> launch["Corpus indexing"]
  launch --> idx
  svc --> planner["Planner"]
```

The caller loads `[memory].docs_corpus` with `load_docs_corpus` and passes it to `index_docs_corpus`. `RecallService` supplies prior plans and document excerpts to the planner. If index setup is disabled or its import fails, recall uses keywords and skips document retrieval.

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

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.ei]: <../ei.md>
[doc:design.ei.cognition.context]: <context.md>
[doc:design.ei.mission.decision]: <decision.md>
[doc:design.ei.mission.memory:zh]: <../../../../docs_cn/specs/core/ei/memory_cn.md>
[doc:design.ei.runtime.runtime]: <supervision.md>
[doc:node.ei-mission.memory]: <../../node/ei/mission/memory.md>
[doc:sdk.ei.library.memory-stores-recall]: <library.md#doc-sdk-ei-library-memory-stores-recall>
[doc:sdk.ei.library.sqlitevecindex-embedtext]: <library.md#doc-sdk-ei-library-sqlitevecindex-embedtext>
<!-- doc-links:end -->
