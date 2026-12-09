# EI server interfaces

EI exposes two independent service boundaries: private owner HTTP over a Unix socket and runtime northbound WebSockets over TCP. Northbound defaults to `127.0.0.1:17001`; owner access is controlled by local filesystem permissions (socket `0600`). The current northbound listener has no token authentication; deployment controls its reachability. Interpret each protocol version independently; matching catalog types does not establish a route.

<a id="interface-modules"></a>

The private owner interface prepares and supervises EI. During a run, northbound clients exchange operator input and projections, while local owner calls handle node delivery, inference, and diagnostics.

**Setup and lifecycle.** IsOS prepares EI through the [setup exchange][doc:interfaces.server.ei.ei-setup-exchange] and supervises it through the [private control socket][doc:interfaces.server.ei.persistent-owner-control-socket].

**Runtime clients.** The [northbound WebSocket API][doc:interfaces.server.ei.northbound-websocket-api] exposes operator input, Mission state, and perception streams.

**Owner operations.** Runtime callers use the [local inference exchange][doc:interfaces.server.ei.model-inference-owner-exchange]. [Local diagnostics][doc:interfaces.server.ei.ei-local-diagnostics] report owner state.

<a id="runtime"></a><a id="runtime--northbound-websocket-api"></a><a id="doc-interfaces-server-ei-northbound-websocket-api"></a>

Managed EI exchanges use the [deployment ID][doc:design.isos.runtime.deployment-id] in `run_id` with the bound graph revision. EI session, request and execution references retain their existing scopes.

## Northbound WebSocket API

<a id="runtime--routes"></a>

## Routes

The route table lists suffixes under `/api/aether/ei`. For example, `/backend` means the full WebSocket path `/api/aether/ei/backend`. The health endpoint is `/api/aether/ei/health`.

| Route | Form | Purpose |
|---|---|---|
| `/backend` | stream | EOS connection plus compact robot/device state |
| `/chat` | command | operator hearing ingress |
| `/missions/stream` | stream | mission table projection |
| `/missions/command` | command | create or mutate pending operator missions |
| `/review` | command | review or promote mission history |
| `/context` | stream | latest bounded dynamic model context |
| `/model_io` | stream | model request, activity, and reply events |
| `/prompts` | stream | current static planner prompt |
| `/primitives` | stream | ready typed EOS primitive bindings |
| `/skills` | stream | v2 native-skill catalog and per-robot availability |
| `/skills/command` | command | exact skill lookup, start, execution lookup, and cancellation |
| `/skills/execution` | watch | ordered execution snapshots after a supplied cursor |
| `/primitive/invoke` | command | validated operator primitive invocation |
| `/perceptions` | stream | admitted observation history |
| `/perception/world/state` | stream | fused `world.snapshot@1` |
| `/perception/world/detection` | stream | semantic `detection.snapshot@1` |
| `/perception/world/asr` | stream | compact `asr.snapshot@2` |

<a id="runtime--stream-behavior"></a>

## Stream behavior

Snapshot routes send the current value on connection and then replacements when the store version changes. A source that is not ready sends `{"error":"unavailable"}` and closes with WebSocket code 1013. World snapshots retain their EOS sequence, timestamp, typed identity, and source provenance; a fleet never silently merges two robots' state.

<a id="runtime--backend-status"></a>

## Backend status

```json
{
  "backends": [{"backend": "robot-a", "connection": "up", "endpoint": "127.0.0.1:17002", "eos_robot_id": "01a...", "robot_name": "charlie", "eos_started_at": "2026-09-23T00:00:00Z", "eos_version": "3.0.0", "robot_model": "charlie-v2", "robot_description": "mobile manipulator", "robot_state": "idle", "robot_health": "ready", "estop": false, "power_pct": 82.0, "devices": [{"device_id": "gripper-0", "device_class": "gripper", "part_id": "left", "description": "left gripper", "state": "idle", "health": "ready", "primitives": ["gripper.motion"]}], "last_heartbeat_at": "2026-09-23T00:00:02Z", "consecutive_failures": 0}]
}
```

