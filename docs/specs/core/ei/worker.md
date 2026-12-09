# EI worker and hosting interfaces

[SDK architecture and reading order][doc:sdk.ei.authoring] · [中文][doc:sdk.ei.worker:zh]

<a id="hosting"></a><a id="node"></a><a id="node--ei-activation-nodes"></a><a id="hosting-ei-activation-nodes"></a><a id="doc-sdk-ei-worker-ei-activation-nodes"></a>

## EI activation nodes

A node instance may omit `description` or set it to an empty string; EI retains it as optional display text.

The owner catalog declares boundary stages with `ei.owner.stage.v1`. Actual construction follows `owner_service.py`: the built-in trigger, forwarder and arm-status consumers execute through SDK `Runtime` with declarations under `ei/node/bridge/<group>/<node>.py`. Contributed native nodes follow the `isos_node_v1` lifecycle. The starter's EI activation nodes are `ei.bridge.input.trigger@v0.2` and `ei.bridge.output.forwarder@v0.2`, with default execution settings and `button_activation@v0.2` event ports. Planner graph selection still rejects with `missing_model_package`; isolated cognition types reject with `isolated_node_only`.

The input receives the IsOS bridge over `unix_socket`, contract `{owner:isos,id:button-activation,version:1}`. Its output and the forwarder input use `in_process`, contract `{owner:ei,id:activation-local,version:1}`. The forwarder output uses `unix_socket`, contract `{owner:ei,id:activation-to-eos,version:1}`, directly into EOS ingress. The ordered path is IsOS button → EI input → intent forwarder → EOS. IsOS validates the complete path.

EI carries `{event_id,kind:"activate"}` unchanged. The owner checks the selected run, revision, live worker, route and EOS endpoint, and serializes activation with Stop. EOS admits the resulting command; an uncertain outcome is surfaced without retry. The removed safety node has no compatibility alias: migrate old graphs by deleting it and connecting intent activation directly to EOS ingress, then validate and Apply again.

The direct saved route uses the existing EOS owner boundary. IsOS [preserves the canonical EI activation source in EOS projections][doc:interfaces.server.isos.ei-to-eos-projection-compatibility]; the forwarder and ingress declare the same route, without an additional EI safety node.

<a id="node--read-only-arm-monitor-return"></a><a id="hosting-ei-arm-status-consumers"></a>

### EI arm-status consumers

The `ei.bridge.input.arm_status@v0.2` and `ei.bridge.monitor.arm_status@v0.2` types remain available for explicitly supplied `arm_monitor_state@v0.2` observations. Their `observation` ports use the local `arm-monitor-local` contract. EI does not poll EOS for these nodes or publish a built-in arm-status route to IsOS. The starter and public demo read the EOS hardware status pool directly.

<a id="node--package-contributed-ei-nodes"></a><a id="hosting-package-contributed-ei-nodes"></a><a id="doc-sdk-ei-worker-package-contributed-ei-nodes"></a>

### Package-contributed EI nodes

A verified IsOS package may declare an EI node type with the existing `@v0.2` type identity, exact `ei/<layer>/<group>` placement, typed ports, settings, and an `implementation`. The EI catalog reads only package stores named in the setup request, rejects duplicate type IDs, and publishes explicit package `port_routes` and `bridge_adapters` claims. Matching port types alone do not prove a route. IsOS remains responsible for verifying the package release and complete store before invoking EI; EI rechecks the selected release identity and native library bytes.

On Linux, `native_plugin` uses `abi: "isos_node_v1"` and a package-relative `.so` listed with SHA-256 in `node_contributions.libraries`. EI requires the exported `isos_node_v1` table to report ABI 1, a complete table size, and non-null lifecycle and data callbacks. Run creates and starts the instance, checks health, and Stop requires `stop` to return zero before destroying it. `external` uses interface version `1` and a matching `node_contributions.processes` entry. EI starts that executable as its child with `ISOS_NODE_SOCKET`, `ISOS_RUN_ID`, and `ISOS_REVISION`; the executable serves newline-delimited JSON requests on its private Unix socket. Requests use `{version:1,op:"start"|"input"|"health"|"stop"}`; input supplies `data`, and success replies use `{version:1,ok:true}`. Input replies include an `outputs` array of JSON objects; health replies require `ready:true`; Stop replies require `quiesced:true`. Requests and replies are each limited to 1 MiB and time out after five seconds.

