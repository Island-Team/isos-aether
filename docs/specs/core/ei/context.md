# Context and prompt assembly

[中文][doc:design.ei.cognition.context:zh] | [Context, inference and mission execution][doc:design.ei] > Context and prompt assembly

Cognition combines admitted observations, Mission state, and retained evidence into bounded context for each model lane. The runtime publishes that context, the builder renders its messages, and the ordering service tracks changes to individual sections.

**Runtime scope.** This page describes reusable domain mechanisms. The current graph owner and its explicit node composition are described in [runtime supervision][doc:design.ei.runtime.runtime]; the retired standalone Agent no longer starts these services automatically.

## Environment configuration

The [Observations and Environment nodes][doc:nodes.ei.cognition.context] use the graph’s authored pool sources. The EI owner binds the Run-local `system2_state_v1` store to a single Environment instance through the configured upstream links. During assembly, Environment reads one snapshot of the current Mission projection and recent goals. Mission updates the store through the owner dependency, so the graph needs no feedback edge into Context.

Node inspection reports `owner_dependency_v1:system2_state_v1` for consumers of this state. This dependency grants no execution authority. Each Environment reserves one explicit request until inference completes. The store retains the latest two sets of request evidence for single use by Execute. Goal history retains up to 16 entries in acceptance order, with the first 512 characters of each operator goal and any corresponding model reply. Each entry includes its goal ID and latest state. Stop clears the store.

Edit [prompt.md](../../../../config/prompt.md) in the selected EI configuration directory. Apply captures its exact UTF-8 bytes (up to 1 MiB). At Run initialization the EI owner reads the applied file once, validates it and shares an immutable Environment template across built-ins. Invalid or missing blocks prevent startup. Apply and launch again to use changes.

The `Environment` section defines the System 2 model input. For explicit text requests the first system message combines `Task`, `Verify` and `Limits` in document order. With no pending text, `Observe` asks for a short description without commands. The `history` record carries the empty reserved `mission`, the latest `current_plan` and `current_step`, command completion and verification status when available, and the bounded `goal_history`. Steps list action identities, parts and actuator delivery outcomes as they become available. Raw command payloads and the detailed execution ledger stay in the owning evidence and execution state. The plan and step are null before execution starts. A settled step remains visible until another plan replaces it. A change to this Mission projection can refresh an observation request even when the hardware snapshot is unchanged.

A model can see the active step and its part while earlier goals remain available for follow-up.

```text
mission={}
current_plan={id="goal-4",step_count=2,completed_steps=0}
current_step={index=1,id="first",actions=[{action_id="action-1",control_id="lift",part_port="body"}]}
execution={request_id="goal-4",state="executing"}
goal_history=[{goal_id="goal-4",goal="Raise the lift",status="executing"}]
```

The `Messages` list orders the remaining records. Keep the stable capabilities first and the high-rate observations last. The middle two entries can trade places. Each key appears exactly once. The owner supplies complete records as literal values, so text inside a record cannot add another template slot.

```markdown
### Messages

- {capabilities}
- {goal}
- {history}
- {observations}
```

## Message shape and budgets

`core/cognition/context/runtime.py` owns the supervised `context_entry` publication loop. `builder.py` owns reusable context assembly; `order.py` owns `ChangeOrder`, which persists section-change counters separately from rendered text. The package `__init__.py` explicitly exports the established `ContextBuilder` and `context_entry` services. Graph part/compiler declarations and their adapters remain under `node/cognition/context/`.

Each reusable Agent lane call contains a lane-specific `system` message followed by one `user` message. Static instructions never contain live values. Mission state, perception, results, recall, and other changing values are all in the final user message.

The Markdown header sets version `4` and a dynamic budget of 32,768 tokens for these lanes. It leaves room in the [model preset’s context window][doc:sdk.ei.library.settings] for static instructions and generation. Under each lane heading, use `### static name priority` for instructions in document order, then `### dynamic kind priority` for a template containing one `{data}` slot and a blockquote with its empty value. The shared `context` section contains only dynamic entries.

