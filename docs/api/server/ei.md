# EI server interfaces

EI exposes private owner HTTP over a Unix socket. The old standalone northbound Agent WebSocket listener is retired. Use IsOS graph inputs and node inspection for Agent operation. Owner access is controlled by local filesystem permissions.

<a id="interface-modules"></a><a id="runtime"></a><a id="runtime--northbound-websocket-api"></a><a id="doc-interfaces-server-ei-northbound-websocket-api"></a><a id="runtime--routes"></a><a id="runtime--stream-behavior"></a><a id="runtime--backend-status"></a><a id="runtime--primitive-catalog"></a><a id="runtime--native-skills"></a><a id="runtime--operator-primitive-invocation"></a><a id="runtime--hearing-missions-and-perception"></a><a id="runtime--mission-commands"></a><a id="events"></a><a id="events--ei-local-diagnostics"></a><a id="doc-interfaces-server-ei-ei-local-diagnostics"></a>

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
[doc:interfaces.server.ei.ei-local-diagnostics:zh]: <../../../docs_cn/api/server/ei_cn.md#doc-interfaces-server-ei-ei-local-diagnostics>
[doc:interfaces.server.ei.ei-reader-identity:zh]: <../../../docs_cn/api/server/ei_cn.md#doc-interfaces-server-ei-ei-reader-identity>
[doc:interfaces.server.ei.ei-setup-exchange:zh]: <../../../docs_cn/api/server/ei_cn.md#doc-interfaces-server-ei-ei-setup-exchange>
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