`eos_started_at`, not the stable robot ID, identifies an EOS restart. Only the listed compact body fields are public; driver/provider detail and raw telemetry remain private to EOS.

<a id="runtime--primitive-catalog"></a>

## Primitive catalog

`/primitives` projects each ready executable binding with its portable schema and deployment metadata:

```json
{
  "primitives": [{"name": "gripper.motion", "description": "Release one open or close motion", "device_description": "left workcell gripper", "version": "1.0.0", "robot_id": "robot-a", "device_id": "gripper-0", "eos_robot_id": "01a...", "operator": false, "scope": "device", "binding_kind": "direct", "health": "ready", "references": [], "absolute_frame": null, "dependencies": [], "accepted_media_types": [], "limits": {"force_n": {"minimum": 0.0, "maximum": 10.0}}, "arguments_schema": {"type": "object"}}],
  "count": 1
}
```

`version` is exact SemVer. `robot_id` is the stable configured alias, `eos_robot_id` is diagnostic provenance, and `device_id` is null only for robot-scoped bindings. The registry rejects unknown versions, unavailable bindings, invalid targets, schema violations, and out-of-range numeric arguments before egress.

<a id="runtime--native-skills"></a>

## Native skills

`/skills` publishes schema version 2 and reports availability plus validated skill metadata: configured robot alias, EOS identity, exact name/version, description, parameter/result schemas, exact primitive references, and resource templates. Transient EOS service unavailability replaces stale claims with a degraded snapshot; malformed descriptors reject the EOS generation.

`/skills/command` accepts one strict tagged request per frame. Unknown fields are rejected. `get_skill` requires `robot_id`, `name`, and `version`. `start` additionally requires a non-empty caller-generated `request_id`, object-valued `arguments`, and `timeout_s` greater than zero and no greater than 3600. `get_execution` and `cancel` require `robot_id` and `execution_id`. Successful replies contain either `descriptor` or a complete `execution`; stable failures are `invalid_json`, `invalid_request`, `robot_not_found`, `skill_not_found`, `execution_not_found`, `request_conflict`, `capacity_exhausted`, `unavailable`, `timeout`, and `internal_failure`.

```json
{
  "operation": "start",
  "robot_id": "robot-a",
  "name": "approach",
  "version": "1.2.0",
  "request_id": "ui-42",
  "arguments": {
    "distance_m": 1.5
  },
  "timeout_s": 30
}
```

An accepted start returns the complete initial execution snapshot:

```json
{
  "ok": true,
  "operation": "start",
  "descriptor": null,
  "execution": {
    "robot_id": "robot-a",
    "execution_id": "exec-1",
    "request_id": "ui-42",
    "name": "approach",
    "version": "1.2.0",
    "status": "queued",
    "sequence": 1,
    "cancellation_requested": false,
    "reason_code": null,
    "message": null,
    "result": null
  }
}
```

`/skills/execution` accepts exactly one initial `{"robot_id":"robot-a","execution_id":"...","after_sequence":4}` request. It proxies every retained complete snapshot with a greater sequence, follows live transitions, and closes after EOS closes the terminal watch. Reconnect with the last processed sequence to avoid duplicates. Disconnecting the WebSocket does not cancel execution; cancellation is explicit through `/skills/command`.

<a id="runtime--operator-primitive-invocation"></a>

## Operator primitive invocation

Send one exact target to `/primitive/invoke`:

```json
{
  "primitive": "gripper.motion",
  "robot_id": "robot-a",
  "device_id": "gripper-0",
  "arguments": {
    "action": "open"
  },
  "correlation_id": "ui-42"
}
```

A backend terminal answer is explicit:

```json
{
  "ok": true,
  "accepted": true,
  "command_id": "2aa1d76e-85b7-4fd0-8aef-8a4136b76555",
  "status": "succeeded",
  "sequence": 4,
  "result": {
    "status": "succeeded"
  },
  "reason": null,
  "reason_code": null,
  "correlation_id": "ui-42"
}
```