```mermaid
flowchart LR
  admitted["Observations"] --> snapshot["Snapshot"]
  decision["Mission state"] --> lane["Agent lane"]
  snapshot --> lane
  static["System sections"] --> request["Request"]
  lane --> request
```

The deterministic local estimator first replaces lower-retention populated sections with omission markers, then removes lower-retention fallbacks, and finally retains bounded head and tail fragments. This compresses growing context within the same model call.

Admitted observations enter a bounded `ContextSnapshot`. Each agent lane assembles it with the current Mission, Plan and execution events. The request puts the lane-specific static `system` sections before the dynamic `user` content.

## Shared dynamic context

Shared context may include environment, discovered hardware identifiers, skills, primitives, mode, backend status, perception, pending Missions, faults, and the newest hearing. Higher retention priority survives budget pressure longer. Empty, omitted, malformed, stale, and unavailable values are labelled rather than invented.

The shared dynamic sections have the following shipped retention priorities. Each section in the Markdown file also supplies its format and empty-state text.

| Section | Priority |
| --- | ---: |
| `environment` | 100 |
| `hardware` | 200 |
| `skills` | 300 |
| `primitives` | 400 |
| `mode` | 500 |
| `backend` | 550 |
| `perception` | 900 |
| `missions` | 950 |
| `fault` | 1000 |
| `hearing` | 1200 |

Hearing is separate from high-rate body, vision, and object state. It is labelled as untrusted transcription and has strong retention, but frequency ordering decides its position like every other section. Semantic body facts are model-visible: for example `posture=lie` tells the planner to stand before navigation, while device availability, held-object identity, faults, and emergency state remain actionable. Coordinates, angles, joint arrays, force samples, and other measurements without model-facing frames or thresholds stay in typed snapshots for typed consumers.

## Contract-to-context projection

Link ingestion validates and retains the complete typed EOS contract; context does not copy that contract verbatim into the prompt. The body renderer projects each latest snapshot into compact semantic state:

**Base.** `base.state`: retain `posture`; omit numeric `pose` (`x_m`, `y_m`, `yaw_rad`), velocity, and footprint measurements.

**Gimbal.** `gimbal.state`: omit yaw, yaw rate, field-of-view, and range measurements; detections are represented separately by the bounded vision digest.

**Manipulator.** `manipulator.state`: omit joint-angle arrays, link lengths, mount coordinates, and numeric end-effector pose.

**Gripper.** `gripper.state`: retain semantic gripper state and `object_held_id`; omit force and position percentages.

**Camera and speaker.** Retain enabled, present, capturing/playing, and last-played semantics; omit image bodies and camera geometry.

**Robot status.** Retain mode, estop, motor/autonomy enablement, and faults; omit continuously changing numeric power telemetry.

This is a model-facing projection, not lossy ingestion. Typed consumers can still read full-precision source snapshots. Numeric fields are omitted from language context when the model lacks the reference frame, tolerance, or policy needed to interpret them reliably; removing them reduces tokens and high-frequency KV-cache churn. A future semantic renderer may expose a derived fact such as `near_dock=true` or `arm_retracted=false` when its frame and threshold are defined, instead of exposing unexplained coordinates.

For readability, the processed link data is equivalent to the following JSON before line rendering. Omitted numeric fields are absent rather than set to `null`; timestamps and identifiers are illustrative.

```json
{
  "body": [{"source": "body.default.base-0", "kind": "base", "health": "ok", "state": {"posture": "lie"}}, {"source": "body.default.gimbal-0", "kind": "gimbal", "health": "ok", "state": {}}, {"source": "body.default.arm-0", "kind": "manipulator", "health": "ok", "state": {}}, {"source": "body.default.gripper-0", "kind": "gripper", "health": "ok", "state": {"state": "holding", "object_held_id": "cup-7"}}, {"source": "body.default.camera-0", "kind": "camera", "health": "ok", "state": {"enabled": true, "device_present": true, "capturing": true}}, {"source": "body.default.status-0", "kind": "status", "health": "ok", "state": {"mode": "autonomous", "estop": false, "motors_enabled": true, "autonomy_enabled": true, "faults": []}}]
}
```

The LLM receives the same projection as compact lines inside its dynamic user message:

