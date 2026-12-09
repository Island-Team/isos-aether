# EOS server interfaces

The persistent owner uses HTTP over a private Unix socket; the optional loopback bridge provides bounded browser HTTP. Current EOS exposes no WebSocket server: graph carriers named `websocket` do not advertise an EOS WebSocket endpoint. IsOS owns the browser WebSocket and Vision relay. Retained gRPC and older control surfaces below are explicitly scoped and do not replace the current graph owner. Node port schemas belong to [EOS nodes][doc:nodes.eos]; Rust/native interfaces belong to [EOS SDK][doc:sdk.eos].

<a id="interface-modules"></a>

The selected graph and package inventory determine which workers EOS can start. The running owner exposes observations to readers and accepts command requests through Dispatcher admission.

**Setup and lifecycle.** EOS reads the [selected graph projection][doc:interfaces.server.eos.eos-configuration-projection] and reports readiness and Stop through its [owner interface][doc:interfaces.server.eos.eos-owner-lifecycle].

**Control.** [Dispatcher admission][doc:interfaces.server.eos.eos-control-admission] checks requests before device writes. The [loopback bridge][doc:interfaces.server.eos.eos-loopback-http-bridge] provides the browser HTTP path.

**Observations.** [Pool origin][doc:interfaces.server.eos.pool-origin] identifies the owner and source of retained samples. [Camera subscriptions][doc:interfaces.server.eos.camera-frame-subscription] expose admitted frames.

**Package workers.** [Package contributions][doc:interfaces.server.eos.eos-package-node-contributions] define the implementations and resource bindings that EOS can admit for a run.

<a id="configuration"></a><a id="configuration--eos-configuration-reference"></a><a id="doc-interfaces-server-eos-eos-configuration-projection"></a>

## EOS configuration projection

