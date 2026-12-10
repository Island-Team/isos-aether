# Mission scheduling and lifecycle

Mission schedules admitted work and tracks its lifecycle. The queue orders pending work, the decision loop selects one Mission at a time, and work sessions retain goal, Plan and Turn state.

**Runtime scope:** This page describes reusable domain mechanisms. The current graph owner and its explicit node composition are described in [runtime supervision][doc:design.ei.runtime.runtime]; the retired standalone Agent no longer starts these services automatically.

[中文][doc:design.ei.mission.missions:zh]

<a id="contents"></a>

[Architecture](mission-queue.md#architecture) · [SDK][doc:sdk.ei.library.missionqueue-missionstore] · [Design](mission-queue.md#design) · [Testing][doc:contributing.verify-the-changed-boundary]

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

**Named Mission templates.** Template steps carry stable IDs, semantic outcomes, `required`, `after`, and `terminal` metadata. Required steps cannot be edited or removed by planner commands. A pending non-terminal step is ready only after all dependencies are `DONE`; a terminal cleanup step may run after dependencies settle as either `DONE` or `FAILED`. Successful primitive execution moves a required step to `VERIFYING`; only an explicit later `plan complete` with non-empty evidence makes it `DONE`, while `plan retry` returns it to `PENDING` and `plan fail` records a blocker. Finalization requires every required step to be `DONE` or `FAILED` and every terminal step to be `DONE`.

<a id="mission-state-in-agent-prompts"></a>

**Mission state in agent prompts.** The mission table has two projections. `bridge/operator` publishes the full structured table to the TUI and northbound `/missions/stream`; model lanes receive a compact deterministic `MISSION_TABLE` with the running Mission first and pending Missions in scheduler order. Each line explicitly names `role`, short ID, lifecycle `state`, origin, band, queue position, and quoted order. The active planner additionally receives its authoritative `MISSION role=active` line, `CURRENT_STEP`, and one `STEP` line per semantic outcome. Step lines use literal runtime state plus a derived role: `current`, `ready`, `future`, `verify`, or `settled`; primitive outcomes include the robot/device target. The shared table is rebuilt on every mission mutation, so admission, start, completion, and failure are visible without waiting for perception. The planner remains serial: the table is awareness, not a second execution channel, and only the active Mission may issue actions.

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

**Document.** `MissionDocument` — `mission_id`, `order`, dynamic `priority`, typed `priority_band`, `revision` (starts at 1, must increment), `state` (`MissionState`), `result`/`reason`, and the ordered `steps`. A model validator enforces unique, ascending step indexes. Its `completeness` uses settled semantic Plan steps when a nonempty Plan is present; otherwise it uses settled document actions (`DONE` or `FAILED`). An empty document is 0.0.

**Plan.** `MissionPlan` — `plan_id`, title, revision, plan state, results/reason, ordered `steps`, and recursive `subplans`. The planner synchronizes its live `PlanRecord` into this graph after every barrier and at termination.

**Step.** `MissionStep` — `index` (>= 1), stable optional `id`, `state` (`StepState`: `pending -> executing -> verifying -> done | failed`), `required`, `after`, `terminal`, `evidence`, `result`/`reason`, and an `actions` list. The validator enforces the one-robot-per-step invariant (a `robot_id` may appear only once within a step), unique action indexes, and actions ordered by index.

**Action.** `MissionAction` — `index` (>= 1), an explicit `robot_id` (non-blank; never inferred from the action name), `action`, `arguments`, `intent`, `state` (`ActionState`: `pending`, `executing`, `done`, or `failed`), `result`, `reason`.

**Revision.** `MissionRevision` — `revision`, `accepted_at` (UTC), and the accepted `document` snapshot; the table keeps one per accepted edit, oldest first.

**Edit admission.** `validate_edit(current, proposed)` — the edit contract, raising `ValueError` on violation: the `mission_id` cannot change, the `revision` must increment by exactly one, and any step that has left `PENDING` must remain unchanged. Required Plan steps remain unchanged even while pending, so generic document revision cannot bypass template protection; ordinary pending work remains editable.

<a id="the-39-priority-score"></a>

**The §3.9 priority score.** `score_mission` (pure, injected clock, no I/O) computes a weighted additive score per mission:

$$ \mathrm{score} = w_{\text{urgency}}\cdot\mathrm{urgency} + w_{\text{value}}\cdot\mathrm{value} - w_{\text{cost}}\cdot\mathrm{est\_cost} + w_{\text{age}}\cdot\min\!\Big(\tfrac{\mathrm{age}}{\tau_{\text{age}}},\ 1\Big) $$

<a id="origin-is-a-class-not-a-term"></a>

**Origin is a class, not a term.** `class_rank("operator") = 0`, `class_rank("self") = 1`; `band_rank(low, normal, high, urgent) = (0, 1, 2, 3)`. The pending table orders by the ascending key (smaller taken first):

$$ \mathrm{key}(r) = \big(\mathrm{class\_rank}(r),\ -\mathrm{band\_rank}(r),\ -\mathrm{score}(r,\mathrm{now}),\ \mathrm{submitted\_at}(r)\big) $$

`MissionPriority.order_key` returns exactly this 4-tuple (the `submitted_at` component resolves same-band, same-score ties deterministically). Because class ranks first, **no band or score a self-proposed mission can reach crosses the class boundary**. Within one class, a higher band always wins; dynamic score and age only order work within the same band.

<a id="scores-recompute-at-selection-time"></a>

**Scores recompute at selection time.** Every selection (`best_pending`, `wait_pending`'s `_pop_best`) re-sorts the pending table, and the sort recomputes each score with the current clock — the age term grows while a mission waits — then writes it back to `record.priority`. `check_preemption` does the same on both sides: it builds fresh `MissionPriority` entries for the running record and the refreshed head (`_entry`), so the yield decision never compares stale scores. Two consequences. The score a client sees in a `/missions/stream` frame is the value as of the last table sort, which may trail the true selection order by one mutation. And the age a mission banks while waiting counts at the next comparison — against a stream of fresh, slightly better-scoring arrivals each starting at age zero, a waiting mission's score keeps rising until the `w_age` term saturates, which is a bounded aging aid, and the banked age also counts toward `preempt_margin` against a later-started running mission. This does not guarantee freedom from starvation across origin classes or priority bands, or after the age term saturates.

<a id="preemption-at-step-boundaries"></a>

**Preemption at step boundaries.** `should_preempt(running, pending)` is lexicographic before score hysteresis: a lower origin class always wins and a higher class never does; within one class a higher band always preempts and a lower band never does; equal bands require

$$ \mathrm{pending.score} - \mathrm{running.score} \ge \mathrm{preempt\_margin} $$

The margin (`preempt_margin = 0.5`) is hysteresis — score noise around a tie cannot oscillate the planner between missions. The planner consults `check_preemption` at the top of every step, never during a primitive call. The world keeps the current step's consequences, the plan records the hand-off, and the mission returns through `resubmit`. `max_preemptions` caps round trips before the mission fails.

A full pending table also rejects the re-entry (`ResubmitOutcome.TABLE_FULL`): the capacity check runs before any mutation, so the record keeps its `preempted_count`, `running` state, and `started_at`, and `decision_entry` finishes it `FAILED` with `"preempted: mission table full"` — the real cause, not the cap's message (the rejection itself still logs WARNING `mission_resubmit_rejected`). The rejected re-entry leaves no history entry — the log jumps from `running` straight to `failed`.

<a id="serial-execution-backpressure-and-history"></a>

**Serial execution, backpressure, and history.** Serial execution preserves ordering: `decision_entry` runs `wait_pending -> mark_running -> planner.run` in a single loop, so two orders never interleave primitive calls on one robot. The capacity bound applies to pending missions only, and a full table rejects rather than evicts waiting work.

The lifecycle history (`history()`) is bounded at 100 missions (least recently updated trimmed). It holds **one record per mission**: every lifecycle update overwrites that mission's state, timestamp, and detail, then moves the record to the newest position. The `/missions/stream` projection sends the complete bounded history, including each mission document's current revision, steps, and actions, plus the last 20 finished missions in the table. `records()` itself is session-unbounded: it grows with every admission for the lifetime of the process; only the history is trimmed.

Everything runs on one event loop with no locks. `submit`, `resubmit`, and the mutations in `wait_pending` contain no `await` between check and mutation, so each applies atomically within a loop turn and the synchronous readers never see a half-applied state. `wait_pending` is the clear-then-wait pattern over a single `asyncio.Event` raced against `stop`.

<a id="mission-working-session"></a>

**Mission working session.** `MissionSession` is a process-local working-memory lifecycle separate from the legacy planner `MissionRecord`. It owns the current goal generation, turn identity, opaque Plan snapshots, and bounded Plan and Turn histories. It does not invoke a model, parse a hardware command, submit to Bridge or EOS, or replace the existing DecisionPlanner.

**Working lifecycle and identity.** A session starts `pending`; `begin()` enters `running`, `wait()` preserves an open turn while entering `waiting`, and `resume()` returns to `running`. `completed`, `failed`, and `stopped` are terminal. `uncertain` blocks automatic progress until an explicit Stop. A session consumes the current IsOS `run_id`; it does not create a Run identity. Goal generations increase monotonically, and each turn receives a deterministic `request_id`, monotonic `turn_index`, and the current `goal_generation`. A goal replacement requires the previous turn to be settled.

**Plan and Turn history.** `record_plan()` stores the model's raw Plan as an opaque payload with an exact UTF-8 byte count and SHA-256. Repeating the same Plan for the same turn is idempotent; a different Plan for that turn is rejected. Plan history retains at most 64 revisions and 256 KiB in total. `settle_turn()` records a bounded execution outcome, Bridge status, Plan revision, and unique action, receipt, and observation references. Turn history retains at most 64 records and 64 KiB, while both histories expose omission counts for trimmed entries.

**Completion and continuity.** `completed` means that the Mission protocol reached a valid terminal phase; it does not prove physical success. The current `complete()` entry always leaves `verified_success` false. The process-local [verified completion gate](#verified-completion) owns that flag. The default graph and serial `DecisionPlanner` do not use this session for automatic iteration, Bridge exchange, or EOS execution.

**Verification.** `ei/tests/ei/test_missions.py` covers lifecycle transitions, deterministic identities, stale and conflicting turns, Plan idempotency and conflicts, byte bounds, history trimming, and terminal behavior. These are domain tests; they do not qualify a real model, Bridge, or EOS boundary.

<a id="mission-working-todo"></a>

**Working Todo projection.** `replace_todos()` installs a caller-supplied semantic Todo projection for the current Plan revision. Mission stores the raw Plan as opaque text and does not derive Todo items from it. Draft IDs must be unique, every dependency must exist, and self-dependencies or cycles are rejected. A new projection may contain at most 128 current items; the superseded-item history retains at most 256. Reinstalling the same projection for the same Plan revision is idempotent, while a different projection or a projection for another revision is rejected.

**Todo lifecycle.** Items use `pending`, `blocked`, `ready`, `executing`, `waiting_receipt`, `verifying`, `done`, `failed`, or `superseded`. Dependencies become `ready` only after every prerequisite is `done`; a failed prerequisite keeps its dependants blocked with `dependency_failed`. At most one Todo may be active, and completing an item requires the explicit `verifying` step. A required item must be `done` before the Mission can complete. An active Todo blocks recording a new Plan and replacing the goal. Recording a new Plan or replacing the goal archives the previous Todo set; unfinished items become `superseded`, while `done` and `failed` outcomes remain recorded. A new Plan therefore starts without a stale Todo projection and waits for the caller to install the next projection.

**Attention projection.** During `running`, the single Focus prefers the active Todo, then a required ready Todo, then the first ordinary ready Todo, then blocked work, then the no-ready-work state. Other Mission phases report lifecycle-specific reasons without focusing work. The view publishes deterministic Ready and Blocked ID lists, recent generation-local event IDs, fresh observation references, omission counts, and a monotonic revision. Attention is a process-local derived cache, is omitted from serialized session state, and does not grant execution permission.

**Mission-session working events.** `working_memory` on `MissionSession` is a bounded list of task-relevant events retained for the current Mission, at most 64 events, 32,768 UTF-8 bytes, and five minutes. It is independent of the protected memory service under `ei/core/mission/memory/`; it does not persist, replace Plan/Turn history, or yet feed a next-turn Context consumer.

**Lifecycle coupling.** Plan changes, goal replacement, Todo transitions, and Mission terminal transitions invalidate Attention. When the caller supplies `now`, these changes also append bounded working-event records. Mission completion remains a protocol outcome rather than physical success.

<a id="mission-turn-budget"></a>

**Turn budget.** `MissionSession` accepts `max_turns` with a default of 64 and exposes the remaining budget. Opening a Turn after the budget is exhausted transitions the Mission to `failed` and raises the stable `mission_turn_budget_exhausted` domain error. It never opens an additional Turn or replays work.

<a id="mission-turn-result"></a>

**Normalized Turn result.** `MissionTurnResult` is a Mission-owned result value, separate from Bridge `ExecutionResult`. It binds `run_id`, Mission identity, goal generation, Turn/request identity, exact Plan revision and SHA-256, optional active Todo ID, outcome, Bridge status, action/receipt/observation references, reason, and an aware `recorded_at`. Unknown fields, duplicate references, malformed identities, and cross-Mission or cross-Run values reject.

**Atomic result application.** `apply_turn_result()` requires the current active Turn and current opaque Plan. A result that names a Todo must bind the one active Todo and its current Plan revision. Completed results move that Todo to `verifying`; rejected or failed results fail it; uncertain or stopped results abort the active Todo and inhibit automatic progress. The normalized result and Turn record update atomically. Replaying an identical result is idempotent, a conflicting replay rejects, and late or stale results cannot settle another Turn.

<a id="mission-context-view"></a>

**MissionContextView.** `build_mission_context()` returns a deterministic `MissionContextView`, not a Prompt. It contains the Run and Mission identities, goal generation and text, Turn budget, phase and bounded reason, Attention, focused Todo, required/ready/blocked Todo IDs, the latest retained Plan identity and bounded preview, recent Turns, recent event IDs, and omission counts.

**Context budgets.** The context has a fixed field order and explicit total, Plan, reason, Todo, recent-Turn, reference and recent-event limits. The default total is 16,384 UTF-8 bytes. Trimming deterministically removes lower-priority Plan preview, recent Turns, recent events, blocked IDs, ready IDs, required IDs, then focus details while retaining identity, goal, safety phase and status reason. If the minimum safety context cannot fit, construction rejects instead of silently truncating required state. The value contains no image body, Prompt, secret, hardware payload or full transcript.

**Derived local state.** Attention and MissionContextView are process-local derived caches. They are omitted from serialized MissionSession state and cannot be injected by an incoming snapshot. Context revision increases when bounded content changes. No Cognition Context, graph node, Bridge or EOS consumer is connected in Task 5.

<a id="mission-adapter-ports"></a>

**Mission adapter ports.** `core/mission/ports.py` defines two asynchronous substitution seams. `MissionPlanDispatchPort.dispatch_plan(run_id, plan)` receives the external Run identity plus one complete `MissionPlanEnvelope`, which already carries the Mission, goal generation, Turn, request, Plan revision, exact UTF-8 size, SHA-256 and opaque Plan text. Repeating the same dispatch is a no-op; changing the Run or Plan under the same Turn identity rejects.

`MissionExecutionResultPort.receive(result)` accepts only the Mission-owned `MissionTurnResult`, not Bridge `ExecutionResult`. The result adapter must preserve the Run, Mission, generation, Turn, request, Plan revision/hash, optional Todo and action, receipt and observation references. `MissionSession.apply_turn_result()` remains the authority for association, duplicate and late-result checks: only one result can settle the active Turn, an identical replay is idempotent, and a conflicting or stale result cannot replace a retained settlement. The in-process fakes in the same module exercise the dispatch and result seams without importing Bridge.

**Adapter ownership.** Semantic interpretation of the opaque Plan, destination selection, parameter validation and EOS submission belong to a concrete Node/System adapter, not Mission Core and not the generic Bridge transport. Hardware payloads contain no target or authorization fields; the selected graph port and owner admission context supply those boundaries. Mission Core therefore carries identities and opaque bytes only. A separate `MissionEvidencePort` is not present because `MissionTurnResult.observation_refs` already identifies observations; the execution gates below consume those references.

<a id="mission-execution-gates"></a>

**Execution gates.** `core/mission/gates.py` owns `evaluate_frame_gate()` and `evaluate_next_turn_gate()`. Both are pure over Mission state and return a frozen `MissionGateDecision` containing `allowed`, a stable `MissionGateReasonCode`, an optional suggested phase and bounded diagnostic detail. They do not mutate Session, Attention, Plan, Todo or Turn history. `MissionGateFence` supplies bounded unsettled action IDs from the caller when Mission cannot infer lower-layer operation state itself.

The Frame Gate requires `running`, the exact active Turn, contiguous settled Turn history, the current retained Plan identity, matching active Todo Plan/Focus, a clean action fence and a valid Turn budget. The Next-turn Gate requires the previous Turn to be settled and retained, rejects rejected, failed, uncertain and stopped outcomes, requires an action-bearing completed result to carry observation references, and checks the remaining Turn budget. Owning adapters must execute any suggested phase transition; a Gate result is not execution authority.

**Terminal coordination.** `coordinate_terminal_status()` maps Mission-owned downstream statuses without importing Bridge or EOS. Succeeded or completed receipt statuses settle one Turn as `completed`; rejected and failed remain explicit; timed-out, unknown and `stop_uncertain` map to `uncertain`. A cancelled or stopped status maps to `stopped` only with explicit Stop confirmation; otherwise it remains failed or uncertain.

<a id="verified-completion"></a>

**Verified completion.** Ordinary `complete()` still completes only the protocol and leaves `verified_success` false. `MissionCompletionEvidence` binds the current Run, Mission, goal generation, last settled Turn, Plan revision/hash and every required Todo to retained observation references. `apply_verified_completion()` first runs the side-effect-free completion gate, then completes the Mission and sets `verified_success` only when every reference and required Todo matches. Snapshot injection of a true flag still rejects; verified success is a controlled process-local result, not durable recovery evidence.

<a id="mission-validation-matrix"></a>

**Task 8 validation matrix.** `ei/tests/ei/test_mission_validation.py` adds deterministic seeded operation sequences without a new test dependency. Fixed seeds replay lifecycle, Plan, Todo, Working Memory, result and Gate operations; after every accepted operation the suite checks identity, histories, active-work count, capacity, TTL, Context partitions and terminal invariants. Rejected operations must leave serialized Session state unchanged.

The matrix combines Plan, Turn, Todo, Working Memory and Context near their joint bounds; exercises twelve consecutive goal generations; injects duplicate, conflicting, stale, cross-Mission and cross-Run results; rejects forged Attention, Context and `verified_success` snapshots; verifies terminal and exhausted-budget writes fail closed; and runs bounded soak cycles using injected time. Mission Core seam files are also checked for concrete Bridge, System and Node imports. Real hardware, physical Stop latency, Bridge/EOS end-to-end behavior, model quality and durable restart recovery remain outside Task 8.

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
  - [Memory and recall](memory.md)
  - [Python node discovery and local routing](node-host.md)
  - [EI node authoring and discovery](node-sdk.md)
  - [EI Agent runtime supervision and recovery](supervision.md)
  - [EI worker and hosting interfaces](worker.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.ei.mission.missions:zh]: <../../../../docs_cn/specs/core/ei/mission-queue_cn.md>
[doc:design.ei.runtime.runtime]: <supervision.md>
[doc:sdk.ei.library.missionqueue-missionstore]: <library.md#doc-sdk-ei-library-missionqueue-missionstore>
<!-- doc-links:end -->