Only `status == "succeeded"` is success. `rejected`, `failed`, `cancelled`, `timed_out`, and `outcome_unknown` are terminal non-success states. Top-level `reason` and `reason_code` are populated only for backend admission rejection; admitted failure details remain inside `result`. Local request, target, policy, timeout, or egress failures use `ok: false` with `error` and optional `reason`.

A local execution refusal returns `ok:false`, `error:"execution_rejected"`, a rejection `reason`, and the request's `correlation_id`. This replaces the removed safety gate's `rejected_by_gate` error; callers must update comparisons. An admitted call without an EOS acknowledgement returns `egress_failed`, and a request timeout returns `timeout`.

Operator ingress uses the same registry, execution interface, command lifecycle, and EOS egress as planner actions. `[primitives].expose_operator = false` hides operator-tier primitives from this route; enabling it never makes them planner-visible.

<a id="runtime--hearing-missions-and-perception"></a>

## Hearing, missions, and perception

`/chat` accepts `{"sentence":"..."}` and appends an attributed hearing observation; it does not directly create a mission. Mission streams expose current documents, priorities, cancellations, and terminal action outcomes. The three world streams expose replaceable typed snapshots without images, audio, prompts, transcripts beyond ASR text, or provider payloads.

A successful `/chat` frame acknowledges observation admission:

```json
{
  "ok": true,
  "observation_id": "observation-1",
  "timestamp": "2026-01-01T00:00:00+00:00",
  "correlation_id": "c-1"
}
```

`/review` promotes a concluded episodic plan into reference memory. For example, send `{"plan_id":"plan-1","correlation_id":"r-1"}`; the reply reports the recorded outcome and review time:

```json
{
  "ok": true,
  "plan_id": "plan-1",
  "outcome": "succeeded",
  "reviewed_at": "2026-01-01T00:00:00+00:00",
  "correlation_id": "r-1"
}
```

An unknown plan returns `{"ok":false,"error":"plan_not_found","correlation_id":"r-1"}`. `outcome` may override the stored judgment with only `effective` or `ineffective`; `note` is an optional operator annotation.

<a id="runtime--mission-commands"></a>

## Mission commands

`/missions/command` accepts strict `create`, `update`, `priority`, and `cancel` operations. The server owns mission UUID, source, origin, planning, and execution state. Mutations require the exact mission UUID and current `expected_revision`; persistence failure is reported before publication. Stable errors include `invalid_json`, `invalid_request`, `queue_full`, `mission_not_found`, `mission_revision_conflict`, `mission_not_pending`, `mission_protected`, `mission_started`, `mission_mutation_failed`, `storage_failure`, and `internal_failure`.

For example, create a pending operator mission with one JSON frame:

```json
{
  "operation": "create",
  "order": "inspect the bay",
  "priority_band": "high",
  "correlation_id": "ui-42"
}
```

The server returns the assigned UUID and first revision:

```json
{
  "ok": true,
  "operation": "create",
  "correlation_id": "ui-42",
  "mission": {
    "mission_id": "2aa1d76e-85b7-4fd0-8aef-8a4136b76555",
    "order": "inspect the bay",
    "state": "pending",
    "priority_band": "high",
    "revision": 1
  }
}
```

To change the priority, send the assigned `mission_id`, `expected_revision:1`, and `priority_band:"urgent"` with `operation:"priority"`. A stale revision returns this error; fetch the current mission before retrying:

```json
{
  "ok": false,
  "operation": "priority",
  "correlation_id": null,
  "error": "mission_revision_conflict",
  "reason": "mission revision is 1, expected 99"
}
```

## Northbound health

The removed `/v1/sandbox` media route and its microphone/camera/speaker commands have no EI replacement. Clients use supported EOS capability contracts and explicitly configured external EOS endpoints.