[中文][doc:interfaces.server.eos.eos-configuration-projection:zh] · [IsOS graph][doc:sdk.node.saved-node-instance] · [EOS lifecycle](eos.md#owner_health)

IsOS supplies EOS only the selected `cores.eos` projection of the saved graph and the exact verified package pins. EOS reads that projection without editing it. Each registered EOS type declares placement, settings, ports, capabilities, and lifecycle; instance values and typed edges select devices and routes. IsOS rejects an unknown pin or resource before launch, and EOS validates its own route and adapter semantics before reporting readiness.

A primitive output connects to exactly one compatible actuator input. Dispatcher checks the active revision, target, capability, health, limits, deadline, and Stop state before release. Camera routes are read-only. The [EOS design][doc:design.eos] describes generated files and process startup.

<a id="control"></a><a id="control--eos-control-admission"></a><a id="doc-interfaces-server-eos-eos-control-admission"></a>

## EOS control admission

> Historical contract. This interface is not implemented by the current button-to-mock-arm graph. See [arm control](eos.md#arm_control) for the active data and command path and [owner lifecycle](eos.md#owner_health) for setup, Run, Status, and Stop.

[中文][doc:interfaces.server.eos.eos-control-admission:zh] · [Historical changes][doc:versions.retired-dispatcher-docs] · [Rust skill contract][doc:sdk.eos.rust-skill-executable-contract]

The current saved graph `0.2.1` has `isos`, `ei`, and robot-bound EOS instances and uses the owner activation route in [arm control](eos.md#arm_control). The single-part `eos.dispatcher.parts.part@v0.2` node selects one typed hardware command port; multi-part `eos.dispatcher.parts.control_event@v0.2` and `eos.dispatcher.parts.control@v0.2` nodes select several within one EOS instance; each hardware node has one Dispatcher owner. The older loopback `isos.eos_dispatcher.primitive_base@v0.2` and `isos.eos_dispatcher.primitive_manipulator@v0.2` binding design is historical and not the current control route. Dispatcher remains the sole actuator admission route. Rust skill workers request primitives through the same broker; graph-authored action sequences are outside this contract.

<a id="control--loopback-api"></a>

### Loopback API

The HTTP bridge listens at `127.0.0.1:16020` and forwards bounded JSON to EOS over its private Unix socket. Requests use `POST /api/eos/v2/control` with `Content-Type: application/json`; bodies are limited to 64 KiB. Browser calls require an approved `Origin`: `http://127.0.0.1:<ISOSUI_PORT>` and `http://localhost:<ISOSUI_PORT>` (the UI port follows the API port unless configured separately), `http://127.0.0.1:<ISOS_HTTP_PORT>` (default 17000), `https://www.os-island.com`, or `https://os-island.com`. The bridge answers approved CORS/private-network preflights.

Each complete loopback HTTP request and each response write has a two-second monotonic transport deadline. Sending bytes in small fragments does not extend that deadline. The bridge allowlist excludes raw actuator, result and shutdown routes for browser and local HTTP callers. The EOS R03 private socket also rejects raw `manual`, `primitive`, `skill_execute`, `skill_result`, `dispatch`, `stop`, `manual_stop`, `cancel`, `result` and `skill_cancel` routes; internal owner-only `shutdown` remains. Every request must use the loopback bridge address.

For public `primitive_typed`, the browser supplies `header.payload_length_bytes` as a positive 1–16,384 byte compact UTF-8 payload length. The bridge parses the bounded public JSON, requires that field and a payload, rejects a declared or parsed payload length outside 1–16,384, then replaces the private header length with `serde_json`'s compact serialization length of the parsed payload before Unix IPC. The public declaration is a bounded hint rather than byte-exact proof across serializers; the private header is authoritative. The private runtime still requires an exact match with its own parsed-payload serialization and rejects malformed typed commands before Dispatcher. This bridge normalization is necessary because JavaScript and Rust render some finite JSON numbers differently, such as `0.000001` versus `1e-6`; the browser cannot use a wall-clock or string-character count to infer the private bytes. A missing, noninteger or out-of-range public length, or an absent payload, returns HTTP 400 with `{"ok":false,"error":"invalid typed request"}` before reading the grant. The bridge does not change typed payload values, graph binding, target, revision, command ID, deadline or grant checks.

<a id="typed-browser-request"></a><a id="doc-interfaces-server-eos-typed-browser-request"></a>

### Typed browser request

| Send field | JSON type / unit | Purpose, default and validation |
| --- | --- | --- |
| `op` | literal `primitive_typed` / — | Required exact operation; no default. |
| `header.data_type_id`, `data_type_version`, `codec` | strings / registered identities | Required `base_movement`, `1.0`, `json_v1` for this base slice; no defaults. |
| `header.primitive_name`, `primitive_version` | strings / primitive identity | Required exact values from the active binding; the supported base primitive is `base.velocity@1.0.0`. |
| `header.source_path`, `target_path` | strings / canonical graph node paths | Required exact active binding and its one graph-edge base target; never read from an editable target input. |
| `header.active_revision` | string / saved graph SHA-256 | Required current IsOS saved and active revision, 64 lowercase hexadecimal digits; no default. |
| `header.command_id` | string / command identity | Fresh per invocation, 1–128 UTF-8 bytes and EOS Dispatcher grammar; generate before send and retain after timeout. |
| `header.sequence` | unsigned integer / command order | Positive safe integer generated for this selected binding in the current run; no default. |
| `header.deadline_monotonic_ns` | unsigned integer / nanoseconds | EOS `time` reply plus bounded deadline duration, never browser wall time; reject a non-safe JSON integer or overflow before send. |
| `header.payload_length_bytes` | unsigned integer / UTF-8 bytes | Exact length of compact JSON serialization of the parsed payload, 1–16,384; do not use JavaScript string length for multibyte data. |
| `payload` | typed object / SI units | Exactly `body_velocity` with finite `x_m_s`, `y_m_s`, `yaw_rad_s` within active hardware limits and positive integer `valid_for_ms` within the lease limit. |

The public send contains exactly `op`, `header` and `payload`; the bridge adds the private grant after public checks. On a matching EOS `{"ok":true,"result":...}` response, use the same six-status decoder as the result reader. A missing/mismatched ID, unknown status or malformed response is a protocol error; a transport failure is submission outcome unavailable. The browser never retries a possibly accepted movement. Movement remains bound to a mock or a target qualified by the EOS stop boundary; the per-binding controls cover supported base and arm bindings.

The browser reports `payload_length_bytes` from `TextEncoder(JSON.stringify(payload))` in the public request. The EOS bridge validates the declared length and parsed payload bounds, then canonicalizes the length for its private `serde_json` runtime envelope. This preserves valid small SI values whose JavaScript and Rust compact number spellings differ.

<a id="control--r07-managed-browser-submission"></a>

### Managed browser submission

For a managed, authorized `primitive_typed` request, EOS returns a correlated `DispatchResult` with `InProgress` only after the Dispatcher has durably reserved that exact command and accepted one bounded execution slot. No new public field or operation is added. The bridge's existing two-second private I/O bound and the browser's four-second timeout apply to this acknowledgement, not to the later physical call. EOS may return a terminal result instead if validation, admission or execution finishes before the reply; the browser must honor that exact status. A transport timeout or lost acknowledgement is **submission outcome unavailable**, never an invitation to resend movement. The browser retains the generated ID and may make only the authorized, read-only `result` request under the same current IsOS run and active revision. An `InProgress` acknowledgement proves durable reservation, not actuator release or physical completion.

EOS admits at most eight managed browser movement submissions that have returned or may return `InProgress`, counting workers waiting for the release gate and workers inside an adapter call. This limit is separate from private-socket client and safety-stop capacity; a busy movement lane cannot consume the safety path. For a new ID, EOS checks the exact active binding, target, typed payload limits, grant, run, revision and current deadline before reservation, obtains a slot, and durably writes `Prepared` before acknowledging `InProgress`. It rechecks live admission at the Dispatcher release gate, durably writes `Releasing` before one adapter call, and persists one terminal `Completed`, `Failed`, `Cancelled`, `Rejected` or `OutcomeUnknown` result before releasing the slot. If all eight slots are occupied, EOS records a terminal `Rejected` result for a valid new ID **in one atomic journal insert** containing the full command signature and managed identity, `phase:Terminal`, and `accepted:false`; there is no intermediate `Prepared` record, no worker and no adapter call. The Dispatcher implements this distinct crash-safe transition as `Journal::insert_terminal_rejection`, separate from the `Prepared` insert. If it cannot persist that rejection, EOS returns `{"ok":false,"error":"movement capacity unavailable"}` without acknowledging or releasing the command. An expired deadline or invalid admission is rejected before physical release. This asynchronous path still enters the existing Dispatcher; it does not create a second actuator route or change gRPC movement semantics.

If a queued worker decides **before** `Releasing` that its deadline expired, health failed or `Closing` began, but writing the terminal result fails, the durable record remains `Prepared`. EOS fences that ID against `Releasing` and every adapter call, latches movement inhibit for the live generation, keeps its slot until a durable seal or generation exit, and makes authorized result reads and identical duplicate submissions return `{"ok":false,"error":"result unavailable"}` instead of stale `InProgress`; a duplicate never creates a worker. It retries a durable terminal `Rejected` for expiry or health rejection, or `Cancelled` for Stop, under the journal lock, with Stop's `Cancelled` winning a race. A successful seal releases the slot and makes that terminal result readable. If the generation exits before sealing, normal journal recovery converts durable `Prepared` to terminal `Cancelled` without release before readiness; failure to persist recovery fails startup.

<a id="control--r07-authorized-browser-result"></a><a id="doc-interfaces-server-eos-authorized-browser-result"></a>

### Authorized browser result

| Client field | JSON type / unit | Purpose, default and validation |
| --- | --- | --- |
| `op` | literal `result` / — | Required exact operation; no default. |
| `command_id` | string / command identity | Required exact ID from the submitted `primitive_typed` header and correlated initial EOS reply, 1–128 UTF-8 bytes; no default. |
| `active_revision` | string / saved graph SHA-256 | Required 64 lowercase hexadecimal digits copied from the current IsOS active revision; it must equal the saved graph revision at each read; no default. |
| `result.command_id` | string / command identity | Must equal the locally tracked command ID; a mismatch is a protocol error, not an outcome. |
| `result.status` | enum / — | Required exact `Completed`, `Failed`, `Cancelled`, `Rejected`, `InProgress` or `OutcomeUnknown`; unknown status is a protocol error. |
| `result.reason` | string or null / UTF-8 text | EOS-reported explanation, at most 512 UTF-8 bytes; render as text, never HTML or a control decision. |

```json
{
  "op": "result",
  "command_id": "move-1",
  "active_revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

```json
{
  "ok": true,
  "result": {
    "command_id": "move-1",
    "status": "InProgress",
    "reason": null
  }
}
```

The public result route returns HTTP `400` with `{"ok":false,"error":"invalid result request"}` for malformed or extra public keys, and HTTP `403` with the existing bridge error for a forged `authority_grant`, invalid Host or disallowed Origin. Missing or unreadable bridge grant returns HTTP `503` with `{"ok":false,"error":"operator control unavailable"}` before IPC. A private grant rejected by EOS returns HTTP `200` with `{"ok":false,"error":"operator control grant required"}`; a stale revision returns HTTP `200` with `{"ok":false,"error":"stale active revision"}`; opaque IDs return HTTP `200` with `{"ok":false,"error":"unknown command ID"}`. The bridge returns HTTP `502` with `{"ok":false,"error":"runtime unavailable"}` for private IPC transport failure. These result-route errors are bounded fixed strings; no private grant or journal data is echoed.

<a id="events"></a><a id="events--eos-local-jsonl-log-contract"></a><a id="doc-interfaces-server-eos-eos-local-jsonl-log-contract"></a>

## EOS local JSONL log contract

[中文][doc:interfaces.server.eos.eos-local-jsonl-log-contract:zh] · [EOS interfaces][doc:nodes.eos] · [Owner lifecycle](eos.md#owner_health)

EOS writes readable and structured diagnostic companions using the [shared launch log layout][doc:design.isos.logger]. IsOS supplies the concrete absolute `ISOS_LOG_DIR`, instance-specific `EOS_LOG_STEM` and resolved policy to the persistent owner, and reads operational owner pages for its log panel. Logs do not cross owner Run, Status, activation, or Stop replies. The current graph starts the owner and one arm worker; the worker applies admitted absolute joint-position targets to the mock arm.

Each UTF-8 line is one JSON object with these required fields:

| Field | Value |
| --- | --- |
| `timestamp` | UTC RFC 3339 timestamp |
| `level` | Lowercase `debug`, `info`, `warn`, or `error` |
| `source` | `eos.<layer>.<group>.<node>@aether-v0.2.3` for a node, or `eos.<source-file>@aether-v0.2.3` for a system process |
| `message` | Human-readable diagnostic text; no embedded unescaped newline |

Run-scoped records include `run_id`. The mock source is `eos.hardware.mock.arm@aether-v0.2.3`. Owner and worker system sources are `eos.aether_profile.owner@aether-v0.2.3` and `eos.aether_runtime.worker@aether-v0.2.3`. A Run or Stop failure includes the owner error code in `message`. The owner emits one worker-loss error when health or status first observes it. Logs provide diagnostics; owner lifecycle and activation replies determine readiness, command outcome, and Stop confirmation.

Retained bridge/config binaries write bounded diagnostics into this same file through `LocalCoreLog`. They do not write a second `events.jsonl` file. The current graph does not launch those binaries.

<a id="grpc"></a><a id="grpc--eos-grpc-and-owner-ipc"></a><a id="doc-interfaces-server-eos-eos-grpc-and-owner-ipc"></a>

## EOS gRPC and owner IPC

[中文][doc:interfaces.server.eos.eos-grpc-and-owner-ipc:zh] · [EOS interfaces][doc:nodes.eos]

The current owner exchanges use a private Unix socket. See [owner lifecycle](eos.md#owner_health) for setup, Run, Status, and Stop; [arm control](eos.md#arm_control) and [arm monitor](eos.md#arm_monitor) define the current data routes.

<a id="doc-interfaces-server-eos-grpc-r02-frozen-rust-subset"></a><a id="grpc--r02-frozen-rust-subset"></a><a id="doc-interfaces-server-eos-grpc-r03-governed-actuator-admission-target-contract"></a><a id="grpc--r03-governed-actuator-admission-target-contract"></a>

The public gRPC gateway is unavailable in the current EOS runtime.

<a id="node_contributions"></a><a id="node_contributions--eos-package-node-contributions"></a><a id="doc-interfaces-server-eos-eos-package-node-contributions"></a>

## EOS package node contributions

> Saved graph `0.2.1` uses this registry at EOS setup and Run; EOS receives its owner-local projection in format `0.2.1`. The built-in demo joint-position skill and contributed native nodes use the Linux ABI below; the mock-arm actuator remains an EOS adapter.

[中文][doc:interfaces.server.eos.eos-package-node-contributions:zh] · [Unified hardware profile][doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary] · [Historical changes][doc:versions.retired-dispatcher-docs]

Native callbacks, worker tables and the reserved command acknowledgement are defined in the [SDK native-worker contract][doc:sdk.eos.native-callbacks-and-worker-interface].

For package schemas `0.2.0`, `0.2.1`, and `0.2.2`, `node_contributions.libraries` binds a safe package-relative `.so` path to its SHA-256 digest. EOS resolves the path under the verified package payload (including a verified local link), checks containment and bytes, and rejects duplicate type or library IDs. An EOS type declares `implementation.kind` as `native_plugin` with a declared library and an [ABI supported by EOS][doc:sdk.native], or `external` with interface, version `1`, and lifecycle adapter. The owner setup uses schema `3` and publishes its accepted `port_routes` and `bridge_adapters` with the catalog.

At Run, IsOS supplies `endpoints.package_services` keyed by the exact graph node path. Each entry carries an exact package `{id,version}`, `service_instance`, absolute private `socket_path`, nonempty `service_generation`, and SHA-256 `config_digest`. EOS checks the package pin and instance against the saved node before injecting the endpoint into the worker instance. A graph-authored endpoint or generation is rejected. The owner-only `POST /v1/command` accepts `{schema_version:1,core:"eos",op:"command",run_id,revision,node,port,dispatcher,part_port,command_id,payload}` for a declared actuator port, including the built-in mock. `dispatcher` is its canonical `eos/dispatcher/parts/<id>` path and `part_port` must match that port’s declared owner. `command_id` is a 1–128 character run-scoped identifier using letters, digits, `.`, `_`, and `-`; repeated IDs are deduplicated and conflicting payloads reject. Fenced exchanges reuse the exact catalog admitted at Run; command callers do not resend package paths. It validates the typed payload, checks base frame and arm joint dimensions against the applied node, and routes it through the run's Dispatcher.

An admitted hardware service call enters the same command path through the private owner operation `POST /v1/debug-endpoint`. EOS resolves the endpoint, hardware input and Dispatcher part from the applied instance and checks the host monotonic deadline before releasing the command. The response wraps the [Dispatcher receipt][doc:types.hardware.command-receipt] in `result`. The outer `status` is `succeeded`, `failed`, or `outcome_unknown`. An uncertain receipt has `outcome:"unknown"`. Outer `ok:true` indicates that the service returned a receipt. Read `result.ok` for the command result. Deployment Stop closes admission.

The owner accepts input at `/v1/input` with `source_node`, `source_port`, `node`, `port`, and `payload`, checks the exact authored input link and typed payload, and admits only declared EI or IsOS source nodes; EOS-local worker links are owner-managed. For declared EOS→EI edges, it forwards emitted payloads to the EI owner's `/v1/input` with the source and target paths and the same run and revision.

Setup validation and Run use the same execution admission check. EOS compiles a route plan from the validated projection and registered `port_routes`: each executable EOS-local link retains its exact source node, output, target node, input, and data type. Declaration-only links stay out of the executable plan. The six-node mock-arm projection contains the interface → skill → Dispatcher → hardware command chain, a zero-input observer, and an independent status pool; its mock nodes stay on the mock worker, contributed native nodes and service adapters are hosted by the native worker, and `camera_flow` is an owner bridge. A mixed graph is admitted only when the complete demo chain remains intact and every added executable local link has a registered route. The mock worker exposes only `arm_observer/observation` to other hosts and has no generic ingress from native nodes or owner bridges. An unregistered route, command link outside the fixed demo Dispatcher chain, unsupported cross-host transport or demo ingress or output, partial demo chain, unavailable implementation, or contributed actuator without dispatcher integration receives an `unsupported_execution` diagnostic before Apply or Run. Package service nodes remain dependencies of the native worker rather than independent graph-routing hosts.

The owner starts both workers under one run identity, requires both to become ready, and delivers the mock observer's typed output along exact admitted links to the native worker. The current v2 service ABI supports observation and command callbacks but has no typed input callback, so a v2 service can produce an observation for a v1 software consumer; it cannot itself consume a typed software input. The existing node-keyed v2 package-service handoff and legacy single-process EOS handoff remain distinct.

IsOS installs or links Aether packages and owns the applied graph. A package release may contribute registered node types and node sets; IsOS verifies the release and writes a derived, read-only node-type sidecar for EOS. EOS reads the graph and sidecar without changing either. This JSON interface is the EOS-specific node IDL; it describes identities, placement, settings, and typed ports, while hardware samples and commands remain Rust values inside EOS. The example below uses current registered node identities and typed ports.

Node type, setting, port and sidecar definitions belong to [node contributions][doc:sdk.eos].

<a id="owner_health"></a><a id="owner_health--eos-owner-lifecycle"></a><a id="doc-interfaces-server-eos-eos-owner-lifecycle"></a>

## EOS owner lifecycle

On Linux, a Run opens the sibling `<owner-socket>.bridge` for admitted owner input over persistent CPU socket/SHM frames. See the [shared infrastructure contract][doc:sdk.infra] for the exact transport and Stop boundary. Lifecycle control keeps its existing socket; transport acceptance grants no Dispatcher authority.

[中文][doc:interfaces.server.eos.eos-owner-lifecycle:zh] · [EOS interfaces][doc:nodes.eos] · [Arm control](eos.md#arm_control)

The persistent `aether-profile owner --socket <absolute-path>` process owns EOS setup and its direct `aether-runtime` worker child. IsOS connects over a private Unix socket. The owner can survive an IsOS process exit. Both owner and worker produce local JSONL records under the supplied absolute `ISOS_LOG_DIR`; a worker loss emits one error record when observed. IsOS first reads the owner's small `GET /v1/health` reply and checks its run identity before asking for setup catalogs or other inner configuration.

The [shared owner contract][doc:interfaces.server.isos.owner-session] defines session fencing, setup identity, and launch inventory.

<a id="owner_health--setup-and-graph-projection"></a>

### Setup and graph projection

The owner transport uses schema version `1`. Setup requests use `POST /v1/identity`, `/v1/catalog`, `/v1/options`, `/v1/validate`, and `/v1/render` with `core:"eos"` and matching `op`; setup replies use schema version `3`. The graph projection has format `0.2.1` and one `cores.eos` entry. The catalog contains the six live demo nodes and their registered payload types described in [arm control](eos.md#arm_control) and [arm monitor](eos.md#arm_monitor). Removed health wrappers and `topology_link` are rejected as unknown types.

<a id="owner_health--run-status-and-stop"></a>

### Run, Status, and Stop

`POST /v1/run` requires `{schema_version:1,core:"eos",op:"run",run_id,revision,graph,launch}`. `run_id` is a bounded ASCII identifier and `revision` is a 64-character hexadecimal digest. The launch SHA-256 must match the sibling `aether-runtime` executable; args and env are empty. The owner starts `aether-runtime --serve <private-socket> --run-id <id> --revision <digest> --joint-limit <rad> --source-node <path> --joint-names <csv> --sample-interval-ms <ms> --freshness-timeout-ms <ms>` and waits for readiness. A run conflict fails closed.

For an admitted graph containing the complete mock-arm chain and native or package nodes, Run starts the native graph worker and a separate mock-arm worker under the same run ID and revision. Both workers must report ready before Run succeeds. Activation, result lookup, and monitoring go to the mock worker; native input, observation, vision, and package adapter calls go to the native worker. The owner polls the mock observer every 20 ms through its fenced `observe_output` exchange and delivers the latest typed sample only along exact admitted observation links into the native worker. Monitor and explicit observation reads may also trigger delivery; repeated sample sequences are skipped. This is latest-sample delivery rather than lossless streaming: when the mock sequence jumps, `observation_samples_skipped` in Status and health counts the missed sequences and the owner writes a run-scoped warning for the first gap and each additional 100 skipped samples. A caller cannot inject a payload through one of those owner-managed links with `/v1/input`. Cross-worker delivery is bounded to 256 outputs; native graph routing also caps cumulative queued and emitted bytes at 24 MiB each. A stale response, invalid payload, or delivery failure marks the run failed until Stop.

`POST /v1/status`, `POST /v1/monitor`, and `POST /v1/stop` require the same identity envelope. Monitor returns the latest run-fenced observation without actuating; see [arm monitor](eos.md#arm_monitor). Status and GET health preserve the live worker’s `ready`, `degraded`, or `stale` state; Status reports `mock_hardware:"failed"` after child loss. A degraded or stale worker stays available for read-only monitoring while movement admission fails closed. Stop closes admission, requests child exit, waits, and reaps it. If exit or socket cleanup cannot be confirmed, Stop returns `ok:false` and retains the run identity for retry. The child receives a parent-death signal if the owner crashes. Requests over 1 MiB, malformed HTTP, and unsupported operations fail closed.

One independent intake thread buffers at most 16 incomplete HTTP requests and at most 16 complete requests awaiting the serialized lifecycle actor. Reception continues during a running lifecycle operation; waiting for dispatch does not consume the reception deadline. Each incomplete request has a two-second monotonic reception deadline, an 8 KiB header bound and the existing 1 MiB body bound; incomplete or trickled clients cannot delay a complete health or Stop request. Capacity exhaustion closes new connections without dispatch. Expired reception returns HTTP 408 with `request_timeout` when the peer can receive the small error. Each direct reply also has one two-second write deadline, so a slow reader cannot extend it indefinitely. Only complete, validated HTTP framing reaches owner dispatch; the existing run, revision and Dispatcher checks still apply.

For a saved `eos.dispatcher.parts.control_event@v0.2`, `eos.dispatcher.parts.control@v0.2`, or `eos.dispatcher.parts.part@v0.2` node, IsOS sends the selected EOS owner `{schema_version:1,core:"eos",op:"stop_dispatcher",run_id,revision,dispatcher:"eos/dispatcher/parts/<id>"}`. The path is local to that owner; IsOS first verifies the corresponding five-part saved node path. The owner closes that Dispatcher's admission child and sends `stop_parts` to its shared native worker for only the hardware nodes bound to that Dispatcher. The reply includes `schema_version:1`, `core:"eos"`, `ok`, `state` (`stopped` or `stop_uncertain`), `run_id`, `revision`, the local `dispatcher` path, and `stopped_parts` (local hardware node paths). A failed admission close or part Stop makes `ok:false` and `state:"stop_uncertain"`; other Dispatchers remain live. Missing or invalid dispatcher identity returns `dispatcher_path_required` or `dispatcher_path_invalid`; an unavailable Dispatcher returns `dispatcher_unavailable`.

An explicit-part command to the EOS owner carries `op:"command"`, the exact `run_id` and `revision`, local hardware `node` and command input `port`, typed `payload`, `command_id`, local `dispatcher:"eos/dispatcher/parts/<id>"`, and named `part_port`. The owner verifies that this Dispatcher claims that hardware node and that `part_port` names the selected hardware input's derived Dispatcher port. A missing or mismatched explicit identity returns `ok:false,error:"dispatcher_part_identity_mismatch"` without release. The result echoes `schema_version:1`, `core:"eos"`, `ok`, `run_id`, `revision`, `dispatcher`, `part_port`, `command_id`, `outcome`, and `error`. Each Dispatcher uses its own admission child and durable journal; the native hardware adapter worker remains shared within one EOS owner, so losing it can affect all Dispatchers in that instance.

For a single-part node, `part_port` is always `command`; `node` and `port` still identify its selected hardware input. The request payload follows the part node's configured input representation, including delta mode, rather than always the hardware output representation. See the [part-node settings][doc:nodes.eos.dispatcher] and [joint delta payload][doc:types.hardware.jointdeltacommandv02]. Duplicate identity checks use the original payload before conversion; a repeated increment is not applied twice. Unsupported mode/hardware combinations reject setup. Existing multi-part node requests keep their current payload meanings.

`GET /v1/health` needs no run request body and returns `schema_version:1`, `core:"eos"`, `setup_schema_version:3`, `state`, and nullable `run_id` and `revision`. Both identity fields are null while idle; a selected run keeps its exact fields even when a worker exits or health degrades. `run_id` is a bounded ASCII identifier and `revision` is the lowercase 64-hex applied graph digest. IsOS may reattach only when both non-null values match its retained run receipt; an unexpected identity is a conflict, not permission to replace or stop that run. Health is a quick owner and identity snapshot; worker detail and Stop proof still require fenced Status and Stop.

<a id="owner_health--owner-diagnostic-page"></a>

### Owner diagnostic page

IsOS reads `GET /v1/logs?after=<decimal byte offset>` on the same private socket after the health probe and during operation. The response is `{schema_version:1,core:"eos",next_cursor,entries}`. `next_cursor` is a nonnegative byte offset into the owner's append-only `eos.jsonl`; `entries` contains original JSONL objects. At most 64 KiB of source bytes are read per call, and the cursor advances only past complete newline-terminated records. An absent file returns an empty page with cursor `0`; an offset past the current file length restarts at `0`. A malformed offset returns HTTP 400 with `invalid_log_cursor`, and an unreadable file returns HTTP 503 with `owner_logs_unavailable`.

The page includes all warning and error records and selected owner, Run, and health-worker information records. It omits routine low-level information. IsOS keeps a bounded, durable copy for later workbench connections; the owner file remains the source for replay after IsOS reattaches. A log page is diagnostic data and never substitutes for fenced Status or Stop proof.

In a mixed run, Status and health require both worker children to remain reachable and report the mock worker state in `mock_hardware`; loss of either worker reports a failed run. Stop closes Dispatcher admission, obtains the mock-arm Stop proof, obtains the native worker Stop proof, and only then stops selected package service children. A missing proof returns `stop_uncertain` and keeps the run fenced for retry.

Exact typed links between package nodes hosted by the native graph worker execute within that worker. The owner retains the existing IsOS-selected package pins and service handoffs; a package adapter cannot open a new actuator route through a graph link.

For each selected v2 service node, Run derives the expected service generation from the run ID, revision, package pin, and service instance, then sends the IsOS framed `health` request to its verified handoff socket for the selected `device_id`. Readiness requires an accepted reply with that generation and the `strict-socket-v1` feature. A missing socket or stale reply rejects Run as `service_not_ready` or `service_generation_mismatch`. Status and GET health repeat these probes within one 500 ms aggregate deadline, deduplicating nodes that share a service device; service loss or a failed native observation route latches the run as `failed` until Stop. This applies to every selected service node, including software nodes with a service handoff.

<a id="package_observer"></a><a id="package_observer--package-observer-runtime"></a><a id="doc-interfaces-server-eos-package-observer-runtime"></a>

## Package observer runtime

[中文][doc:interfaces.server.eos.package-observer-runtime:zh] · [EOS interfaces][doc:nodes.eos] · [General hardware][doc:sdk.eos.hardware.general-eos-hardware-declarations]

This page defines the older v1 observation-only package process path. The current v2 service command and Stop boundary is in [node contributions](eos.md#node_contributions) and [general hardware][doc:sdk.eos.hardware.general-eos-hardware-declarations]. EOS may run a verified, observation-only package process as its direct child. IsOS supplies one exact process handoff and the selected adapter shared library. EOS rechecks their digests, binds a private Unix socket, expands only the declared argument placeholders, and starts the process before loading the adapter into its native node worker. The graph must contain the selected process node and camera node using the same adapter family. For this v1 path, base and manipulator package movement is unavailable; the v2 service path has its own Dispatcher and Stop proof.

The private owner route `POST /v1/observe` accepts schema 1, core `eos`, op `observe`, the active run ID and revision, and a declared camera node path. The native adapter receives `{"op":"observe"}`. EOS accepts only outputs on declared ports whose payloads match the registered data schema. It forwards declared EOS to EI edges. Unknown nodes, stale runs, changed bytes, invalid ports or payloads fail closed. `aether-runtime --probe-adapter <absolute .so>` checks the `isos_node_v1` table and required callbacks in a separate process; it does not start hardware.

EOS binds the process, adapter family, and camera node to the same exact package ID and version. It rechecks each selected sidecar against the installed receipt at Run. A failed worker readiness check rolls back both children; uncertain cleanup returns `stop_uncertain`. Image payloads use the default recommendation unless a larger finite bound is explicitly admitted; native input/output workspaces and owner aggregate reply/decode limits follow the compiled output plan. The complete memory reservation must fit the configured EOS budget. Other registered payload types retain their exact descriptor ceilings. See [image payloads][doc:types.hardware] and [pool resource sizing][doc:sdk.eos.pools].

Stop first requires every native adapter's `stop()` success and worker exit, then terminates and reaps the direct package child process group. EOS reports `stop_uncertain` if either proof fails. The observation-only adapter's `stop()` proves sampling has quiesced; actuator packages require a separate owner-specific physical Stop receipt before they can run.

The built-in camera type permits `rgb8` and `jpeg` capabilities. A package instance advertises the encoding it actually emits; EOS checks the `image_frame@v0.2` payload schema at the owner boundary.

<a id="package_process"></a><a id="package_process--owner-package-process-handoff"></a><a id="doc-interfaces-server-eos-owner-package-process-handoff"></a>

## Owner package process handoff

[中文][doc:interfaces.server.eos.owner-package-process-handoff:zh] · [Interface catalog][doc:nodes.eos] · [IsOS process contract][doc:sdk.package.generic-process-contribution] · [JSONL events](eos.md#events)

A package process is a registered `<core>.process.<group>.<node>@v0.2` type placed under the same core's `process` layer. The instance selects an exact `node.package` pin. IsOS verifies the release, contained executable, resource descriptors, and selected resource IDs before creating the run-bound `isos.package-process@v1` handoff. The selected owner must advertise and implement the named lifecycle adapter. An executable file alone does not grant launch authority.

The handoff includes the owning core, node path and type, exact package pin, verified entrypoint and resource paths, lifecycle adapter, run ID, saved graph revision, release digest, and payload digest. The owner revalidates its inputs, supervises its direct child, and reports readiness only after live health proof. Unknown fields, changed bytes, unsupported adapters, and cross-owner placements fail before launch. The common wire shape is defined by the [IsOS handoff contract][doc:interfaces.server.isos.bound-package-process-handoff].

EOS closes actuator admission and obtains Stop proof before terminating an EOS-owned child. IsOS accepts a confirmed Stop only after the selected owner proof and direct-child exit agree. Missing or uncertain proof remains an unknown terminal outcome. Package child stdout and stderr are diagnostic output; bounded owner events carry authoritative run identity.

<a id="reader_features"></a><a id="reader_features--eos-reader-identity"></a><a id="doc-interfaces-server-eos-eos-reader-identity"></a>

## EOS reader identity

[中文][doc:interfaces.server.eos.eos-reader-identity:zh] · [Setup](eos.md#setup_v1) · [Owner lifecycle](eos.md#owner_health)

IsOS probes the selected EOS executable before Apply. `aether-profile --capabilities` reports source package version `0.2.3`, owner projection graph format `0.2.1`, and node type version `0.2`. The current four-node demo control chain uses:

- `eos.interface.ingress.trigger@v0.2`
- `eos.skill.demo.joint_position@v0.2`
- `eos.dispatcher.parts.control_event@v0.2` and `eos.dispatcher.parts.control@v0.2` (multi-part control; the former mock-specific delta dispatcher is no longer registered)
- `eos.hardware.mock.arm@v0.2`

The `binary` is `aether-profile`; features are `catalog`, `setup-v3`, `arm-activation-owner`, and `validate-file`. The catalog also provides `button_activation@v0.2` and `joint_position_command@v0.2` data types. Live health and activation results come from the [owner lifecycle](eos.md#owner_health) and [arm control](eos.md#arm_control).

`aether-profile validate --file <graph> [--node-types <verified-sidecar>]...` reads an EOS-only graph `0.2.1` JSON projection (at most 1 MiB), checks it against the merged registry, and applies the same executable-mode admission as setup and Run. It exits successfully without output only for an executable graph. A parse, type, topology, or unavailable-runtime error exits unsuccessfully with a diagnostic on stderr; it never starts a worker. IsOS supplies repeatable verified sidecar paths when needed.

<a id="setup_v1"></a><a id="setup_v1--eos-setup-exchange"></a><a id="doc-interfaces-server-eos-eos-setup-exchange"></a>

## EOS setup exchange

[中文][doc:interfaces.server.eos.eos-setup-exchange:zh] · [Owner lifecycle](eos.md#owner_health) · [EOS interfaces][doc:nodes.eos]

IsOS calls the persistent EOS owner over an owner-private Unix socket. The transport envelope uses `schema_version: 1`, `core: "eos"`, and an `op` matching `POST /v1/<op>`. Setup replies use schema version `3`; transport, setup, graph, and node type versions are independent. The one-shot `aether-profile setup --json` accepts the same setup content with schema version `3`.

<a id="setup_v1--operations"></a>

### Operations

`catalog.direct_only_types` lists EOS types with direct test handlers but no graph worker integration. These types are absent from `identity.supported_node_types`. A graph selecting one fails `validate` with `unsupported_execution` and a reason beginning `isolated_node_graph_runtime_unavailable`. The [isolated library contract][doc:sdk.eos.library.isolated-eos-node-library] defines their direct Rust API and the owner services still needed for runtime wiring.

`identity` returns product and supported graph and node type versions. `catalog` returns the built-in demo types and selected package contributions. `options` reads the incomplete EOS draft and returns one graph-scoped `adapter.type` group per registered hardware node, including package-contributed nodes. Each choice must match the node's exact package pin and device kind; it is available only when the EOS implementation is compiled or its verified library can load. An unselected adapter remains null; options do not make the draft runnable. `validate` checks the EOS-only graph projection and returns diagnostics without files. `render` additionally returns a validated `eos/graph.json` file for IsOS to publish atomically after checking the saved revision again. The one-shot command and persistent owner both load only the package sidecars named by the request's exact IsOS-verified `packages` references before type admission; an identity, payload-root, or contribution mismatch fails setup. Setup never launches a worker.

```json
{
  "schema_version": 1,
  "core": "eos",
  "op": "validate",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "graph": {
    "version": "0.2.1",
    "robot": {
      "id": "robot",
      "name": "Robot"
    },
    "cores": {
      "eos": {
        "layers": {
          "interface": {
            "groups": {
              "ingress": {
                "nodes": {}
              }
            }
          }
        }
      }
    }
  },
  "endpoints": {},
  "packages": []
}
```

The example shows the envelope shape; a valid graph needs at least one registered EOS node in each present group. The projection contains only `cores.eos`; its declared cross-core input may name an EI source admitted by IsOS. Invalid graph versions, missing EOS layers, unknown types, malformed settings, and incompatible local links return `ok:false`, bounded diagnostics, and no files. Requests and responses are limited to 1 MiB and 4 MiB respectively. The [owner lifecycle contract](eos.md#owner_health) defines Run, Status, Stop, and health.

A valid `validate` request returns an empty file list. For a malformed request, the diagnostic identifies the rejected field and code; EOS does not render a partial graph.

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
  "diagnostics": [{"path": "request", "code": "invalid_json", "message": "setup request is not JSON"}],
  "files": []
}
```

An absent registered required input is reported by IsOS as a warning. EOS validates connected edges and requires a supported executable mock-arm topology before Run. The mock worker may run with disconnected inputs, but its owner rejects activation until the complete declared command chain is connected and serves monitor reads through the separately configured observer and status pool. A missing edge never creates an implicit actuator route.

<a id="pool_read"></a>

## Private resource reads

The EOS owner/worker private exchange accepts `pool_read` for a selected EOS node's declared resource. The caller is the trusted node host over its private owner/worker Unix socket; this is not an external-core or browser pool endpoint. External consumers use an admitted [typed export node][doc:sdk.eos.pools] and graph transport. Publication uses owner-controlled producer handles; a client cannot create a pool or select a raw memory address.

The request carries the existing `run_id` and `revision` fence, `node` (owner-local declared consumer path), `resource` (its declared binding name), and `method` (`latest`, `newer` or `history`; default `latest`). `newer` requires an `after` cursor. `history` also requires positive `max_samples` and `max_bytes`, bounded by retention and consumer capacity. The cursor has `robot`, `eos`, `revision`, `run_id`, `pool`, and `generation` strings plus nonnegative `epoch` and `sequence` integers. A broker restart rotates `generation`, even within the same run. After a restart or when upgrading from a cursor without `generation`, get a fresh cursor with `latest`. An `after` cursor preserves the exact identity returned by a previous read; it must not be reconstructed from sensor sequence or reused across EOS instances, producer epochs or runs. The binding's `selection` chooses automatic scheduling behavior; explicit private reads may use any of the three methods within the same resource grant, freshness, retention and quota limits.

A successful latest/newer response has `ok: true`, the active `run_id` and `revision`, and `sample` containing `payload`, `cursor`, `type_id`, `source_node` and `source_port`. A history response places ordered entries with that same shape under `sample.samples`. Domain payloads remain unchanged and are validated against their exact registered schema. Private replies use owned JSON copies and never send mappings, descriptors or borrow handles to callers. These copies remain charged during the host operation.

<a id="doc-interfaces-server-eos-pool-origin"></a>

Each sample entry also carries `origin`. Its `run_id`, `robot`, `eos`, `node`, `port`, `pool`, `generation`, `epoch` and `sequence` identify the first retained publication. The broker allocates a fresh foundation ID for `generation` at startup, so restarting it within the same run cannot reuse the sample reference when the epoch and sequence reset. Within the broker, aliases preserve this origin even when each destination assigns a separate cursor. `source_clock` and `source_time_ns` retain the source clock domain and timestamp when available. Use the destination `cursor` for subsequent reads.

Private `newer` reads poll without blocking the serialized owner/worker control lane; no newer publication returns `pool_NoNewSample`. The broker's independent task API supports actual cancellable waiting with an absolute deadline. Unknown resources, foreign run/revision/cursor, invalid method/limits, missing history, stale or invalid data, producer loss, cancelled work and exhausted quotas return bounded errors and no fabricated sample. Stop rejects reads and wakes independent waiters. Borrow acquisition, deadline expiry, quarantine and isolated-worker recovery belong to the [core pool runtime][doc:design.eos.pools].

The `vision_subscribe` owner ticket additionally identifies its admitted `source_port`; absent legacy values mean `frame`. The IsOS relay forwards that exact value to the native worker, so a typed pool export's `data` output can feed the existing Vision stream. A degraded consumer does not by itself invalidate another declared Vision source; reads still require a known active run/revision and a live, admitted source. Stopping or replaced runs reject.

<a id="arm_control"></a><a id="arm_control--eos-demo-arm-activation"></a><a id="doc-interfaces-server-eos-eos-demo-arm-activation"></a>

## EOS demo arm activation

[中文][doc:interfaces.server.eos.eos-demo-arm-activation:zh] · [EOS interfaces][doc:nodes.eos] · [Hardware design][doc:design.eos.hardware]

<a id="arm_control--overview"></a>
**Overview:**

EI calls the EOS owner on its private Unix socket with `POST /v1/activate`. The owner verifies the active run and asks its direct worker child to prepare the skill target, then submits that target through the selected Dispatcher. A worker configured with a Dispatcher admission token rejects direct `activate` requests with `dispatcher_admission_required` before reserving or queuing movement. The EOS interface node passes the activation to the built-in demo skill; the skill emits a standard absolute joint-position target to Dispatcher; Dispatcher admits it to the mock arm adapter. No browser or package backend can call the adapter directly.

<a id="arm_control--authentication"></a>
**Authentication:**

The owner socket is local and mode `0600`. IsOS controls launch, run ID, revision, and the EI-to-EOS connection. The EOS owner requires the exact active run ID and revision. The worker socket is also local and mode `0600`. Stop closes admission before child exit.

<a id="arm_control--interfaces"></a>
**Interfaces:**

The [button node][doc:nodes.isos.ui.input] owns the activation payload. The demo skill computes a small target from current joint state, then emits the [standard joint-position command][doc:types.hardware.jointpositioncommandv02] on `command`. The starter part node's `command` input/output in direct mode, the mock arm's `command` input, and package manipulators all use `joint_position_command@v0.2`. Control payloads contain joint names and absolute positions, not `joint_deltas_rad`. The mock adapter checks its six declared joints and graph position limits, capped at 3.14 rad. Sampling, command deduplication, and Stop admission are independent of the button source.

The starter nodes are `eos.interface.ingress.trigger@v0.2`, `eos.skill.demo.joint_position@v0.2`, `eos.dispatcher.parts.part@v0.2`, and `eos.hardware.mock.arm@v0.2`. Their [node contracts][doc:nodes.eos.dispatcher] own ports, fields, and examples. This API page defines owner exchanges; direct standard commands use `/v1/command`, while activation supplies the demonstration ingress.

<a id="arm_control--routes"></a>
**Routes:**

<a id="arm_control--post-v1activate"></a>

### POST /v1/activate

EI sends a JSON body with exact fields `schema_version` (`1`), `core` (`eos`), `op` (`activate`), `run_id`, `revision` (64 lowercase hexadecimal characters), `source_node` (`isos/ui/button/<id>`, with a 1–48 character ASCII ID), `event_id`, and `kind` (`activate`). EOS trusts EI to admit the source against the full graph and checks that it remains a canonical IsOS button path. Unknown or malformed fields are rejected. Each event ID is synchronously reserved in the run journal before `accepted` returns; one executor then performs movement. Repeating an ID in the same run returns the same acceptance receipt and does not move again. The response uses HTTP 200 on success and 422 on rejection. Transport uncertainty is reported as `outcome_unknown` and must not trigger an automatic retry with a new event ID.

```json
{
  "schema_version": 1,
  "core": "eos",
  "op": "activate",
  "run_id": "run_1",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "source_node": "isos/ui/button/trigger",
  "event_id": "click-1",
  "kind": "activate"
}
```

```json
{
  "schema_version": 1,
  "core": "eos",
  "ok": true,
  "run_id": "run_1",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "event_id": "click-1",
  "command_id": "arm-click-1",
  "status": "accepted"
}
```

For example, a request fenced to an old run is rejected without a command:

```json
{
  "schema_version": 1,
  "core": "eos",
  "ok": false,
  "error": "stale_or_missing_run"
}
```

Rejected requests have `ok:false` and an `error` code: `invalid_run_identity`, `stale_or_missing_run`, `invalid_activation`, `worker_unavailable`, `outcome_unknown`, `joint_limit`, or `event_capacity`. The resulting joint array is absent on rejection. The worker keeps at most 4096 reserved event IDs per run; when full, it still accepts duplicate known IDs and rejects new IDs without movement. The owner returns `503` for an unavailable worker or uncertain worker outcome, `404` for unknown routes, and `413` for bodies over 1 MiB; the worker limits forwarded messages to 4 KiB. This v1 route and the node/data `@v0.2` identities version independently.

<a id="arm_control--post-v1result"></a>

### POST /v1/result

```json
{
  "schema_version": 1,
  "core": "eos",
  "op": "result",
  "run_id": "run_1",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "event_id": "click-1"
}
```

A completed result after the initial all-zero joint positions is:

```json
{
  "schema_version": 1,
  "core": "eos",
  "ok": true,
  "run_id": "run_1",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "event_id": "click-1",
  "command_id": "arm-click-1",
  "status": "succeeded",
  "joint_positions_rad": [0.05, -0.04, 0.03, -0.02, 0.01, -0.01]
}
```

EI reads a correlated result with exactly `schema_version` (`1`), `core` (`eos`), `op` (`result`), the current `run_id`, `revision`, and `event_id`. A successful reply includes those identities, `command_id`, and `status`: `accepted`, `running`, `succeeded`, `failed`, `cancelled`, or `outcome_unknown`. Only `succeeded` carries `joint_positions_rad`. An unknown ID returns `event_not_found`; Stop or an old run returns `stale_or_missing_run`. EOS monitoring samples independently of result reads, and slow readers get the latest observation.

If the worker exits, the owner reads the run journal for `/v1/result`. A reservation or running record without a terminal record reports `outcome_unknown`. On restart with the same run journal, the worker restores terminal records and positions, marks interrupted commands uncertain, and withholds further movement when any interrupted outcome is uncertain. The executor queue is bounded by the 4096-event run limit; duplicate IDs do not enter it again.

<a id="arm_monitor"></a><a id="arm_monitor--eos-mock-arm-observation"></a><a id="doc-interfaces-server-eos-eos-mock-arm-observation"></a>

## EOS mock arm observation

[中文][doc:interfaces.server.eos.eos-mock-arm-observation:zh] · [EOS interfaces][doc:nodes.eos] · [Arm control](#arm_control)

The applied EOS projection declares a zero-input `eos.hardware.mock.arm_observer@v0.2` source and a read-only `eos.hardware.status.pool@v0.2` node. The pool selects that source's `observation` port through its settings and holds the latest validated `arm_monitor_state@v0.2` sample. A consumer reads the pool independently of graph return edges and command results. The [status-pool node contract][doc:nodes.eos.hardware] defines its ports, settings, and freshness behavior.

The observer is a read-only software node in the EOS hardware layer. It has no graph input or actuator binding; it reads the sole mock-arm adapter's periodic sample, which advances independently of activation events. The mock arm remains the only actuator.

Sampling rates, setting defaults and observation validity belong to the [mock node][doc:nodes.eos.hardware].

The exact `arm_monitor_state@v0.2` fields and example are in the [shared manipulator type][doc:types.hardware].

<a id="arm_monitor--private-owner-read"></a>

### Private owner read

IsOS calls `POST /v1/status_snapshot` on the mode `0600` EOS instance owner Unix socket. The request is `{ "schema_version":1, "core":"eos", "op":"status_snapshot", "run_id":"run_1", "revision":"<64 lowercase hex>", "node":"eos/hardware/status/arm", "port":"observation" }`. EOS checks the run, revision, declared pool node and port, then returns `{ "schema_version":1, "core":"eos", "ok":true, "run_id":"run_1", "revision":"<revision>", "node":"eos/hardware/status/arm", "port":"observation", "observation":{...} }`. The read has no actuator effect; independent safety sampling remains at 100 Hz. An absent sample returns `status_unavailable`, an aged sample returns `status_stale`, and an undeclared node or port returns `status_route_unsupported`. A stale run returns `stale_or_missing_run`. Stop invalidates the read fence.

<a id="arm_monitor--private-mock-worker-output"></a>

### Private mock worker output

The EOS owner reads the declared observer output over the worker's mode `0600` Unix socket with `{"schema_version":1,"core":"eos","op":"observe_output","run_id":"run_1","revision":"<64 lowercase hex>","node":"eos/hardware/mock/arm_observer","port":"observation"}`. All seven fields are required and extra fields fail admission. The `node` must equal this worker's graph-bound observer path and `port` must be `observation`; this operation has no actuator ingress. A successful reply is `{"schema_version":1,"core":"eos","ok":true,"run_id":"run_1","revision":"<revision>","node":"eos/hardware/mock/arm_observer","port":"observation","payload":{...}}`, where `payload` is the exact `arm_monitor_state@v0.2` observer sample described above. The owner checks both envelope and payload identities before storing the snapshot. A stale run, revision, or malformed envelope returns `observation_fence_stale`; an undeclared node or port returns `observation_route_unsupported`; Stop returns `worker_stopping`; an unavailable sample returns `observation_unavailable`. Each error reply has `schema_version:1`, `core:"eos"`, `ok:false`, and `error`, without a payload. The operation reads the latest sample without changing the arm or command journal.

<a id="external_http"></a><a id="external_http--eos-loopback-http-bridge"></a><a id="doc-interfaces-server-eos-eos-loopback-http-bridge"></a>

## EOS loopback HTTP bridge

[中文][doc:interfaces.server.eos.eos-loopback-http-bridge:zh] · [Control admission](eos.md#control) · [Vision][doc:nodes.eos.interface.eosinterfaceegresscameraflowv02]

`aether-server` is the Rust client-facing process for control and setup catalog. It owns two loopback listeners: `--listen` for runtime control and `--catalog-listen` for read-only setup routes, with `--profile` selecting the graph snapshot. The catalog listener is validated and bound before runtime readiness is reported. Setup-only invocation supplies `--profile` and `--catalog-listen` without a runtime socket. The saved graph still declares `bridge` and `config` process nodes; IsOS combines their settings into one `bridge` child at launch. It binds loopback, validates Host and Origin, bounds request bodies and private IPC, and forwards only admitted public operations to the selected `aether-runtime` Unix socket. It does not release an actuator directly. IsOS selects and supervises the bridge as part of the applied deployment.

<a id="external_http--control-route"></a>

## Control route

`POST /api/eos/v2/control` accepts bounded JSON for admitted `primitive_typed`, authorized result lookup, and read-only status, observation, and health. The [control contract](eos.md#control) defines request fields, grant handling, deadlines, errors, and Dispatcher reservation, with readable JSON request, success, and error examples. Browser callers cannot supply a private owner grant or invoke raw dispatch and shutdown operations.

<a id="external_http--failure-and-stop"></a>

## Failure and Stop

Invalid Host or Origin, malformed JSON, excessive payload, missing grant, stale revision, unavailable runtime, and failed owner attestation produce bounded errors without exposing private paths or tokens. IsOS owns deployment Stop. EOS closes command admission and stops admitted actuators before terminating its direct selected service child.

<a id="foundation-control"></a><a id="doc-interfaces-server-eos-startup-and-local-control-fields"></a>

## Startup and local control fields

| Field | Type | Purpose and rule |
| --- | --- | --- |
| `--profile` | UTF-8 file path | Supplies one bounded unified node profile; its root `version` must be `"1.0.0"`. |
| `--journal-dir` | directory path | Holds durable command reservations and outcomes; one process holds its exclusive lock. Keep it on persistent storage for restart testing. |
| `--socket` | Unix socket path | Local control endpoint; bind failure prevents readiness. Access to this path must be limited by local filesystem permissions. |
| READY `version` | string | Identifies the process protocol as `"1.0.0"`. |
| READY `status` | string | `"ready"` only after profile, adapters, journal, and socket have been admitted. |
| READY `socket` | string | Bound control socket path. |
| READY `hardware_nodes` | unsigned integer | Count of EOS hardware nodes registered for dispatch; software nodes remain in the profile but do not receive adapters. |
| request `op` | string | Selects `discover`, `health`, `time`, `dispatch`, `result`, `stop`, or `shutdown`. |
| request `node_path` | string, required for `health`, `dispatch`, and `stop` | Full `cores/.../node/...` path. Short IDs and software paths cannot control hardware. |
| request `command_id` | string, required for `dispatch` and `result` | Durable idempotency key; replay an identical request to retrieve its prior outcome. |
| request `deadline_monotonic_ns` | unsigned 64-bit integer, required for `dispatch` | Absolute process-local deadline. Obtain current time with `time` and submit before expiry. Replay the exact original value after restart. |
| request `movement` | tagged object, required for `dispatch` | `body_velocity`, `relative_pose`, `joint_positions`, or `end_effector_pose`, with [typed hardware fields][doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]. The profile must admit its mode and limits. |
| response `ok` | boolean | Indicates whether the operation completed. |
| response `nodes` | array, on `discover` success | Hardware node descriptors derived from the admitted profile. |
| response `health` | object, on `health` success | Effective adapter health, including Rust-side observation faults. |
| response `monotonic_ns` | unsigned 64-bit integer, on `time` success | Current process-local time for calculating a command deadline; do not compare it with another process's clock. |
| response `result` | object, on `dispatch` or `result` success | Durable command ID, outcome status, and optional reason. A rejected command is still a recorded dispatch result. |
| response `error` | string, on failure | Human-readable validation or operation failure. Do not parse it as a stable error code. |

The socket uses one bounded newline-delimited JSON request and response per connection. The limit is 64 KiB per request. This surface is for local integration and lifecycle testing. `dispatch` uses the same full path, typed movement, deadline, and durable journal as the dispatcher. Replay the same semantic fields, including the absolute deadline; the journal prevents a second actuator release after restart.

<a id="runtime-service-invocation"></a><a id="doc-interfaces-server-eos-runtime-service-invocation"></a>

## Runtime service invocation

| Executable | Invocation | Role |
| --- | --- | --- |
| `aether-profile` | `validate --file <graph>` | Validate the graph and registered node types before admission. |
| `aether-server` | `--socket <path> --listen <control-loopback:port> --profile <graph> --catalog-listen <catalog-loopback:port>` | Serve bounded control, health, vision, and read-only graph catalog routes from one process on two loopback listeners. |

`aether-system::io::control` supplies the bounded private client used by the server. Control requests are limited to 64 KiB and responses to 16 MiB. A single two-second monotonic deadline covers connection, request transmission and the complete response; fragmented reads do not renew it. A full Unix listen backlog fails promptly. A failed exchange is not replayed. `capture` returns RGB8 as `rgb8_base64` and optional depth as `depth_u16_le_base64`; `observe` returns typed base or manipulator data. The bridge validates request size and identity before forwarding. Dispatcher remains the sole actuator admission and release path.

### Cross-owner source identity

For an instance-scoped EOS run, each manager-projected `eos_to_ei_edges` entry keeps its owner-local `source` for EOS graph lookup and a separate `source_identity` containing the complete authored source path, including the EOS instance. EOS validates that identity against its selected instance before admission and sends it as `source_node` on both binary and HTTP EI data lanes. Legacy single-owner entries without `source_identity` retain their existing local identity. EI admits the exact authored source and port, with no ambiguous local-path alias.

The manager preserves every admitted cross-owner source when preparing `ei_to_eos_edges` and `eos_to_ei_edges`, including [wrapped input references][doc:sdk.node.node-declaration-rules] and multiple sources on a declared `many` input. Each EOS handoff contains only that instance's routes. Graph admission still requires the registered ports, cardinality and supported owner route before Run.

A read-only pool observation returning `pool_snapshot_warming_up`, `pool_Stale`, `pool_Empty` or `pool_NoNewSample` is a recoverable availability result with the active run/revision fence. It does not permanently fail hardware observation routing. Stopped pools, invalid fences, disabled nodes and worker/transport failures retain the failure path.

## Virtual camera owner service

Private `POST /v1/camera_control` uses schema 1, core `eos`, op `camera_control`, current run/revision and admitted `transfer_path` and `source_path`. It resolves the verified service handoff through that bound camera observation route and checks the selected device health feature `virtual-camera-control-v1`. `describe` returns only a control descriptor; other fields follow [IsOS camera control][doc:interfaces.server.isos.post-apiisosv1visioncontrol]. Stop and mismatching run identities reject before this route, which never enters Dispatcher or actuator admission.

The selected software service uses the existing strict socket frame (two little-endian u32 metadata/payload lengths, empty payload). Requests fix `version:2.0.0`, `id:eos-camera-control`, selected `node`, `generation_id`, plus `op:camera_control` and control fields. Replies must match ID and generation, report `ok:true` and return a valid pose. Metadata is bounded to 16384 bytes and each exchange has a 500 ms deadline. Health capabilities are per device; a robot sensor cannot inherit virtual-camera authority.

<a id="camera-frame-subscription"></a><a id="doc-interfaces-server-eos-camera-frame-subscription"></a>

## Camera frame subscription

The EOS owner admits `vision_subscribe` only for the active run, revision, and exact transfer-to-camera route. It returns the run-scoped worker socket, a separate 64-hex admission token and the selected source port’s admitted encoded `max_payload_bytes`. IsOS subscribes on that socket with `{op:"vision_subscribe",run_id,revision,node,vision_token}`. The native worker pushes `[u32 big-endian JSON header length][JSON header][u32 big-endian JPEG length][JPEG bytes]` for each new capture. The header carries run, revision, source path, output sequence, sample, dimensions, and `encoding:"jpeg"`. The header bound is 4096 bytes; the worker JPEG limit follows its admitted encoded image bound and the unsigned 32-bit packet framing. The [IsOS browser relay][doc:interfaces.server.isos.vision-bindings-and-websocket-frames] derives the same finite JPEG limit from the fenced owner ticket; the worker allows at most four subscribers and disconnects a slow partial writer after 150 ms. Stop closes the worker and its subscriptions. The control socket remains available while frames are pushed.

## Owner node debugging

EOS uses the [shared owner-debugging contract][doc:interfaces.servers.owner-node-debugging] with `core:"eos"`. IsOS converts EOS five-segment node paths to their four-segment owner-local form.

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/server</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [EI server interfaces](ei.md)
  - [IsOS server interfaces](isos.md)
  - [Verified package admission](package-admission.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos]: <../../specs/core/eos.md>
[doc:design.eos.hardware]: <../../specs/core/eos/hardware.md>
[doc:design.eos.pools]: <../../specs/core/eos/pools.md>
[doc:design.isos.logger]: <../../specs/core/isos/logs.md>
[doc:interfaces.server.eos.camera-frame-subscription]: <eos.md#doc-interfaces-server-eos-camera-frame-subscription>
[doc:interfaces.server.eos.eos-configuration-projection]: <eos.md#doc-interfaces-server-eos-eos-configuration-projection>
[doc:interfaces.server.eos.eos-configuration-projection:zh]: <../../../docs_cn/api/server/eos_cn.md#doc-interfaces-server-eos-eos-configuration-projection>
[doc:interfaces.server.eos.eos-control-admission]: <eos.md#doc-interfaces-server-eos-eos-control-admission>
[doc:interfaces.server.eos.eos-control-admission:zh]: <../../../docs_cn/api/server/eos_cn.md#doc-interfaces-server-eos-eos-control-admission>
[doc:interfaces.server.eos.eos-demo-arm-activation:zh]: <../../../docs_cn/api/server/eos_cn.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.eos.eos-grpc-and-owner-ipc:zh]: <../../../docs_cn/api/server/eos_cn.md#doc-interfaces-server-eos-eos-grpc-and-owner-ipc>
[doc:interfaces.server.eos.eos-local-jsonl-log-contract:zh]: <../../../docs_cn/api/server/eos_cn.md#doc-interfaces-server-eos-eos-local-jsonl-log-contract>
[doc:interfaces.server.eos.eos-loopback-http-bridge]: <eos.md#doc-interfaces-server-eos-eos-loopback-http-bridge>
[doc:interfaces.server.eos.eos-loopback-http-bridge:zh]: <../../../docs_cn/api/server/eos_cn.md#doc-interfaces-server-eos-eos-loopback-http-bridge>
[doc:interfaces.server.eos.eos-mock-arm-observation:zh]: <../../../docs_cn/api/server/eos_cn.md#doc-interfaces-server-eos-eos-mock-arm-observation>
[doc:interfaces.server.eos.eos-owner-lifecycle]: <eos.md#doc-interfaces-server-eos-eos-owner-lifecycle>
[doc:interfaces.server.eos.eos-owner-lifecycle:zh]: <../../../docs_cn/api/server/eos_cn.md#doc-interfaces-server-eos-eos-owner-lifecycle>
[doc:interfaces.server.eos.eos-package-node-contributions]: <eos.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:interfaces.server.eos.eos-package-node-contributions:zh]: <../../../docs_cn/api/server/eos_cn.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:interfaces.server.eos.eos-reader-identity:zh]: <../../../docs_cn/api/server/eos_cn.md#doc-interfaces-server-eos-eos-reader-identity>
[doc:interfaces.server.eos.eos-setup-exchange:zh]: <../../../docs_cn/api/server/eos_cn.md#doc-interfaces-server-eos-eos-setup-exchange>
[doc:interfaces.server.eos.owner-package-process-handoff:zh]: <../../../docs_cn/api/server/eos_cn.md#doc-interfaces-server-eos-owner-package-process-handoff>
[doc:interfaces.server.eos.package-observer-runtime:zh]: <../../../docs_cn/api/server/eos_cn.md#doc-interfaces-server-eos-package-observer-runtime>
[doc:interfaces.server.eos.pool-origin]: <eos.md#doc-interfaces-server-eos-pool-origin>
[doc:interfaces.server.isos.bound-package-process-handoff]: <isos.md#doc-interfaces-server-isos-bound-package-process-handoff>
[doc:interfaces.server.isos.owner-session]: <isos.md#doc-interfaces-server-isos-owner-session>
[doc:interfaces.server.isos.post-apiisosv1visioncontrol]: <isos.md#doc-interfaces-server-isos-post-apiisosv1visioncontrol>
[doc:interfaces.server.isos.vision-bindings-and-websocket-frames]: <isos.md#doc-interfaces-server-isos-vision-bindings-and-websocket-frames>
[doc:interfaces.servers.owner-node-debugging]: <isos.md#doc-interfaces-servers-owner-node-debugging>
[doc:nodes.eos]: <../../specs.md#doc-specs-nodes-eos>
[doc:nodes.eos.dispatcher]: <../../specs/node/eos/dispatcher.md>
[doc:nodes.eos.hardware]: <../../specs/node/eos/hardware.md>
[doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]: <../../specs/node/eos/hardware/mock.md#doc-nodes-eos-hardware-eos-mock-arm-hardware-boundary>
[doc:nodes.eos.interface.eosinterfaceegresscameraflowv02]: <../../specs/node/eos/interface/egress.md#doc-nodes-eos-interface-eosinterfaceegresscameraflowv02>
[doc:nodes.isos.ui.input]: <../../specs/node/isos/ui/button.md>
[doc:sdk.eos]: <../../specs/core/eos/node-sdk.md>
[doc:sdk.eos.hardware.general-eos-hardware-declarations]: <../../specs/core/eos/adapters.md#doc-sdk-eos-hardware-general-eos-hardware-declarations>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../specs/core/eos/library.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:sdk.eos.native-callbacks-and-worker-interface]: <../../specs/core/eos/node-sdk.md#doc-sdk-eos-native-callbacks-and-worker-interface>
[doc:sdk.eos.pools]: <../../specs/core/eos/pool-sdk.md>
[doc:sdk.eos.rust-skill-executable-contract]: <../../specs/core/eos/node-sdk.md#doc-sdk-eos-rust-skill-executable-contract>
[doc:sdk.infra]: <../node/infra.md>
[doc:sdk.native]: <../node/native.md>
[doc:sdk.node.node-declaration-rules]: <../node/declaration.md#doc-sdk-node-node-declaration-rules>
[doc:sdk.node.saved-node-instance]: <../node/saved-instances.md#doc-sdk-node-saved-node-instance>
[doc:sdk.package.generic-process-contribution]: <../package/contributions.md#doc-sdk-package-generic-process-contribution>
[doc:types.hardware]: <../type/hardware.md>
[doc:types.hardware.command-receipt]: <../type/hardware.md#doc-types-hardware-command-receipt>
[doc:types.hardware.jointdeltacommandv02]: <../type/hardware/manipulator.md#doc-types-hardware-jointdeltacommandv02>
[doc:types.hardware.jointpositioncommandv02]: <../type/hardware/manipulator.md#doc-types-hardware-jointpositioncommandv02>
[doc:versions.retired-dispatcher-docs]: <../../changelog.md#doc-versions-retired-dispatcher-docs>
<!-- doc-links:end -->
