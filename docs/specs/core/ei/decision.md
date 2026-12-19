# Decision: from Mission meaning to primitive execution

[中文][doc:design.ei.mission.decision:zh] | [Context, inference and mission execution][doc:design.ei] > Decision: from Mission meaning to primitive execution

Decision turns an admitted `MissionRecord` into an editable semantic Plan, validated primitive barriers, and a durable `PlanRecord`. Models interpret goals and propose edits. Deterministic code parses, validates, schedules, records, and sends actions. An action reaches EOS through Decision, execution bookkeeping, and the link; its acknowledgement returns through perception as a `result` observation.

## Graph Mission Python execution

[Mission][doc:node.ei-mission.decision] correlates a terminal model result with the Environment turn by request, Run and revision. The coding prompt requests one final Markdown code block tagged `isos-python`. When it is the only fenced block and ends the reply, Mission sends its Python body to the sandbox and discards any preceding prose. Mission also accepts raw Python and a single `python` or `py` block that occupies the whole reply. Mixed prose with unmarked code and ambiguous block boundaries are rejected by Python validation. Each cell runs in a fresh CPython 3.10–3.14 process and namespace. The runtime provides the current context and the generated action constructors from the applied robot reference. Module-level statements run before optional `main()`. Calls to `display`, the lines written by `print` and a non-None return from `main()` yield ordered JSON-compatible outputs. Python definitions and variables last for one cell. The next turn receives the state and records published through Memory.

A cell can propose edits to the live goal, task list and pending steps. The process exposes these edits as data. Plan applies the ordered edit batch after a successful evaluation and sends goal replacements to Memory. EOS routes and credentials are owned outside Python. Action constructors return descriptions that Execute validates at dispatch.

The cell uses the active EI interpreter. Version-specific standard library modules, built-in or extension resource support, approved shared libraries and the system loader form the read-only runtime. When a binding exists, admission checks the interpreter path, version and recorded binary digests.

The cell worker uses a read-only minimal Python runtime with Bubblewrap, isolated namespaces and a seccomp filter on Linux x86-64 and aarch64. EI probes the sandbox before admitting the Mission graph. The worker has a 256 KiB encoded request budget, 64 KiB reply budget and 256 MiB address-space ceiling. Mission's configurable deadline defaults to five seconds. Timeout, sandbox failure and Python exceptions produce bounded diagnostics. When inference supplies no executable reply, the diagnostic uses the result status and any available error code, finish reason, or HTTP status. A failed cell's edits are discarded and previously captured outputs may be retained. Stop kills active cell work and fences its results.

[Plan lifecycle][doc:design.ei.mission.missions] · [Context assembly][doc:design.ei.cognition.context]

**Verification.** From the repository root, run `ei/.venv/bin/python -m pytest -q tests/ei/ei/test_mission_cutover.py tests/ei/ei/test_mission_journal.py tests/ei/ei/test_python_cell.py`. The tests exercise the final `isos-python` block after prose and reject ambiguous replies. The owner test starts with an empty goal, feeds a Python error back to the model, rejects an invalid command, correlates a valid EOS receipt and checks the compressed task record. The isolated MuJoCo run used a loopback model fixture and confirmed the simulator action, exact goal bytes, task archive and Stop for both owners.

**Live MuJoCo check.** Apply the saved `demo-mujoco` revision with the prompt you want to test, then Launch it with its configured model. In Workbench Chat, ask a question and confirm the speech reply. Request a single gripper move and compare EOS readings before and after it with `isos node echo eos/primary/pool/status/status snapshot --once`. Match the proposed Mission step to its Dispatcher receipt and verify the final position from the reading. Then request an ordered gripper sequence with a spoken report. Check that the steps follow the requested order and that Mission records completion after the speech receipt.

For a base displacement goal, record the starting position and heading before submitting the order. Check the frame field on every proposed step against the applied control reference. Use the final position and starting heading to measure displacement along the requested direction. A completed Dispatcher receipt establishes delivery. Use the measured displacement and Mission's task completion record to score the distance goal. If the simulator overshoots and the task continues to propose movement, stop the test. Finish with `isos deployment stop` and verify that both owners confirm Stop for the same Run.

## Reusable decision services

The remaining planner, proposer and reasoner details apply to direct EI library consumers. Their command grammar and budgets belong to that interface.

## Design and boundary

The subsystem preserves five invariants.