`/api/aether/ei/health` is also a WebSocket: each connection receives status immediately, at default `status_frequency_hz=0.5` (every two seconds), which must be positive. This listener is not an HTTP REST API.

The health frame contains `status`, `version`, `started_at`, `uptime_seconds`, optional `correlation_id`, and `subsystems`. The EI `safety` property is removed; consumers must stop reading its former latch/admission projection. EOS-reported emergency state remains backend metadata on `/backend`, without an EI reset surface.

<a id="events"></a><a id="events--ei-local-diagnostics"></a><a id="doc-interfaces-server-ei-ei-local-diagnostics"></a>

## EI local diagnostics

[中文][doc:interfaces.server.ei.ei-local-diagnostics:zh] · [Logging design][doc:design.ei.runtime.runtime] · [First use][doc:isos.first-use]

EI writes `ei.log` and `ei.jsonl` in the concrete directory selected by the [shared launch policy][doc:design.isos.logger]. Standalone tools append to the resolved shared log root; `ISOS_LOG_DIR` explicitly selects an absolute private directory. IsOS collects bounded operational records through the private owner `/v1/logs` interface; lifecycle and health replies remain separate.

Each record has `timestamp` (RFC 3339 UTC), `level` (`debug`, `info`, `warn`, or `error`), `source`, `event_code`, and `message`. A node source is `<core>.<layer>.<group>.<node>@aether-v0.2.3`. System code uses dotted file segments, for example `ei.owner_service.py@aether-v0.2.3`. Optional fields include `run_id`, `correlation_id`, and bounded, sanitized `fields`. The JSONL record itself has no display prefix. EI redacts secrets, URLs, prompts, media, and raw payloads before writing.

The owner records worker start, unexpected exit, and Stop in the same file. A log record is diagnostic evidence, not a command or proof of physical success. A failed log write does not change the owner lifecycle reply.

<a id="setup--persistent-owner-control-socket"></a><a id="doc-interfaces-server-ei-persistent-owner-control-socket"></a>

### Persistent owner control socket

Implementation ownership is `core/system/owner_service.py` for lifecycle/state, `owner_logs.py` for diagnostics, `owner_bridge.py` for the separate data listener, and `owner_transport.py` for private Unix HTTP calls. Activation/receipt policy is `node/bridge/input/trigger_owner.py`, invoked with owner state and callbacks. These source boundaries preserve the wire routes, diagnostic source identity, run fencing and Stop semantics below.

`options` returns an empty `setting_options` list while node settings are static. `validate` and `render` validate the EI activation declarations and resolved endpoint inputs.

`ei-config owner --socket <absolute-path>` runs a persistent EI owner service on a Unix socket. Its socket file is mode `0600`; the parent directory must already exist. `GET /v1/health` needs no run request body and returns `schema_version:1`, `core:"ei"`, `setup_schema_version:3`, state `idle`, `running`, `degraded`, or `exited`, and nullable `run_id` and `revision`. Both identity fields are null while idle; a selected run retains its exact bounded ASCII run ID and lowercase 64-hex applied revision even if the worker exits. IsOS reads this small status snapshot before requesting the catalog or other inner configuration. It reattaches only when the selected identity matches its retained run receipt; mismatches are conflicts, and health alone is not Stop proof. `POST /v1/identity`, `/v1/catalog`, `/v1/options`, `/v1/validate`, and `/v1/render` accept a JSON envelope with `schema_version:1`, `core:"ei"`, and `op` matching the route. The remaining fields match the setup exchange above. Replies retain setup schema version 3. Requests, headers, and responses are bounded to 1 MiB, 8 KiB, and 4 MiB respectively. At most eight HTTP connections are handled concurrently; incomplete requests do not hold the lifecycle lock, and runtime state changes remain serialized. Reading a request, waiting for that lock and writing its reply share one ten-second transport deadline. Expiry closes the connection; an already admitted operation is not cancelled or replayed. Shutdown closes partial readers before joining their handlers. Private HTTP clients require one valid `Content-Length`, reject duplicate headers and `Transfer-Encoding`, and finish after that exact bounded body without waiting for EOF. Their configured timeout covers connect, write and response reads together.