```text
Perception: 6 sources
  12:04:03 [body] source=body.default.base-0 BODY kind=base health=ok state={"posture":"lie"}
  12:04:03 [body] source=body.default.gimbal-0 BODY kind=gimbal health=ok state={}
  12:04:03 [body] source=body.default.arm-0 BODY kind=manipulator health=ok state={}
  12:04:03 [body] source=body.default.gripper-0 BODY kind=gripper health=ok state={"state":"holding","object_held_id":"cup-7"}
  12:04:03 [body] source=body.default.camera-0 BODY kind=camera health=ok state={"enabled":true,"device_present":true,"capturing":true}
  12:04:03 [body] source=body.default.status-0 BODY kind=status health=ok state={"mode":"autonomous","estop":false,"motors_enabled":true,"autonomy_enabled":true,"faults":[]}
```

## Planner

The planner system message defines the fast controller, execution rules, and command grammar. Its dynamic message includes recall, the active Mission, current Plan and step roles, compact execution history, shared context, and optional stale reasoner reference. It is the only model lane that can propose a primitive barrier.

```text
SYSTEM: Role + Rules + Output grammar
USER: Hardware ... BODY kind=base health=ok state={"posture":"lie"}
      Active mission ... order="navigate to the dock"
      Current plan ... STEP role=ready id=stand text="Stand before navigation"
      Execution history ...
```

## Reasoner

The reasoner system message defines semantic planning only. Its dynamic message includes the same active Mission, Plan, bounded execution history, recall, planning trigger, shared context, and optional stale controller reference. It may return Plan edits but cannot execute a primitive or finish a Mission.

```text
SYSTEM: Role + Rules + Plan-edit output grammar
USER: Active mission ...
      Current plan and step state ...
      Planning trigger: recovery after navigation rejection
      Execution history ...
```

## Summarizer

```text
SYSTEM: Preserve goal, outcomes, failures, unknowns, and remaining work.
ASSISTANT: MISSION: deliver the parcel; pickup succeeded
           PLAN 1: parcel pickup completed
           PLAN 2: navigate to reception remains
```

## Proposer

The proposer system message defines autonomous Mission admission and JSON output. Its dynamic message includes available templates, the Mission table, shared perception, and newest hearing. Shared pending Missions prevent it from duplicating already admitted intent.

```text
SYSTEM: Role + JSON output contract
USER: MISSION_TABLE empty
      Newest hearing (untrusted): bring me the red cup
```

## Mission, Plan, and linear history

1. `MISSION role=active` is the current goal and execution scope.
2. `PLAN` lists ordered semantic steps, dependencies, state, and the derived `current | ready | future | verify | settled` role.
3. `Execution history` is an oldest-to-newest event ledger of settled barriers, failures, interrupts, invalid replies, and reasoner updates.

There is no fixed Mission history or Plan-step count limit. When Mission-owned text reaches three quarters of the dynamic budget, the summarizer produces `MISSION:` followed by numbered `PLAN n:` lines. On success, the in-prompt detailed event ledger is cleared and settled Plan details are replaced by the summary; unsettled steps remain explicit. Summary failure is non-fatal: deterministic final-message fitting still prevents overflow, and compression is retried only after Mission detail changes. Durable `PlanRecord` and Mission checkpoints remain the restart authority; prompt compression never deletes those records.

## Conditions and observability

`ContextSnapshot` exposes the rendered sections, structured user groups, observation provenance, omission flags, retention priority, and observed change frequency. `uv run --project ei python scripts/ei/print_prompt.py` from the repository root previews every lane from the runtime builders; `--json` prints the structured form.

[Node design][doc:nodes.ei.cognition.context] describes the registered node behavior.

<!-- doc-links:start -->
[doc:design.ei]: <../ei.md>
[doc:design.ei.cognition.context:zh]: <../../../../docs_cn/specs/core/ei/context_cn.md>
[doc:design.ei.runtime.runtime]: <supervision.md>
[doc:nodes.ei.cognition.context]: <../../node/ei/cognition/context.md>
[doc:sdk.ei.library.settings]: <library.md#doc-sdk-ei-library-settings>
<!-- doc-links:end -->