1. The Mission is the goal; the Plan is mutable working state. A model may add, edit, complete, retry, fail, or remove eligible semantic steps without changing the admitted Mission.
2. The fast controller is the only execution authority. It uses reasoning mode `none`, may emit at most one ready barrier per reply, and is the only model lane whose output can become an `ActionInvocation`.
3. The slow reasoner is advisory and semantic. It can replace future Plan structure through an atomic compare-and-swap, but cannot emit primitives or finish a Mission.
4. Acknowledgement is not physical proof. EOS acceptance records that a request was accepted. Required outcomes remain `verifying` until fresh evidence completes them.
5. Recorded history reflects work that crossed the execution boundary. Pending suggestions are disposable; accepted barriers are checkpointed before egress and settled results are checkpointed afterward.

```mermaid
flowchart LR
  ingress["Mission queue"] --> serial["Planner"]
  ingress --> coord["Coordinator"]
  context["Context"] --> serial
  controller["Controller"] --> serial
  reasoner["Reasoner"] -->|"semantic edits only"| serial
  serial --> execution["ActionExecutor"]
  coord --> execution
  execution --> link["Link / EOS"]
  link --> results["Result observations"]
  results --> context
  serial --> memory["Memory"]
```

The serial `DecisionPlanner` consumes context, recalled plans and observations, then writes `PlanRecord` to working and episodic memory. The fast controller and slow reasoner feed the planner. The optional coordinator shares `ActionExecutor` with the planner.

Decision does not own mission admission, perception retention, backend transport, or memory storage engines. It consumes their contracts through `MissionQueue`, `Admission`, `ContextBuilder`, `ActionExecutor`, `PrimitiveRegistry`, `DecisionModel`, and the memory-store interfaces.

## Data model

`core/mission/decision/decision.py` owns the supervised `decision_entry` loop, while `planner.py` orchestrates one Mission. Pure semantic edits, dependency admission and outcome aggregation live in `plan.py`; model-facing context and bounded result rendering live in `context.py`. `decision/__init__.py` explicitly exports the established entry points. These services are reused by owner/operator composition and remain in Core, separate from the unavailable graph planner declaration.

A `MissionRecord` supplies identity, order text, source/origin, priority, optional template identity, and lifecycle state. The planner never copies another pending Mission into the active Plan.

A `PlanStep` is a semantic sentence with a stable ID, `pending | running | verifying | done | failed` status, latest command text, optional reason and evidence, dependencies in `after`, and two constraints: `required` steps are protected from edit/removal, while `terminal` steps must succeed before `final` is legal.

A controller reply normalizes to `CommandReply`: zero or more `PlanEdit` values, an optional `ActionInvocation`, an optional `reason` request, an optional next reasoning effort, and either a selected Plan-step ID or a terminal answer. Parsing is all-or-nothing; malformed lines never create partial execution.

A `StepRecord` records one executed barrier: 1-based index, aggregate outcome, reason, token counts, parse retries, planning/execution duration, selected semantic step, applied edits, and one `ActionRecord` per primitive. A `PlanRecord` combines Mission metadata, the final semantic Plan, all settled barriers, annotations, result/error, outcome, revision, and schema version. It is the durable plans-as-memory artifact.

## Serial pipeline