A Python worker uses `lifecycle_adapter: "ei-python-worker-v1"` with `interface: "ei.owner.stage.v1"` and requires the EI owner capability `ei-python-worker-v1`. The process names a verified package-relative `<module>.py` and has empty arguments, resource declarations and host inputs. The owner starts the exact source file under its own CPython 3.12 or newer interpreter and installed EI SDK, with user-site and environment-based import paths disabled. Use the standard library and dependencies available in that selected EI environment. The package installs without running Python or fetching Python dependencies. Run verifies the worker's start reply, and a missing import or load failure prevents readiness. The SDK exporter admits one decorated node with direct EI-local inputs and synchronous outputs.

The owner boundary test builds and installs an archive with an empty executable search path, checks capability rejection, then exercises readiness, typed input rejection, a valid reply and confirmed Stop. Run it with the prepared EI environment from the repository root.

```sh
ISOS_EI_TEST_PYTHON="$PWD/ei/.venv/bin/python" cargo test -p isos --test package_python_authoring_cli -- --ignored
```

The v1 native host `log` callback accepts up to 2,048 UTF-8 bytes per call. Levels 0 through 4 map to trace, debug, info, warn and error. An external worker may include `logs` in a reply as an array of up to 16 records with `level`, `event_code`, `message` and `fields`. The Python worker adapter carries `self.logger` records in this array and reserves up to 8 KiB of the reply budget for them. The EI owner assigns node and run identity and sends diagnostics to its file sink through a bounded queue. Invalid diagnostic entries or a full log queue never fail the node request. A later health probe can discover that the worker has recovered, and a fresh input can proceed. A rejected or timed-out input remains settled or uncertain according to its reply. An exited worker requires explicit run recovery. The Python adapter remains fenced and accepts a later explicit Stop when its cleanup hook fails.

The [generic local publication router][doc:sdk.node.graph-edges] applies to SDK runtimes executed inside the EI owner. It does not widen the native/external package interfaces above. In particular, `ei.owner.stage.v1` remains synchronous request/reply with outputs in input responses; it has no asynchronous publication channel. Package nodes retain exact-route admission; a package claim of `publication_router_v1` is rejected until its host implements the capability, rather than enabling generic delivery from metadata alone. **Target design — not implemented:** worker parity requires a versioned asynchronous protocol, bounded flow control and cancellation before timers/background publications or merged queued inputs can be supported.

An absent required input is an IsOS graph warning. EI accepts the selected projection, but a disconnected activation path cannot pass the owner activation-path check and cannot forward to EOS. An unconnected arm-status consumer receives no observation.

<a id="hosting-ei-layer-migration"></a>

## EI layer migration

Bridge placements include `bridge/input`, `bridge/output`, `bridge/link`, `bridge/monitor` and `bridge/command`; context and model nodes use Cognition, while queue/planner/memory use Mission. Old IO/Evidence/Governance type identities are not aliases: update both node keys and selected types, rewrite all input references, then validate and Apply. Starter and demo files already use the current identities. Contributed packages must publish declarations matching their selected placement; changing a path alone cannot reinterpret an installed declaration.

The process-local stage identities are `isos.ei_bridge.gateway`, `isos.ei_bridge.admission`, `isos.ei_cognition.builder`, `isos.ei_mission.queue`, `isos.ei_mission.planner` and `isos.ei_bridge.health`, retaining the `@v0.2` suffix. These are distinct from public owner-catalog IDs. No model/tool/learned-skill/evaluator placeholder is registered.

The registered context path is now part formatter → context compiler → model inference → semantic-action translator. The former `cognition/perception/admission`, `cognition/intent/context`, `cognition/state/arm_status` and `cognition/context/builder` graph types are removed. Internal observation stores and the process-local stage APIs below remain library composition; they do not register those removed graph nodes. See the [context nodes][doc:nodes.ei.cognition.context] and [translator][doc:nodes.ei.bridge.command].

