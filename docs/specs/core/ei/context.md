# Context and prompt assembly

[中文][doc:design.ei.cognition.context:zh] | [Context, inference and mission execution][doc:design.ei] > Context and prompt assembly

Cognition combines admitted observations, Mission state, and retained evidence into bounded context for each model lane. The runtime publishes that context, the builder renders its messages, and the ordering service tracks changes to individual sections.

**Runtime scope.** This page describes reusable domain mechanisms. The current graph owner and its explicit node composition are described in [runtime supervision][doc:design.ei.runtime.runtime]; the retired standalone Agent no longer starts these services automatically.

## Message shape and budgets

`core/cognition/context/runtime.py` owns the supervised `context_entry` publication loop. `builder.py` owns reusable context assembly; `order.py` owns `ChangeOrder`, which persists section-change counters separately from rendered text. The package `__init__.py` explicitly exports the established `ContextBuilder` and `context_entry` services. Graph part/compiler declarations and their adapters remain under `node/cognition/context/`.

Every call contains a lane-specific `system` message followed by one `user` message. Static instructions never contain live values. Mission state, perception, results, recall, and other changing values are all in the final user message.

The shipped [prompt.toml](../../../../config/prompt.toml) defines the static instructions and section formats. Its dynamic budget leaves room in the [model preset’s context window][doc:sdk.ei.library.settings] for those instructions and generation.

```toml
version = "4"
token_budget = 32768
```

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

The shared dynamic sections have the following shipped retention priorities. Each section in the TOML also supplies its format and empty-state text.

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

This is a model-facing projection, not lossy ingestion. Full-precision source snapshots remain available to northbound part streams and other typed consumers. Numeric fields are omitted from language context when the model lacks the reference frame, tolerance, or policy needed to interpret them reliably; removing them reduces tokens and high-frequency KV-cache churn. A future semantic renderer may expose a derived fact such as `near_dock=true` or `arm_retracted=false` when its frame and threshold are defined, instead of exposing unexplained coordinates.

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

## Profile writer

The profile-writer system message defines the coordination profile grammar. Its dynamic message contains the primitive catalog, existing profiles, Mission, and latest validation feedback. It does not receive unrelated perception.

```text
SYSTEM: TOML profile contract
USER: Primitives: base.navigate ...
      Existing profiles: unavailable
      Mission: inspect both stations
```

## Mission, Plan, and linear history

1. `MISSION role=active` is the current goal and execution scope.
2. `PLAN` lists ordered semantic steps, dependencies, state, and the derived `current | ready | future | verify | settled` role.
3. `Execution history` is an oldest-to-newest event ledger of settled barriers, failures, interrupts, invalid replies, and reasoner updates.

There is no fixed Mission history or Plan-step count limit. When Mission-owned text reaches three quarters of the dynamic budget, the summarizer produces `MISSION:` followed by numbered `PLAN n:` lines. On success, the in-prompt detailed event ledger is cleared and settled Plan details are replaced by the summary; unsettled steps remain explicit. Summary failure is non-fatal: deterministic final-message fitting still prevents overflow, and compression is retried only after Mission detail changes. Durable `PlanRecord` and Mission checkpoints remain the restart authority; prompt compression never deletes those records.

## Conditions and observability

`ContextSnapshot` exposes the rendered sections, structured user groups, observation provenance, omission flags, retention priority, and observed change frequency. `uv run --project ei python scripts/ei/print_prompt.py` from the repository root previews every lane from the runtime builders; `--json` prints the structured form.

[Node design][doc:nodes.ei.cognition.context] describes the registered node behavior.

## Direct robot control projection

The [explicit robot context node][doc:nodes.ei.cognition.context.eicognitioncontextrobotv02] owns a separate consumer projection from the Mission language renderer above. Direct hardware control needs actual joint/pose/channel values together with units, frames and positive directions, so this consumer keeps exact typed snapshot members. Known pose and joint types receive deterministic semantic summaries; unknown types remain labelled typed source values. It never derives an object-held assertion from gripper position.

Its request keeps instructions and admitted capability definitions first, retained operator intent next, and available control IDs, live evidence, bounded last-action receipts and goal command counts, request identity and the bounded image last. Source clocks remain separate from pool residence age. Availability affects the volatile suffix; it does not reorder the stable capability prefix. The context node publishes the selected image separately before its text prompt; the llama node copies it before inference and holds no pool borrow during model computation. Per-control prerequisite checks and owner admission remain separate from rendering. This consumer does not replace Mission context, a belief builder or an independent success evaluator.

Large object/detection summaries report an exact omitted count rather than creating retrieval handles.

The opt-in robot task consumer uses lossless compact model records and a dedicated large request carrier. Its model-token admission is separate from transport bytes; complete capabilities, necessary observations and baseline evidence remain available. See the owning robot context interface for protocol, graph migration and failure behavior.

<!-- doc-links:start -->
[doc:design.ei]: <../ei.md>
[doc:design.ei.cognition.context:zh]: <../../../../docs_cn/specs/core/ei/context_cn.md>
[doc:design.ei.runtime.runtime]: <supervision.md>
[doc:nodes.ei.cognition.context]: <../../node/ei/cognition/context.md>
[doc:nodes.ei.cognition.context.eicognitioncontextrobotv02]: <../../node/ei/cognition/context/robot.md#doc-nodes-ei-cognition-context-eicognitioncontextrobotv02>
[doc:sdk.ei.library.settings]: <library.md#doc-sdk-ei-library-settings>
<!-- doc-links:end -->