1. **Select and mark a Mission:** The default entry selects the highest-priority pending Mission and marks it running. Only one serial Mission executes at a time.
2. **Restore durable state:** If preload and a resumable record are available, settled barriers and the semantic Plan are copied in. A restored `running` Plan step becomes `verifying`; its outcome is unknown and its commands must not be blindly replayed.
3. **Seed the Plan and recall:** A selected Mission template may provide protected initial steps. Recall queries reviewed reference plans first, then episodic plans, vector results when available, and relevant docs excerpts. With memory disabled or no matches, the section is absent and execution continues.
4. **Recognize the deterministic shortcut:** An untemplated, non-resumed order that is exactly one fully targeted primitive command is parsed and registry-preflighted. If valid, it becomes a checkpointed direct barrier without a controller call; otherwise it fails before egress. Natural language and compound work use the normal loop.
5. **Build one controller request:** Static prompt sections are the system message. A token-budgeted final user message contains the active Mission, Plan, recall, result ledger, perception, trigger, stale peer reference when present, and newest dynamic context. The controller is always called with reasoning effort `none`.
6. **Watch while inference runs:** The availability gate cancels a completion when the configured models become unavailable and retries after recovery. Scheduler or backend-health interrupts can cancel inference or cooldown.
7. **Fence stale output:** A controller/reasoner reply is discarded if Plan generation changed or action context changed during inference. Continuous `body` telemetry and decision-produced result records do not independently stale a reply; other relevant context does. A stale peer reply may appear once as bounded advisory text, never as executable input.
8. **Parse and validate atomically:** The command grammar, Plan-edit rules, dependency/readiness rules, required/terminal constraints, primitive registry, explicit target, argument shape, duplicate-success protection, and the single-call limit are checked before any action runs. Invalid replies return actionable feedback to the next fast request.
9. **Optionally start reasoning:** `reason <cause>` is the only route to the slow lane. The controller may request reasoning alone or request it while supplying safe current work. The reasoner receives the same semantic state and returns only a complete Plan-edit set.
10. **Checkpoint before egress:** The selected Plan step becomes `running`, its exact commands are attached, and working/live state is published before the execution call. A crash at this point therefore recovers an unknown barrier rather than silently replaying it.
11. **Execute the barrier:** Each barrier executes one primitive or skill for the configured robot. Primitive calls pass through `ActionExecutor`. Skill calls require an exact discovered version whose dependencies are all planner-visible, validate arguments and results against the advertised schemas, and use the same bounded step timeout (capped at EOS's one-hour maximum).
12. **Fold results back:** Each action produces an `ActionRecord`, activity update, and `kind="result"` observation. All success makes an ordinary step `done` and a required step `verifying`; any refusal/failure makes it `failed`; timeout is an aborted, unknown action outcome. A failed barrier invalidates buffered later barriers.
13. **Continue or finish:** The next controller request sees the settled ledger and fresh context. `final` is accepted only when required steps are settled, terminal steps succeeded, edits are legal, and the answer does not claim unsupported work. Explicitly failing the entire Plan produces Mission failure, not success. Optional final speech is itself a normal primitive invocation and can fail the Mission.
14. **Persist and settle:** Every exit publishes the final live Plan. With memory enabled, the planner writes episodic/index state and clears working state. The mission entry marks success, failure, suspension, or preemption in the Mission table.

## Controller command language

Plan edits must precede `reason`, `step`, or `final`. Blank lines and a surrounding code fence are tolerated; JSON is not accepted in this lane.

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

`final <supported outcome>` must be the only terminal command, although preceding legal Plan edits may accompany it. It cannot coexist with `reason`, `step`, or action lines. A `step <id>` must contain exactly one action. Primitive syntax is `name@robot/device key=value`; skill syntax is `skill name@version robot=alias key=value`. Skills require an exact version and explicit robot. A primitive target without a device is accepted only where the parser call permits it. Scalar booleans, nulls, integers, floats, comma lists, and the special list fields are normalized deterministically.

The parser rejects duplicate keys, malformed quoting, multiple terminal forms, edits after execution begins, and multiple calls in one step. Registry and execution validation then reject unknown/ambiguous primitives, invalid targets or argument shapes, and unauthorized operator-tier commands.

## Controller/reasoner concurrency

```mermaid
stateDiagram-v2
  direction LR
  [*] --> Execute
  Execute --> Planning: reason
  Planning --> Planning: independent barrier
  Planning --> Execute: commit
  Planning --> Execute: discard
  Execute --> Execute: settle or correct
  Execute --> Finished: valid final
  Execute --> Failed: policy failure
  Execute --> Aborted: shutdown or preemption
```

A controller `reason` reply starts planning while the controller can execute an independent current barrier. Committed edits and invalid, failed or stale reasoner replies all return to execution. Execution continues after a barrier settles or a reply is corrected. A terminal policy failure ends the mission.

The reasoner may use only its configured `low`, `medium`, or `high` mode supported by its distinct binding. Unsupported binding capabilities fail composition or the Mission rather than silently changing cognition policy.

## Invocation policy, budgets, and retries

Every call has a trigger: `mission_start`, `step`, `parse_retry`, or `fault_interrupt`; proposer calls use `proposal_event` and `proposal_idle`. A pending interrupt promotes the next planner trigger to `fault_interrupt`. Ordinary calls obey `min_call_interval_s`; an interrupt bypasses cooldown so urgent state is reconsidered promptly.

`mission_token_budget = 0` means unlimited. A positive budget covers controller and reasoner together. The policy reserves capacity before an in-flight call and replaces the reservation with reported prompt-plus-completion usage afterward. Exhaustion denies all triggers, including interrupts, and fails the Mission. Cancellation releases the reservation.

Successful but invalid controller replies increment a consecutive counter and are retried with validation feedback. A valid reply resets the counter. Reaching `max_invalid_replies` fails the Mission. Model transport failures are different: the same logical request retries indefinitely with exponential backoff from `model_retry_initial_s` through `model_retry_max_s`; shutdown and interrupts cancel the wait. Model unavailability pauses all cognition lanes and cancels active completions until recovery.

`max_steps = 0` means unlimited executed barriers; a positive limit counts new barriers after restored history and fails the Mission when reached. `step_timeout_s` bounds each execution/egress call. Timeout is not treated as proof of failure in the world: it records an unknown/aborted action and returns that uncertainty to planning.

## Preemption, cancellation, shutdown, and restart

Preemption is checked only at safe boundaries: before another model call or barrier, never by replaying or pretending to undo an in-flight physical action. A higher-priority winner aborts and records the current Plan with a scheduler annotation; `MissionQueue` decides whether the Mission may return to pending under its capacity and `max_preemptions`. Operator-origin Missions always outrank self-proposed Missions; same-class replacement uses the configured margin and aging score.

A scheduler or backend-health interrupt cancels stale inference, appends its source/detail to history and annotations, and re-enters through the fast lane. EI has no safety model sentinel or emergency latch.

Graceful shutdown cancels child model tasks, records an aborted Plan, and suspends eligible Mission state. With `mission_preload = true`, restart restores it. Settled barriers are never replayed. Skill execution identity and the latest watch sequence are checkpointed immediately after start and after every snapshot; restart uses `GetExecution` and resumes `WatchExecution` without calling `StartExecution` again. A missing EOS execution is recorded as unknown and its semantic step remains `verifying`. Any primitive step checkpointed as `running` likewise becomes `verifying`. With preload disabled, persisted non-terminal Mission history is cleared at fresh launch.

## Proposer flow

The proposer is an optional non-reasoning lane that turns perception into candidate Missions; it never executes actions. It wakes on new `hearing` or `detection`, and on an idle timer only when no Mission runs or waits. Bursts are debounced and coalesced. Repeated idle ticks without a non-body observation or Mission lifecycle change do not spend another call.

The response is one compact JSON object. Proposals are clamped for urgency/value, cost-estimated from recall, checked against pending self-origin capacity, deduplicated by Mission admission, and submitted with origin `self`. When templates are enabled, only an exact whitelisted template ID is accepted and its canonical Mission/Plan replaces model-authored wording. Unknown IDs are dropped. A request exactly satisfied by one advertised primitive may become an exact targeted command and use the deterministic direct path; compound intent remains natural language. Malformed, empty, noisy, duplicate, or unsupported perceptions may yield no proposal. Model errors degrade to the next event/idle opportunity; they do not block operator Missions.

## Conditions and outcomes

**Empty or missing data.** Missing recall or ready steps is a valid wait state. An empty model reply, empty barrier, or empty final answer is invalid.

**Malformed or oversized data.** Strict Pydantic/TOML/command parsing rejects malformed shapes. Dynamic prompt sections are priority-ordered and token-budgeted; required sections remain authoritative. Provider truncation commonly becomes an invalid reply and follows correction limits.

**Duplicate data.** Duplicate command keys, Plan no-op edits, repeated successful primitive/target/arguments, and duplicate Mission proposals are rejected or suppressed at their owning boundary. Repeated streaming frames update one exchange rather than incrementing request totals.

**Stale or partial data.** Changed Plan/context fences model output; failed barriers discard dependent buffered work; partial command parses execute nothing. Continuous body telemetry is intentionally non-invalidating, but execution and registry checks still run at egress.

**Unavailable or degraded dependencies.** Missing optional memory removes recall/persistence only; absent vector indexing falls back to keyword recall; model loss pauses cognition until retry.

**Cancellation.** Shutdown, availability loss, interrupt, and winning reasoner commits cancel or fence child work and drain tasks. Cancellation before egress creates no action record; cancellation after the pre-egress checkpoint recovers as unknown/verifying.

**Terminal behavior.** Success requires a valid final answer. Validation exhaustion, token or step bounds, explicit all-plan failure, or final-speech failure ends the Mission as failed. Shutdown and scheduler preemption abort/suspend rather than falsely succeeding.

## Configuration and observability

The `ei.toml` reader supplies these defaults to callers that compose the decision services explicitly. Managed graph nodes resolve their own settings from the applied graph. Zero disables the mission step limit, model token budget, or ordinary call cooldown for their respective fields.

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

`ModelIOStore` retains the latest exchange globally and per agent plus the latest primitive activity per agent. Streaming updates bump its version but one `(agent_id, mission_id, exchange_id)` counts once. Agent status is `thinking`, `working`, `error`, or `idle`. This is an observational projection, not durable execution state.

<!-- doc-links:start -->
[doc:design.ei]: <../ei.md>
[doc:design.ei.cognition.context]: <context.md>
[doc:design.ei.mission.decision:zh]: <../../../../docs_cn/specs/core/ei/decision_cn.md>
[doc:design.ei.mission.missions]: <mission-queue.md>
[doc:node.ei-mission.decision]: <../../node/ei/mission/decision.md>
<!-- doc-links:end -->
