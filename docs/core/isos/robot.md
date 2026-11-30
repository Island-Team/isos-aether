# Model control of simulated robots

[中文][doc:design.isos.robot:zh] · [Architecture][doc:system.overview] · [EOS pools][doc:design.eos.pools] · [Hardware][doc:design.eos.hardware] · [Vision canvas][doc:design.isos.ui.webui]

The first delivery is a graph in which an operator supplies a goal, a vision-capable model receives the available robot state and camera image, and EOS admits its bounded commands to the selected MuJoCo/RoboCasa hardware. Robot-specific behavior belongs in the hardware adapter and its verified control description. EI must not contain a Panda arm table or assume that every robot has a mobile base, torso or gripper. Source, graph, wire and package versions remain independent; the MuJoCo candidate is **0.2.8**, because 0.2.8 has no published release or tag as checked on 2026-11-22.

The canonical executable demo is `config/graph-pool/demo.nodes.json`. CLI initialization, the missing-file draft and the UI demo loader compile this same graph. It selects PandaOmron/CloseFridge as a concrete discovery result; another robot/controller requires regenerating the hardware fragment and composing it. The old mock/context graph is retained in `examples/mock-control.nodes.json`, available explicitly through `isos config init --template mock` in a fresh home. Existing authored graphs are preserved until explicitly replaced through save and Apply.

## Explicit SDK graph

```mermaid
flowchart LR
    Hardware[Robot status] --> Ingest[Pool ingest writers]
    Ingest --> Status[Status pools and combined snapshot]
    Status --> Context[EI robot context]
    Goal[UI typed goal] -->|text_message| Context
    Agent[Agent cameras] --> ImageIngest[Vision ingest writers]
    ImageIngest --> Vision[Vision pools: selected view]
    Vision --> Context
    Context -->|text_message| Llama[Llama inference]
    Context -->|image_frame| Llama
    Context -->|snapshot and context text| Bridge[EI command bridge]
    Llama -->|text_message| Bridge
    Bridge -->|robot_command: EI to EOS| Ingress[EOS command ingress]
    Ingress -->|robot_command: graph carrier| Dispatcher[Dispatcher]
    Dispatcher -->|admitted part commands| Actuators[Available robot controls]
    Dispatcher -. command_receipt: EOS to EI .-> Context
    Bridge -. text_message: stateful feedback .-> Context
    Free[Free camera] --> View[EOS vision interface]
    View --> UI[UI Vision canvas]
```

Context, llama inference, EI command translation and EOS ingress are separate SDK nodes. Context text and model answers share `text_message@v0.1` and the same port contract/class; matching text ports can be connected without role-specific type aliases. A receiving node validates its expected content. Images retain their separate typed ports. The bridge emits `robot_command@v0.1` over the qualified EI→EOS carrier. EOS ingress validates its configured Dispatcher identity and publishes the command through its explicit graph output. Dispatcher consumes that graph input, performs owner admission, and releases only the selected part’s exact hardware command payload. Receipts return directly from Dispatcher to EI context over a separate qualified cross-core graph edge. No ingress service call submits commands to Dispatcher. Only actual owner admission produces a command receipt; publication does not prove that hardware executed it.

The saved graph connects `ingress.command` to `Dispatcher.request`, and `Dispatcher.receipt` to `context.receipt`. The envelope retains command identity, selected control and Stop intent until Dispatcher admission; it is not added to the hardware movement payload. The four discovered part outputs connect to their corresponding hardware `command` inputs. Their selected hardware declarations determine the exact payload types; absent parts add no dummy edge.

Each hardware status source and agent camera has an explicit existing `eos.pool.ingest.writer@v0.2` node. Its `data` input derives the producer descriptor, and the destination pool binds the same-typed `data` output. This output identifies publication into the resource; no downstream forwarding process is required. Source timestamps, receive age and exact payloads survive ingestion. Collection, freshness, budgets and Stop fences remain existing pool mechanisms; robot-specific logic does not move into Core.

The context controller owns finite iteration and fresh post-command observations. Bridge completion/rejection feedback enters an SDK stateful-feedback input that only latches state; publication from that callback is forbidden. A separately owned context task consumes it. Ordinary immediate publication cycles still reject. The model does not drive a high-frequency joint servo: it chooses bounded actions while the hardware controller maintains simulation cadence. The old encapsulated `ei.bridge.command.robot@v0.2` remains compatible for existing authored graphs but is absent from this demo.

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
3. The retained operator goal; preserve its original attribution until replaced or cancelled.
4. Changing snapshot identity, available state, diagnostics and previous command outcome.
5. Selected image content, subject to existing image/request budgets.

