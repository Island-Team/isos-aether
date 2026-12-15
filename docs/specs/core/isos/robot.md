# Model control of simulated robots

[中文][doc:design.isos.robot:zh] | [Graph deployment and process supervision][doc:design.isos] > Model control of simulated robots

The first robot graph connects an operator goal to a vision-capable model and selected MuJoCo/RoboCasa hardware. The model receives available robot state and a camera image. EOS checks its bounded commands before delivery to hardware.

The hardware adapter and verified control description own the robot-specific behavior. EI uses the capabilities declared by the adapter, so each graph can select its actual arm, base, torso, or gripper. Source, graph, wire, and package versions remain independent. The MuJoCo candidate is **0.2.8**, which had no published release or tag as of 2026-11-22.

Use the verified simulator package for the exact hardware selected by the graph. To change the robot or controller, regenerate its discovery fragment and compose the graph from the resulting declarations.

The [applied robot hardware profile][doc:design.isos.robot-profile] specifies a fixed robot and control reference alongside the live status snapshot.

## Explicit SDK graph

```mermaid
flowchart LR
    Hardware[Robot status] --> Ingest[Pool ingest]
    Agent[Agent cameras] --> ImageIngest[Vision ingest]
    Status[Status pool] --> Observations
    Vision[Vision pool] --> Observations
    Observations -->|snapshot and optional image| Environment
    Sender[UI speak_text] -->|hear_text| Environment
    Environment -->|request or observation and image| Llama
    Llama -->|result| System2[System 2]
    System2 -->|state| History
    Llama -->|speech| Speak[EOS speech]
    Speak -->|speak_text| Listener[UI hear_text]
    Llama -->|result and info| Transfer[Model transfer]
    Transfer --> Monitor[Model monitor]
    Llama -->|decision| Execute
    Status -->|snapshot| Execute
    Execute -->|step| Dispatcher
    Dispatcher --> Actuators[Robot controls]
    Free[Free camera] --> View[EOS vision]
    View --> UI[Vision canvas]
```

Ingest ends the capture chain. Status and vision pools start the read chain. [Observations and Environment][doc:nodes.ei.cognition.context] separate pool access from prompt assembly. Monitor discovers the two [text nodes][doc:node.isos-ui.text] as one chat panel. [Mission][doc:node.ei-mission.decision] records model replies and proposed commands. Llama sends result and info to the [model transfer][doc:node.ei-system.transfer], text to [EOS Speak][doc:node.ei-bridge.output], and structured goal plans to [Execute][doc:nodes.ei.bridge.command].

The graph connects `Execute.step` to `Dispatcher.step`. Execute reads the correlated `step_receipt` through the same EOS owner. The Dispatcher checks the whole step and reserves its disjoint actions durably before submitting them. Each actuator receives its typed payload only through the selected Dispatcher part. The model context renders the active plan and step with a short history of accepted goals. [Mission][doc:nodes.ei.mission]

Each hardware status source and agent camera has an explicit existing `eos.pool.ingest.writer@v0.2` node. Its `data` input derives the producer descriptor, and the destination pool binds the same-typed `data` output. This output identifies publication into the resource; no downstream forwarding process is required. Source timestamps, receive age and exact payloads survive ingestion. Collection, freshness, budgets and Stop fences remain existing pool mechanisms; robot-specific logic does not move into Core.

The Run-local `system2_state_v1` store scopes conversation history, execution status and frozen request evidence to one Environment instance. These records do not create graph edges back to Context. Hardware controllers maintain simulation cadence.

## Robot discovery and control meaning

Discover the selected RoboCasa robot/controller once during adapter setup. Enumerate available arms, grippers, base, torso, head, joint channels and cameras by stable device identities. Materialize only supported available nodes and ports; skip unsupported parts with bounded warnings. Distinguish read-only sensors, control-only parts and parts supporting both. A missing family has no dummy status or command. Current controller support and the pinned environment's robot compatibility are stated in the package, rather than promising support for every Robosuite model.

