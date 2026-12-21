# Context and prompt assembly

[中文][doc:design.ei.cognition.context:zh] | [Context, inference and mission execution][doc:design.ei] > Context and prompt assembly

Cognition combines admitted observations, Mission state, and retained evidence into bounded context for each model lane. The runtime publishes that context, the builder renders its messages, and the ordering service tracks changes to individual sections.

## Environment configuration

The [Observations and Environment nodes][doc:nodes.ei.cognition.context] read the graph's selected EOS pools. Environment combines current admitted observations with feedback from the queued `memory` input. Each Mission turn requires usable evidence, and ordinary follow-ups wait for a new resume identity. A matching Skill reply can also resume the current order within the skill round limit. Operator messages are queued in arrival order. In the MuJoCo demo, an operator order starts the turn. Follow-up turns continue while Plan identifies the current task as belonging to that order. Once that work settles, Environment waits for another operator order.

Environment's `current` output carries the selected context used for that turn, including an optional image reference. The graph sends these records directly to [Memory][doc:node.ei-mission.memory]. Image bytes go to the selected model through the image link. The context boundary records neither raw frames nor an archive of all pool samples.

Apply captures the exact bytes of [prompt.md](../../../../config/prompt.md) (up to 1 MiB). At Run initialization the EI owner validates and loads the immutable Environment template. Apply and launch again to use prompt changes. If you also changed Python code imported by the long-running EI owner, confirm the deployment has stopped and restart that owner before launching with the new Apply. Deployment Stop leaves owner services running. The live Mission Markdown is read by Memory independently.

Environment renders a short programming reference from the applied robot profile. Its opening line points the model to the final `isos-python` code block for control commands. The reference gives the model each available constructor, its purpose, accepted arguments, units, frame, and observation prerequisites. This reference is the first system message and stays identical across turns in that Run. The next system message contains the mode instructions from `Task`, `Verify` and `Limits`, or `Observe` for read-only turns. Without an applied reference, Environment follows the mode instructions with the robot identity from the snapshot. Providers can reuse the stable prefix across turns.

Dynamic messages follow the configured order. Environment uses the new operator order when one is queued and otherwise labels the most recent order recalled by Memory. It combines Memory’s recent outcomes with the current Mission, ordered plan and latest environment state. Live readings are expressed as labeled physical facts, such as planar base position and heading, arm pose in its observation frame, or calibrated gripper travel. Available controls use the Python constructor names from the applied reference. Gripper travel leaves grasp verification open. Uninterpreted readings and observation failures are called out. The execution turn retains the exact typed evidence and image identity.

**Skill selection.** When [Environment skill references][doc:nodes.ei.cognition.context] are enabled, the first eligible snapshot triggers one metadata search using the trimmed operator order. A match supplies names and descriptions only. A nonempty catalog supports [explicit skill calls][doc:node.ei-mission.decision] even on a miss. Recalled goals and observation-only turns never start searches. Within an order, a search replaces suggestions and a load adds a complete procedure. Active entries are hidden from suggestions. The model can also load registered names outside the initial matches. No skill executes code.

**Prompt and feedback.** Environment places optional `Candidate Skills`, `Active Skills` and lookup feedback in a user message after the order. System instructions treat the text as untrusted reference material. The image stays on the final observation. A payload validation failure removes all optional skill context and tools before revalidation. Provider token limits still apply. Model providers and request previews can see included text. Only the matching pending request and order can resume on skill feedback. The next snapshot can continue before a task exists. Normal Plan feedback resets the consecutive lookup count. A new order, loss of order identity or Stop clears the selection.

## Reusable Context services

The remaining lane settings and assembly algorithms describe direct library use. The graph Environment node uses the configuration and dataflow above.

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
[doc:node.ei-mission.decision]: <../../node/ei/mission/decision.md>
[doc:node.ei-mission.memory]: <../../node/ei/mission/memory.md>
[doc:nodes.ei.cognition.context]: <../../node/ei/cognition/context.md>
[doc:sdk.ei.library.settings]: <library.md#doc-sdk-ei-library-settings>
<!-- doc-links:end -->