Run IDs, request IDs, sample timestamps and iteration counters belong in the changing portion. Do not put them before otherwise reusable control instructions. Hardware/controller generation changes intentionally invalidate the capability prefix. Deterministic ordering improves eligibility for prefix caching; actual cache hits, latency and model-server cache policy require measurement. A second model is unnecessary for turning numeric state into text.

A request freezes its goal, capabilities and observation evidence. A new goal invalidates work that has not been released to hardware; already admitted work must settle or be explicitly stopped. Drop EOS image handles after preparing bounded inference content, so long inference cannot pin a pool indefinitely. The image may come from a distinct capture instant; preserve its own provenance rather than claiming alignment with every status member.

## Execution and failure

Start is explicit. Run a finite session with bounded iterations, bounded model latency and bounded per-command duration. A model response may select only an admitted control and valid payload, or elect to stop. Correlate request and command identities; reject malformed, unknown, stale or conflicting responses. Re-read a fresh status cursor after every command before the next inference. Inference completion and hardware command acceptance are not equivalent to achieved task success.

Stop cancels pending inference and prevents new submissions. Hardware motion must neutralize or expire under its admitted bounded controller contract; deployment Stop remains the authoritative complete physical-stop operation. A lost command reply is an uncertain outcome, not permission to replay a movement. An optional sensor missing at discovery should not disable unrelated parts. A shared hardware service fault may still invalidate all dependent parts under current owner health rules; partial snapshots do not weaken EOS global health admission.

## Camera configuration and view selection

Camera nodes own their adjustable render settings: `camera_width` and `camera_height` default to 1280×720, `capture_frequency_hz` defaults to 30, and `jpeg_quality` defaults to 80. Their verified declaration exposes the defaults, types and bounds in the node inspector. The compositor preserves operator values; it never forces a smaller resolution to satisfy transport. The hardware node's `observation.max_payload_bytes`, pool capacities and model byte budgets remain explicit admission limits. Apply and Run after changing camera settings. Render tuning does not change actuator-control semantics or their manifest digest.

The MuJoCo graph keeps each available agent camera in its own vision pool. `eos/interface/egress/model_image.resources.data.pool` chooses one agent pool for the model. The composer defaults to the first agent view in stable ID order; `--model-camera DEVICE_ID` selects another while composing. This intentionally sends one selected view per inference for lower latency, as selected by the operator. No spectator camera is substituted for an absent agent view. The UI binds only the independent free spectator camera through Vision flow; agent views are not added as UI monitors by this example. Discovery supplies explicit camera roles rather than guessing from IDs. The example keeps all cameras' declared settings, including operator overrides, and derives pool byte reservations from each source node's admitted payload bound.

## Human viewing and later optimization

The [Monitor design][doc:design.isos.ui.webui] owns the fixed canvas and camera interaction. Human viewing is independent from EI model image selection. The independent spectator supplies frames through `eos.interface.egress.camera_flow@v0.2` to `isos.ui.monitor.camera@v0.2`. Owner-confirmed virtual cameras support WASD, Shift, mouse look and Escape through the admitted UI → IsOS → EOS → package control route. The route fences run identity and the single-view lease, coalesces absolute poses and keeps camera motion independent of model sensors, physics and actuators. Q/E, Orbit and wider accessibility controls remain target extensions in the Monitor design.

The [node-debug CLI][doc:isos.first-use.debug-graph-nodes] provides list/info, passive latest-output echo and explicitly admitted single-message pub through the owning server/runtime. Availability follows runtime capabilities; hardware and Dispatcher admission remain unchanged.

A pool is not inherently faster than a common node. A cached latest read can avoid recapturing hardware and recomputing/serializing the same value, while locks, copies, validation and owner transport still cost time. Measure hardware publication → snapshot read → context build → model response → admitted control separately. Optimize repeated copies, large payloads and inference latency after the graph works; avoid adding process boundaries merely to expose internal helpers.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [IsOS manager design][doc:design.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: core/isos</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [IsOS manager design](README.md)
  - [Log aggregation design](logger.md)
  - [Package admission design](pkg.md)
  - [IsOS runtime design](runtime.md)
  - [IsOS node SDK runtime](sdk.md)
- Subfolders:
  - [ui/](ui/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos.hardware]: <../eos/hardware.md>
[doc:design.eos.pools]: <../eos/pools.md>
[doc:design.isos]: <README.md>
[doc:design.isos.robot:zh]: <../../../docs_cn/core/isos/robot_cn.md>
[doc:design.isos.ui.webui]: <ui/webui.md>
[doc:isos.first-use.debug-graph-nodes]: <../../start/isos.md#doc-isos-first-use-debug-graph-nodes>
[doc:project]: <../../../README.md>
[doc:system.overview]: <../../architecture.md>
<!-- doc-links:end -->