Each effective model action describes its exact hardware input, Dispatcher binding, payload schema, bounded command duration, units, coordinate frame, axis order and positive directions. Controller scaling must be derived from the actual selected controller: normalized translation is not automatically metres and normalized rotation is not automatically radians. Describe whether an action is a delta, absolute target, velocity or binary event. Record observation prerequisites separately from optional sensors. Keep package identities and service generation bound at Apply; runtime discovery cannot create new actuator authority.

An admitted graph's control metadata must agree with the selected hardware/controller manifest. Do not infer base yaw direction from an arm frame or map a torso lift to an angular joint. Changes to robot/controller selection require regenerating the concrete hardware declarations and applying that generation. EI validates model arguments against the exact declared schema and refuses absent or stale action prerequisites before invoking EOS, which performs final admission again.

## Snapshot construction and warm-up

The status pool combines declared heterogeneous sources in stable resource-ID order. Each member retains its exact payload type and payload, source node/port, cursor and receive age. Source timestamps, clock domains, physical frames and sample sequence remain inside the typed payload. Read the current bounded vector without invoking hardware capture; source publication updates the pool automatically. The interface exposes the available fresh subset plus diagnostics for missing, stale or invalid members. Do not fabricate zeros, retain a disconnected last-good value as fresh, or label pool receive time as measurement time.

A latest vector is not proof of simultaneous physical sampling. Preserve per-member provenance and cursor; a model iteration freezes the vector it actually used. One simulation step should collect its source observation once and derive available part status from that observation. A package's step/reset epoch must remain distinguishable from publication sequence. Camera publication of a cached image is not a fresh physical measurement.

Fast reads default to zero-wait cached latest data. A warm-up profile names required members and a bounded deadline; it reports warming up until the profile is met or the deadline expires, then exposes degraded available data. Optional members do not indefinitely delay a useful read. Resource maximum age and minimum membership constrain readiness. Warm-up is not a process sleep on the owner request lane. Budget membership, serialized bytes, resource grants and leases; serialization occurs outside any short collection synchronization boundary. Status exports remain bounded JSON. Agent images use a separate fenced binary JPEG read from the vision pool, with finite image/request budgets exposed by the model node. A larger configured image must fit its source, pool, resource and model limits; an oversized image rejects rather than being silently resized.

## Context and model cache

Context is deterministic. Render known state payloads by type and physical role: pose and quaternion conventions, named measured joints with `m` or `rad`, gripper finger channels, and device availability. Preserve structured typed data alongside semantic descriptions. Unknown supported payloads can remain attributed bounded JSON; unsupported semantic detail is reported rather than guessed. Gripper position does not prove grasp success; missing velocity is unknown, not zero. Never expose benchmark success labels or simulator ground-truth object poses as ordinary robot sensing.

Order each model request for reusable prefixes:

1. Stable system policy, response shape and control instructions.
2. Stable admitted hardware capabilities, frames, units, axis signs and schemas, sorted by control ID.
3. Operator goal and history in the order selected in `prompt.md`.
4. Changing snapshot identity, available state, diagnostics and previous command outcome.
5. Selected image content, subject to existing image/request budgets.

Run IDs, request IDs, sample timestamps and iteration counters belong in the changing portion. Do not put them before otherwise reusable control instructions. Hardware/controller generation changes intentionally invalidate the capability prefix. Deterministic ordering improves eligibility for prefix caching; actual cache hits, latency and model-server cache policy require measurement. A second model is unnecessary for turning numeric state into text.

Environment queues text in arrival order. Each explicit request freezes its goal, capabilities and observation evidence. Drop EOS image handles after preparing bounded inference content, so long inference cannot pin a pool indefinitely. The image may come from a distinct capture instant; preserve its own provenance rather than claiming alignment with every status member.

## Execution and failure

Observation begins at Launch. Read-only observations cannot authorize movement. Execute requires a matching explicit request, checks the complete plan against frozen evidence and checks live state before each command. It rejects a plan while busy or blocked. A Dispatcher receipt establishes the command outcome. Verifying the intended effect requires separate observations.