The [shared owner contract][doc:interfaces.server.isos.owner-session] defines session fencing, setup identity, and launch inventory.

`GET /v1/logs?after=<decimal byte offset>` uses the same private socket. It returns `{schema_version:1,core:"ei",next_cursor,entries}`, where `entries` contains original local `ei.jsonl` records and `next_cursor` is a nonnegative source-byte offset. A call reads at most 64 KiB and advances only across complete newline-terminated records. An absent file returns an empty page at `0`; an offset past file length restarts at `0`. A malformed offset returns HTTP 400 `invalid_log_cursor`; a file-read failure returns HTTP 503 `owner_logs_unavailable`. The page includes all warnings and errors plus selected owner and health-worker overview information, omitting routine lower-level information. IsOS retains a bounded durable copy for later workbench readers and resumes from this owner cursor after reattachment. Logs are diagnostics, not worker health or Stop proof.

Production `POST /v1/run` accepts a transport-v1 envelope with `core:"ei"`, `op:"run"`, a bounded `run_id`, lowercase 64-hex `revision`, the owner-projected `graph`, `endpoints`, verified `packages`, and `launch:{sha256,args,env}`. EI revalidates the graph, verifies the selected `ei` worker bytes against `sha256`, and starts at most one worker per owner in its own process group. The health-only worker does not take the full runtime state lock; the owner still fences the selected run and Stop. `POST /v1/status` and `/v1/stop` require the exact run identity. Status also reports bounded `node_health` with `total`, `unavailable` and up to 32 sorted `unavailable_paths`. A live EI worker with an unavailable node reports `degraded`. Status reads cached node readiness and child liveness without calling package code or waiting for worker RPC. Stop signals and reaps the managed worker, then reports `outcome:"stopped"` and `worker_exited:true`. The owner service survives an IsOS client exit and accepts a new run after Stop, while rejecting stale prior run identities. `/v1/apply` returns 501. `POST /v1/activate` accepts numeric schema version 1, `core:"ei"`, `op:"activate"`, run ID, revision, source node, event ID, and `kind:"activate"`. It checks the active run and worker, then resolves the ordered EI path from the requested source through exactly one matching trigger and forwarder. Other source chains do not affect that selection. Shared single-source, singleton-array and `sources` wrapper forms are accepted; ambiguous successors reject. It forwards to `endpoints.eos_owner.path` supplied by Run. Success has `ok:true`, the EOS command ID, `status:"accepted"`, and the fenced run, revision, and event ID; physical completion is asynchronous. `POST /v1/result` accepts the same version and fence with `op:"result"` and `event_id`, and relays EOS's correlated `accepted`, `running`, `succeeded`, `failed`, `cancelled`, or `outcome_unknown` result; only success carries six mock joint positions. A stale run returns 409; an invalid route returns 422; an unavailable worker or uncertain EOS outcome returns 503. Stop closes admission before worker exit. EI writes local JSONL diagnostics.

The EI owner injects `ISOS_RUN_ID` from the envelope and rejects a conflicting value in `launch.env`. A completed run identity remains fenced for the service lifetime. If a worker exits unexpectedly, Stop reaps it before another run can start.

For package-contributed nodes, each verified `packages` reference supplies `id`, `version`, `path` to the IsOS package store, and optionally `payload_root` for linked package files. EI reads `release.json` from `path`, resolves `.so` libraries and external entrypoints under `payload_root` when present, and rejects path escapes or changed native digests. The catalog returns registered built-in stage types plus supported package types, explicit `port_routes`, and `bridge_adapters`. A package route is published only for local custom EI nodes with an implemented carrier; custom EI↔EOS Unix socket routes require matching owner claims and graph edges. The [node interface][doc:sdk.ei.worker.ei-activation-nodes] defines the private input and lifecycle messages.

