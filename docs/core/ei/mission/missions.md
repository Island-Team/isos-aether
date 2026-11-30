# Mission scheduling and lifecycle

[中文][doc:design.ei.mission.missions:zh]

## Contents

[Architecture](missions.md#architecture) · [SDK][doc:sdk.ei.library.missionqueue-missionstore] · [Design](missions.md#design) · [Testing][doc:contributing.verify-the-changed-boundary]

## Architecture

`core/mission/queue/queue.py` owns `MissionQueue`; `queue/__init__.py` explicitly exports the existing queue, store, document and mutation interfaces. Durable records and plans remain reusable owner/operator services in Core. `core/mission/decision/decision.py` owns the serial `decision_entry` loop; the separate priority graph node stays under `node/mission/queue/`.

```mermaid
flowchart LR
  proposer["decision proposer / internal source"] -->|"submit"| table
  prop["decision proposer<br/>source=self.proposer"] -->|"submit origin=self<br/>gated by self_pending_count"| table
  table["MissionQueue<br/>bounded pending table<br/>ordered by class, band, score, age"]
  table -->|"wait_pending pops the head"| loop["decision_entry loop<br/>(serial execution)"]
  loop -->|"mark_running"| planner["planner.run<br/>(one mission at a time)"]
  planner -->|"check_preemption at each<br/>step boundary"| table
  loop -->|"resubmit / finish"| table
  table -->|"add_listener + snapshot"| stream["bridge/operator /missions/stream WS"]
```

## Built-in call boundary

See [EI SDK][doc:sdk.ei.library.missionqueue-missionstore] for signatures, parameters, returns, and errors. This page focuses on structures, algorithms, and recovery limits.

## Design

<a id="named-mission-templates"></a>

**Named Mission templates:** Template steps carry stable IDs, semantic outcomes, `required`, `after`, and `terminal` metadata. Required steps cannot be edited or removed by planner commands. A pending non-terminal step is ready only after all dependencies are `DONE`; a terminal cleanup step may run after dependencies settle as either `DONE` or `FAILED`. Successful primitive execution moves a required step to `VERIFYING`; only an explicit later `plan complete` with non-empty evidence makes it `DONE`, while `plan retry` returns it to `PENDING` and `plan fail` records a blocker. Finalization requires every required step to be `DONE` or `FAILED` and every terminal step to be `DONE`.

<a id="mission-state-in-agent-prompts"></a>

**Mission state in agent prompts:** The mission table has two projections. `bridge/operator` publishes the full structured table to the TUI and northbound `/missions/stream`; model lanes receive a compact deterministic `MISSION_TABLE` with the running Mission first and pending Missions in scheduler order. Each line explicitly names `role`, short ID, lifecycle `state`, origin, band, queue position, and quoted order. The active planner additionally receives its authoritative `MISSION role=active` line, `CURRENT_STEP`, and one `STEP` line per semantic outcome. Step lines use literal runtime state plus a derived role: `current`, `ready`, `future`, `verify`, or `settled`; primitive outcomes include the robot/device target. The shared table is rebuilt on every mission mutation, so admission, start, completion, and failure are visible without waiting for perception. The planner remains serial: the table is awareness, not a second execution channel, and only the active Mission may issue actions.

<a id="table-lifecycle"></a>

**Table lifecycle:**

```mermaid
stateDiagram-v2
  [*] --> pending : submit admits
  pending --> running : wait_pending hands off + mark_running
  running --> succeeded : finish SUCCEEDED
  running --> failed : finish FAILED
  pending --> cancelled : cancel with matching revision
  running --> pending : resubmit after step-boundary yield
  succeeded --> [*]
  failed --> [*]
  cancelled --> [*]
```

There is no `preempted` or `aborted` mission state. `CANCELLED` is a durable terminal state used only for explicit cancellation while a mission is physically pending. Preemption is `running -> pending` through `resubmit`, and the aborted outcome lives on the **plan record**, not the mission record. On shutdown mid-mission, the current plan is saved `aborted` as a checkpoint and the mission returns to durable `PENDING`; a later launch resumes it only when mission preload is enabled. The plan is the mission's surviving execution artifact: the model edits pending semantic work, the runtime owns step status, and the table owns admission and ordering.

A resubmitted mission that wins selection again starts a fresh planner run from the latest Plan synchronized into its Mission document. Settled barriers remain execution history, and pending semantic work remains available to the new planner run; episodic plans-as-memory provide additional recall rather than the sole continuity mechanism.

<a id="mission-documents"></a>

**Mission documents:**

**Document:** `MissionDocument` — `mission_id`, `order`, dynamic `priority`, typed `priority_band`, `revision` (starts at 1, must increment), `state` (`MissionState`), `result`/`reason`, and the ordered `steps`. A model validator enforces unique, ascending step indexes. Its `completeness` uses settled semantic Plan steps when a nonempty Plan is present; otherwise it uses settled document actions (`DONE` or `FAILED`). An empty document is 0.0.

**Plan:** `MissionPlan` — `plan_id`, title, revision, plan state, results/reason, ordered `steps`, and recursive `subplans`. The planner synchronizes its live `PlanRecord` into this graph after every barrier and at termination.

**Step:** `MissionStep` — `index` (>= 1), stable optional `id`, `state` (`StepState`: `pending -> executing -> verifying -> done | failed`), `required`, `after`, `terminal`, `evidence`, `result`/`reason`, and an `actions` list. The validator enforces the one-robot-per-step invariant (a `robot_id` may appear only once within a step), unique action indexes, and actions ordered by index.

**Action:** `MissionAction` — `index` (>= 1), an explicit `robot_id` (non-blank; never inferred from the action name), `action`, `arguments`, `intent`, `state` (`ActionState`: `pending`, `executing`, `done`, or `failed`), `result`, `reason`.

**Revision:** `MissionRevision` — `revision`, `accepted_at` (UTC), and the accepted `document` snapshot; the table keeps one per accepted edit, oldest first.

**Edit admission:** `validate_edit(current, proposed)` — the edit contract, raising `ValueError` on violation: the `mission_id` cannot change, the `revision` must increment by exactly one, and any step that has left `PENDING` must remain unchanged. Required Plan steps remain unchanged even while pending, so generic document revision cannot bypass template protection; ordinary pending work remains editable.

<a id="the-39-priority-score"></a>

**The §3.9 priority score:** `score_mission` (pure, injected clock, no I/O) computes a weighted additive score per mission:

$$ \mathrm{score} = w_{\text{urgency}}\cdot\mathrm{urgency} + w_{\text{value}}\cdot\mathrm{value} - w_{\text{cost}}\cdot\mathrm{est\_cost} + w_{\text{age}}\cdot\min\!\Big(\tfrac{\mathrm{age}}{\tau_{\text{age}}},\ 1\Big) $$

<a id="origin-is-a-class-not-a-term"></a>

**Origin is a class, not a term:** `class_rank("operator") = 0`, `class_rank("self") = 1`; `band_rank(low, normal, high, urgent) = (0, 1, 2, 3)`. The pending table orders by the ascending key (smaller taken first):

$$ \mathrm{key}(r) = \big(\mathrm{class\_rank}(r),\ -\mathrm{band\_rank}(r),\ -\mathrm{score}(r,\mathrm{now}),\ \mathrm{submitted\_at}(r)\big) $$

`MissionPriority.order_key` returns exactly this 4-tuple (the `submitted_at` component resolves same-band, same-score ties deterministically). Because class ranks first, **no band or score a self-proposed mission can reach crosses the class boundary**. Within one class, a higher band always wins; dynamic score and age only order work within the same band.

<a id="scores-recompute-at-selection-time"></a>

**Scores recompute at selection time:** Every selection (`best_pending`, `wait_pending`'s `_pop_best`) re-sorts the pending table, and the sort recomputes each score with the current clock — the age term grows while a mission waits — then writes it back to `record.priority`. `check_preemption` does the same on both sides: it builds fresh `MissionPriority` entries for the running record and the refreshed head (`_entry`), so the yield decision never compares stale scores. Two consequences. The score a client sees in a `/missions/stream` frame is the value as of the last table sort, which may trail the true selection order by one mutation. And the age a mission banks while waiting counts at the next comparison — against a stream of fresh, slightly better-scoring arrivals each starting at age zero, a waiting mission's score keeps rising until the `w_age` term saturates, which is a bounded aging aid, and the banked age also counts toward `preempt_margin` against a later-started running mission. This does not guarantee freedom from starvation across origin classes or priority bands, or after the age term saturates.

<a id="preemption-at-step-boundaries"></a>

**Preemption at step boundaries:** `should_preempt(running, pending)` is lexicographic before score hysteresis: a lower origin class always wins and a higher class never does; within one class a higher band always preempts and a lower band never does; equal bands require

$$ \mathrm{pending.score} - \mathrm{running.score} \ge \mathrm{preempt\_margin} $$

The margin (`preempt_margin = 0.5`) is hysteresis — score noise around a tie cannot oscillate the planner between missions. The planner consults `check_preemption` at the top of every step, never during a primitive call. The world keeps the current step's consequences, the plan records the hand-off, and the mission returns through `resubmit`. `max_preemptions` caps round trips before the mission fails.

A full pending table also rejects the re-entry (`ResubmitOutcome.TABLE_FULL`): the capacity check runs before any mutation, so the record keeps its `preempted_count`, `running` state, and `started_at`, and `decision_entry` finishes it `FAILED` with `"preempted: mission table full"` — the real cause, not the cap's message (the rejection itself still logs WARNING `mission_resubmit_rejected`). The rejected re-entry leaves no history entry — the log jumps from `running` straight to `failed`.

<a id="serial-execution-backpressure-and-history"></a>

**Serial execution, backpressure, and history:** Serial execution preserves ordering: `decision_entry` runs `wait_pending -> mark_running -> planner.run` in a single loop, so two orders never interleave primitive calls on one robot. The capacity bound applies to pending missions only, and a full table rejects rather than evicts waiting work.

The lifecycle history (`history()`) is bounded at 100 missions (least recently updated trimmed). It holds **one record per mission**: every lifecycle update overwrites that mission's state, timestamp, and detail, then moves the record to the newest position. The `/missions/stream` projection sends the complete bounded history, including each mission document's current revision, steps, and actions, plus the last 20 finished missions in the table. `records()` itself is session-unbounded: it grows with every admission for the lifetime of the process; only the history is trimmed.

Everything runs on one event loop with no locks. `submit`, `resubmit`, and the mutations in `wait_pending` contain no `await` between check and mutation, so each applies atomically within a loop turn and the synchronous readers never see a half-applied state. `wait_pending` is the clear-then-wait pattern over a single `asyncio.Event` raced against `stop`.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [EI core][doc:design.ei]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: core/ei/mission</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [Decision: from Mission meaning to primitive execution](decision.md)
  - [Memory and recall](memory.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.ei]: <../README.md>
[doc:design.ei.mission.missions:zh]: <../../../../docs_cn/core/ei/mission/missions.md>
[doc:project]: <../../../../README.md>
[doc:sdk.ei.library.missionqueue-missionstore]: <../../../api/sdk/ei/library.md#doc-sdk-ei-library-missionqueue-missionstore>
<!-- doc-links:end -->