<a id="hosting-shared-stage-value"></a>

## Shared stage value

```json
{
  "event_id": "01JAZQ3D5Q4N8PK1Y3V6W0M2BS",
  "run_id": "run-20261101-01",
  "backend": "robot-a",
  "observed_at": "2026-11-01T08:00:00Z",
  "kind": "resource",
  "source_node": "isos/ei_bridge/link/gateway",
  "payload": {
    "backend": "robot-a",
    "reference": "camera/front",
    "sample": {
      "text": "arm ready",
      "eos_robot_id": "robot-a"
    }
  }
}
```

| Field | Type / unit | Purpose | Owner |
|---|---|---|---|
| `event_id` / `run_id` | string | Correlate evidence and run | EI event producer |
| `backend` | string | EOS source identity | Link validates |
| `observed_at` | UTC time | Source observation time | Evidence source |
| `kind` / `payload` | enum / typed value | Observation class and content | Perception admission |

<a id="hosting-stage-catalog-and-ports"></a>

## Stage catalog and ports

These six registered stages come from `ei/core/system/stages.py`. Port names locate internal dataflow; IsOS remains authoritative for the editable graph contract.

| Registered type | Layer / group | Inputs | Outputs |
| --- | --- | --- | --- |
| `isos.ei_bridge.gateway@v0.2` | bridge / link | `gateway`, `proposal` | `discovery`, `resource`, `result`, `health` |
| `isos.ei_bridge.admission@v0.2` | bridge / observations | `resource`, `hearing`, `result` | `observations` |
| `isos.ei_cognition.builder@v0.2` | cognition / context | `observations`, `body`, `memory` | `snapshot` |
| `isos.ei_mission.queue@v0.2` | mission / queue | `intent`, `result` | `selected`, `lifecycle` |
| `isos.ei_mission.planner@v0.2` | mission / decision | `selected`, `snapshot` | `proposal`, `plan_state` |
| `isos.ei_bridge.health@v0.2` | bridge / monitor | `health` | `status` |

The A01 local runtime rejects events from another run, future or invalid timestamps, and events older than 300 seconds at receipt. Resource admission requires nonempty `sample.text` and `sample.eos_robot_id`. Rejection diagnostics identify a stable code, source node, and event ID; a corrected event can reuse its ID after validation failure.

<a id="hosting-runtime-values"></a>

### Runtime values

| Value or setting | Type / unit | Purpose and default | Validation, owner, compatibility |
|---|---|---|---|
| `resource` | EOS typed resource reference + sample / source units | Evidence; no default. | EOS owns payload; link validates source and schema. Unknown references do not become capabilities. |
| `discovery` | complete EOS resource/capability generation / none | Link readiness and exact bindings; absent until a full generation completes. | Link owns atomic publication; partial or conflicting discovery fails closed. EOS owns underlying protobuf fields. |
| `body` | validated EOS body snapshot / source units | Optional hardware context; absent until discovery. | EOS owns physical descriptors; link verifies robot and resource identity before context reads it. |
| `observations` | bounded sequence/snapshot / source units | Evidence available to context; empty when valid but none seen. | Perception owns admission, ordering, coalescing, and omission count. New observation variants require admission policy. |
| `snapshot` | bounded context document / tokens | Model-readable state; empty optional sections allowed. | Context owns total token budget and deterministic ordering; does not contain raw secret or unbounded media. |
| `intent` / `selected` | mission document and revision / none | Operator request and selected work; absent when queue empty. | Missions owns identity, source, priority, version, and checkpoint; stale revision rejected. |
| `lifecycle` | mission ID, revision and state transition / none | Communicates mission changes; absent until a transition occurs. | Missions owns monotonic revisions and durable checkpoint; duplicate transition IDs are idempotent, conflicts fail. |
| `proposal` | typed planned primitive reference / none | Candidate action; no default. | Decision owns model parsing; must reference backend, device, primitive, version and arguments. It has no execution authority. |
| `plan_state` | plan ID, revision, phase and outcome / none | Reports planning progress; absent until a mission is selected. | Decision owns; invalid transitions and stale revision fail, and model timeout is not success. |
| `result` | EOS operation identity and terminal state / none | Feedback; no default. | EOS owns terminal operation semantics, link validates identity; timeout/cancel is not success. |
| `health` | backend status / none | Report connectivity degradation. | Backend monitor owns; no EI emergency latch or reset. |
| `status` | health state / none | Operator-visible monitor projection; initialized as unavailable. | Monitor owns transitions; stale or partial backend state never maps to healthy. |