The `ei_to_eos_edges` endpoint projection in Run contains IsOS-admitted `{source,output,target,input}` entries. EI binds only live custom source nodes to these entries and forwards their matching output through the EOS owner socket. The built-in intent-to-actuator route is excluded from this generic path.

<a id="node"></a>

## Node delivery boundary

On Linux, the first Run opens the persistent CPU data lane at `<owner-socket>.bridge`. The [shared infrastructure contract][doc:sdk.infra] owns framing, credential checks, limits, SHM ownership and fallback. This lane invokes the same input admission and preserves run/revision and route checks; it does not add a generic binary graph port.

When opening the data lane, EI may reclaim a bridge socket left by an exited owner only when it belongs to the current user, a nonblocking connection probe returns connection refused, and the filesystem entry remains unchanged. Live or saturated listeners, symlinks, non-socket entries and uncertain probe outcomes prevent the data lane from opening and preserve the path.

[Node library][doc:sdk.ei.worker.ei-activation-nodes] owns ports and hosting protocols.

The EI owner's private `POST /v1/node-input` accepts `schema_version:1`, `core:"ei"`, `op:"node-input"`, exact `run_id` and `revision`, a selected EI node path, and a JSON `data` object. It returns the node's emitted `outputs` or rejects a stale run, unavailable node, failed input, or unready node. This owner-only data path does not forward actuator commands; the built-in activation path retains owner run/path checks and EOS dispatcher admission. Declared local routes between custom EI nodes deliver outputs synchronously by matching the emitted `port` to a target input. Custom EI↔EOS Unix socket routes are accepted only when both owners claim the exact package route and the applied graph declares the matching instance edge. The EI owner receives EOS data on its private `POST /v1/input` and forwards EI output to EOS `POST /v1/input`. Each request carries `schema_version:1`, `core`, `op:"input"`, `run_id`, `revision`, target `node` and `port`, source `source_node` and `source_port`, and a bounded JSON `payload`. EI checks the exact source link before delivery and returns fenced `outputs` with `{node,output:{port,payload}}`. The built-in activation-to-actuator route continues through EI `/v1/activate` and EOS dispatcher admission.

<a id="reader_features"></a><a id="reader_features--ei-reader-identity"></a><a id="doc-interfaces-server-ei-ei-reader-identity"></a>

## EI reader identity