Stop cancels pending inference and prevents new submissions. Hardware motion must neutralize or expire under its admitted bounded controller contract; deployment Stop remains the authoritative complete physical-stop operation. A lost command reply is an uncertain outcome, not permission to replay a movement. An optional sensor missing at discovery should not disable unrelated parts. A shared hardware service fault may still invalidate all dependent parts under current owner health rules; partial snapshots do not weaken EOS global health admission.

## Camera configuration and view selection

Camera nodes own their adjustable render settings: `camera_width` and `camera_height` default to 1280×720, `capture_frequency_hz` defaults to 30, and `jpeg_quality` defaults to 80. Their verified declaration exposes the defaults, types and bounds in the node inspector. The compositor preserves operator values; it never forces a smaller resolution to satisfy transport. The hardware node's `observation.max_payload_bytes`, pool capacities and model byte budgets remain explicit admission limits. Apply and Run after changing camera settings. Render tuning does not change actuator-control semantics or their manifest digest.

The event-based robot graph keeps each available agent camera in its own vision pool. `eos/pool/vision/model_image.resources.data.pool` chooses one agent pool for the model. The composer defaults to the first agent view in stable ID order; `--model-camera DEVICE_ID` selects another while composing. This intentionally sends one selected view per inference for lower latency, as selected by the operator. No spectator camera is substituted for an absent agent view. The UI binds only the independent free spectator camera; agent views are not added as UI monitors by this example. Discovery supplies explicit camera roles rather than guessing from IDs. The example keeps all cameras' declared settings, including operator overrides, and derives pool byte reservations from each source node's admitted payload bound.

## Human viewing and later optimization

The [Monitor design][doc:design.isos.ui.webui] owns the fixed canvas and camera interaction. Human viewing is independent from EI model image selection. The independent spectator supplies frames directly to `isos.ui.monitor.camera@v0.2`. Owner-confirmed virtual cameras support WASD, Shift, mouse look and Escape through the admitted UI → IsOS → EOS → package control route. The route fences run identity and the single-view lease, coalesces absolute poses and keeps camera motion independent of model sensors, physics and actuators. Q/E, Orbit and wider accessibility controls remain target extensions in the Monitor design.

The [node-debug CLI][doc:isos.first-use.debug-graph-nodes] provides list/info, passive latest-output echo and explicitly admitted single-message pub through the owning server/runtime. Availability follows runtime capabilities; hardware and Dispatcher admission remain unchanged.

A pool is not inherently faster than a common node. A cached latest read can avoid recapturing hardware and recomputing/serializing the same value, while locks, copies, validation and owner transport still cost time. Measure hardware publication → snapshot read → context build → model response → admitted control separately. Optimize repeated copies, large payloads and inference latency after the graph works; avoid adding process boundaries merely to expose internal helpers.

<!-- doc-links:start -->
[doc:design.isos]: <../isos.md>
[doc:design.isos.robot-profile]: <robot-profile.md>
[doc:design.isos.robot:zh]: <../../../../docs_cn/specs/core/isos/robot_cn.md>
[doc:design.isos.ui.webui]: <workbench.md>
[doc:isos.first-use.debug-graph-nodes]: <../../../start/debug.md#doc-isos-first-use-debug-graph-nodes>
[doc:node.ei-bridge.output]: <../../node/eos/hardware/speech.md>
[doc:node.ei-mission.decision]: <../../node/ei/mission/decision.md>
[doc:node.ei-system.transfer]: <../../node/ei/system/transfer.md>
[doc:node.isos-ui.text]: <../../node/isos/ui/text.md>
[doc:nodes.ei.bridge.command]: <../../node/ei/mission/command.md>
[doc:nodes.ei.cognition.context]: <../../node/ei/cognition/context.md>
[doc:nodes.ei.mission]: <../../node/ei/mission.md>
<!-- doc-links:end -->