Local `StageValue` is a Python object rather than a separate server wire protocol. The example is a readable projection; the actual `payload` is `StagePayload(kind, fields)`, and `received_at` defaults to current UTC.

<a id="direct-stage-calls"></a><a id="doc-sdk-ei-worker-direct-stage-calls"></a>

## Direct stage calls

The handlers in ei/core/system/node_runtime.py accept in-process input calls with port and payload (or data). These calls create no graph route, durable Mission service or actuator authority.

**GatewayStage:** Receives owner-injected resource, health, and operation-result records. Direct `GatewayStage` input accepts only an object with `owner:"eos"`, an offset-aware `source_time` within five minutes of the current time (and no more than one second in the future). When `GatewayStage` is constructed with a selected `run_id`, the input must match it; without one, run matching is disabled. The complete JSON record is limited to 65,536 bytes. A valid record is emitted unchanged on its typed port. Invalid owner, run, time, size, or stopped state rejects; reads do not cause an EOS operation.

**QueueStage:** Direct `QueueStage` invocation selects the highest-priority pending intent. An intent requires a stable `mission_id` (1–128 characters), nonempty `text` (at most 4096 characters), and optional integer `priority` from −100 to 100, default 0. Capacity defaults to eight and may be set from 1 to 256 by its direct caller. Duplicate IDs and exhausted capacity reject. A result must name a queued mission and have `completed`, `failed`, or `cancelled` state; it emits a lifecycle record and selects the next mission. Equal priorities retain insertion order. Stop clears the local queue and closes input.

**PlannerStage:** The direct `PlannerStage` handler accepts a selected mission with nonempty `mission_id` and a context snapshot with bounded `text` (at most 65,536 bytes). Without a verified model provider, it emits `plan_state` with `state:"abstained"` and `reason:"missing_model"`; it never fabricates movement. An injected provider requires an exact model file and SHA-256 digest, checked at construction and before every call. It must return a nonempty `plan_id`, 1–`max_steps` short step strings, and a proposal with nonempty `backend`, `device`, `primitive`, `version`, `target_id`, object `arguments`, and future offset-aware `expires_at`. `max_steps` defaults to 8 (1–64), and `deadline_ms` defaults to 1000 (1–30000). Invalid or late output rejects before emission. `ei-config` marks this catalog type as requiring a verified model and rejects graph selection with `missing_model_package`; no package-to-graph planner wiring is claimed in this isolated phase. Stop closes input.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Context, inference and mission execution][doc:design.ei]
<!-- doc-reading:end -->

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
  - [Mission scheduling and lifecycle](mission-queue.md)
  - [Python node discovery and local routing](node-host.md)
  - [EI node authoring and discovery](node-sdk.md)
  - [Mission runtime supervision and recovery](supervision.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.ei]: <../ei.md>
[doc:interfaces.server.isos.ei-to-eos-projection-compatibility]: <../../../api/server/isos.md#doc-interfaces-server-isos-ei-to-eos-projection-compatibility>
[doc:nodes.ei.bridge.command]: <../../node/ei/bridge/command.md>
[doc:nodes.ei.cognition.context]: <../../node/ei/cognition/context.md>
[doc:project]: <../../../../README.md>
[doc:sdk.ei.authoring]: <node-sdk.md>
[doc:sdk.ei.worker:zh]: <../../../../docs_cn/specs/core/ei/worker_cn.md>
[doc:sdk.node.graph-edges]: <../../../api/node/data-and-connections.md#doc-sdk-node-graph-edges>
<!-- doc-links:end -->