[中文][doc:interfaces.server.ei.ei-reader-identity:zh] · [Setup exchange](ei.md#setup) · [Pipeline][doc:design.ei.runtime.sdk]

The selected `ei-config` identity reports product `0.2.3`, graph `0.2.1`, node type `0.2`, `supported_graph_versions:["0.2.1"]`, `supported_node_type_versions:["0.2"]`, sorted graph-selectable stage types, and setup schema `3`. Direct-only cognition types appear in the catalog but are omitted from `supported_node_types` because normal graph setup rejects them. Its features include `setup-v3`, `catalog`, `custom-node-v1`, `graph-0.2-ei-projection`, `health-only-owner-v1`, `activation-owner-v1`.

The selected `ei` runtime probe reports `managed-config-v1`, `eos-gateway-client-v2`, `ei-evidence-scheduler-v1`. IsOS compares required features and selected executable bytes before Apply, Run, and Restart. A probe is read-only and cannot grant process or actuator authority.

EI rejects unsupported graph envelopes at `/graph/version`, unknown stage types, invalid placement or routing, and malformed configuration with bounded diagnostics. EOS service versions are checked as independent wire contracts.

<a id="setup"></a><a id="setup--ei-setup-exchange"></a><a id="doc-interfaces-server-ei-ei-setup-exchange"></a>

## EI setup exchange

[中文][doc:interfaces.server.ei.ei-setup-exchange:zh] · [Reader identity](ei.md#reader_features) · [Pipeline][doc:design.ei.runtime.sdk]

IsOS invokes the selected `ei-config` process with one bounded JSON request for `identity`, `catalog`, `options`, `validate`, or `render`. The managed setup envelope uses numeric `schema_version: 3` and `core: "ei"`. EI accepts an isolated `cores.ei` projection from graph format `0.2.1`. It validates registered built-in stage nodes and package-contributed EI node declarations against their registered placement, settings, ports, and implementation. Legacy health and declaration-only node types are rejected. IsOS owns saved revisions, package verification, and publication of returned files.

`values` contains the IsOS editable EI listener and gateway connection. `mode` is exactly `isos`; `server` and `gateway` use their documented strict fields. A setup error has a stable JSON Pointer `path`, `code`, and bounded `message`, with no files. The setup operation does not start the EI runtime or connect to EOS.

```json
{
  "schema_version": 3,
  "op": "identity",
  "core": "ei"
}
```

The identity reports source product version `0.2.3`, graph version `0.2.1`, node type version `0.2`, exact supported sets, setup schema version `3`, and selected features. EI's required EOS Gateway, Capability, and Skill service versions are independent wire identities.

For a valid `validate` request, EI returns no files. A rejected node returns a JSON Pointer to the exact field and a stable code; the message is diagnostic text.

```json
{
  "schema_version": 3,
  "ok": true,
  "diagnostics": [],
  "files": []
}
```

```json
{
  "schema_version": 3,
  "ok": false,
  "diagnostics": [{"path": "/graph/cores/ei/layers/cognition/groups/context/nodes/bad/node_type", "code": "unsupported_node_type_version", "message": "unsupported EI type 'ei.cognition.context.retired@v0.2'"}],
  "files": []
}
```

For a rejected EI node, both the one-shot setup command and the owner socket return the same typed diagnostic. Its `path` points to the rejected graph field, such as `/graph/cores/ei/layers/cognition/groups/intent/nodes/bad/node_type`; `code` distinguishes `unsupported_node_type_version` from `invalid_node_placement`. IsOS can record this bounded response in its setup diagnostics without relying on unadmitted owner stderr.

<a id="doc-interfaces-server-ei-model-inference-owner-exchange"></a>

## Model inference owner exchange

For an active `ei.cognition.model.infer@v0.2`, `POST /v1/node-input` accepts exactly `schema_version:1`, `core:"ei"`, `op:"node-input"`, the current `run_id` and `revision`, `node:"ei/cognition/model/<id>"`, and `data:{port,payload}`. The [node contract][doc:nodes.ei.cognition.model] owns ports/settings/lifecycle; [shared schemas][doc:types.cognition.model-inference-values] own payloads. Caller access is the private mode-0600 owner socket. Requests inherit the owner's 1 MiB transport bound.

An accepted request returns HTTP 200 with `schema_version:1`, `core:"ei"`, `ok:true`, the current run/revision and `outputs:[{port:"result",payload:<snapshot>}]`. Read the payload status: submission may still be running. Poll with the same ID to observe completion; cancellation is explicit. A stale run/revision returns HTTP 409 `run_identity_mismatch`; malformed outer node-input fields return 400 `invalid_node_input`; unknown node or nonobject data returns 422 `node_input_unavailable`; stopped node returns 503 `node_unready`; invalid payload, conflicting/unknown ID or busy inference returns 503 `node_input_failed` through the existing generic owner error boundary. No automatic resubmission follows an HTTP error. The node does not change planner or EOS admission.

## Context-chain local routing

EI accepts the shared single source, source array, and `sources`/`desired_rate_hz` input binding forms. A multi-source input requires declared `cardinality:many`; empty and duplicate sources reject. Local routes must match the declared source/output, target/input, payload type, carrier, delivery and protocol contract; cycles reject before Run. The owner delivers synchronous fanout without transactional rollback. Rate wrappers are validated configuration, not an added owner pacing guarantee. Context node inputs and activation reject with HTTP 409 `run_identity_mismatch` once Stop closes run admission, including when Stop remains unconfirmed. See [context][doc:nodes.ei.cognition.context] and [translator][doc:nodes.ei.bridge.command] for the supported graph path and proposal-only boundary.

### Compact robot session owner operations

`POST /v1/robot-input` uses `{schema_version:1,core:"ei",op:"robot-input",run_id,revision,node,port,payload}` for a live `ei.bridge.command.robot@v0.2` instance. `port` is `goal`, `start` or `stop`; payloads follow the [node contract][doc:nodes.ei.bridge.command.eibridgecommandrobotv02]. IsOS owns operator text attribution and validates the authored UI route before forwarding. Start and Stop use `model_control@v0.2` (`{request_id}`).

`POST /v1/robot-status` uses the same identity envelope with `op:"robot-status"`, omitting `port` and `payload`. Successful replies include `schema_version`, `core`, `ok:true`, `run_id`, `revision`, and `status` (state, session identity, iteration, last command or bounded error). These local operations require exact active run/revision; stopped and replaced runs reject. Session Stop is distinct from whole-run EOS Stop.

## Owner node debugging

EI uses the [shared owner-debugging contract][doc:interfaces.servers.owner-node-debugging] with `core:"ei"` and EI owner-local node paths.

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/server</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [EOS server interfaces](eos.md)
  - [IsOS server interfaces](isos.md)
  - [Verified package admission](package-admission.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.ei.runtime.runtime]: <../../specs/core/ei/supervision.md>
[doc:design.ei.runtime.sdk]: <../../specs/core/ei/node-host.md>
[doc:design.isos.logger]: <../../specs/core/isos/logs.md>
[doc:design.isos.runtime.deployment-id]: <../../specs/core/isos/deployment.md#doc-design-isos-runtime-deployment-id>
[doc:interfaces.server.ei.ei-local-diagnostics]: <ei.md#doc-interfaces-server-ei-ei-local-diagnostics>
[doc:interfaces.server.ei.ei-local-diagnostics:zh]: <../../../docs_cn/api/server/ei_cn.md#doc-interfaces-server-ei-ei-local-diagnostics>
[doc:interfaces.server.ei.ei-reader-identity:zh]: <../../../docs_cn/api/server/ei_cn.md#doc-interfaces-server-ei-ei-reader-identity>
[doc:interfaces.server.ei.ei-setup-exchange]: <ei.md#doc-interfaces-server-ei-ei-setup-exchange>
[doc:interfaces.server.ei.ei-setup-exchange:zh]: <../../../docs_cn/api/server/ei_cn.md#doc-interfaces-server-ei-ei-setup-exchange>
[doc:interfaces.server.ei.model-inference-owner-exchange]: <ei.md#doc-interfaces-server-ei-model-inference-owner-exchange>
[doc:interfaces.server.ei.northbound-websocket-api]: <ei.md#doc-interfaces-server-ei-northbound-websocket-api>
[doc:interfaces.server.ei.persistent-owner-control-socket]: <ei.md#doc-interfaces-server-ei-persistent-owner-control-socket>
[doc:interfaces.server.isos.owner-session]: <isos.md#doc-interfaces-server-isos-owner-session>
[doc:interfaces.servers.owner-node-debugging]: <isos.md#doc-interfaces-servers-owner-node-debugging>
[doc:isos.first-use]: <../../start.md>
[doc:nodes.ei.bridge.command]: <../../specs/node/ei/bridge/command.md>
[doc:nodes.ei.bridge.command.eibridgecommandrobotv02]: <../../specs/node/ei/bridge/command.md#doc-nodes-ei-bridge-command-eibridgecommandrobotv02>
[doc:nodes.ei.cognition.context]: <../../specs/node/ei/cognition/context.md>
[doc:nodes.ei.cognition.model]: <../../specs/node/ei/cognition/model.md>
[doc:sdk.ei.worker.ei-activation-nodes]: <../../specs/core/ei/worker.md#doc-sdk-ei-worker-ei-activation-nodes>
[doc:sdk.infra]: <../node/infra.md>
[doc:types.cognition.model-inference-values]: <../type/cognition.md#doc-types-cognition-model-inference-values>
<!-- doc-links:end -->
