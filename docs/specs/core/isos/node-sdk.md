# IsOS node SDK and external workers

The Rust `isos-node-sdk` crate lets one leaf file own typed settings, payloads, ports and behavior. Its compiled declaration supplies the catalog and runtime factory. It shares owner-neutral infrastructure with `eos-node-sdk` through `crates/node-sdk/`. The IsOS facade supplies its own metadata and external-worker adapter; the manager remains responsible for graph admission, verified packages and supervision.

<a id="choose-the-host"></a>

## Choose the host

An ordinary independent IsOS contribution runs as a direct-child external UI worker using `isos.ui.external.v1`. Its registered inputs are called explicitly and its outputs are read explicitly through the existing server interface. Generic graph edges to contributed UI nodes remain rejected. Use an existing built-in route only when both endpoint owners advertise that exact route. SDK output publication does not add a transport or actuator authority.

Repository built-ins live in `crates/isos-node/<layer>/<group>/<node>.rs`. They retain their node-owned workbench bindings: Button submits activation through EI and EOS; Vision presents admitted images. A new presentation renderer can require a UI component as well as the node leaf. Reusing a supported primitive avoids adding a separate editor implementation.

<a id="run-the-single-file-example"></a><a id="doc-sdk-isos-run-the-single-file-example"></a>

## Run the single-file example

The complete [single-file example](../../../../crates/isos-node-sdk/examples/isos_single_file.rs) declares a scale setting and numeric sample, handles input `sample` and publishes `scaled`. Run from the repository root:

```sh
cargo run -p isos-node-sdk --example isos_single_file -- local
cargo run -p isos-node-sdk --example isos_single_file -- inspect
mkdir -p data/test/isos-sdk-example
cargo run -p isos-node-sdk --example isos_single_file -- export data/test/isos-sdk-example/inventory
examples/isos-sdk/build.sh data/test/isos-sdk-example/package
isos pkg link example/isos-sdk 0.2.3 "$PWD/data/test/isos-sdk-example/package/payload" --manifest "$PWD/data/test/isos-sdk-example/package/release.json"
isos config validate tests/fixtures/graph/isos-sdk.nodes.json
```

Local execution prints a scaled value (`3 × 2 = 6`). Inspection compiles metadata without opening a worker socket. Export writes review inventory into a fresh directory. The teaching build helper stages an executable, archive and local-link manifest with computed host metadata and digest. Its `github.com/example/isos-sdk` asset URL is a placeholder; supply real release provenance and asset hosting before qualification/publication. This helper is not the root package source-build protocol.

The [SDK graph fixture](../../../../tests/fixtures/graph/isos-sdk.nodes.json) runs the `isos.ui.example.scale@v0.2` worker from `example/isos-sdk@0.2.3` with `scale:2`. After revision-checked Apply and Run, call independent input `sample` with `{ "value": 3 }`, then read `scaled` to receive `{ "value": 6 }`. Before a successful publication, the port has no available value. Use the [external-node HTTP interface][doc:interfaces.server.isos] for the active run, revision, and port names.

The owner launches the staged executable with no arguments; it calls `Worker::new(&definition, WorkerConfig::from_env()?)?.serve()`. Explicit `worker` mode does the same. The manager supplies the socket, node path, run/revision fences and effective startup settings through the existing worker environment. No manual socket configuration is needed for an admitted package node.

<a id="declare-one-node"></a>

## Declare one node

Keep settings, payload models, static ports and behavior together in the node leaf. `settings!` and `payload!` generate strict Serde models and closed JSON-object schemas. `Node::metadata()` supplies the versioned type identity and owner placement; `Node::declare(&mut Setup)` adds ports without acquiring resources. `isos_node_sdk::compile::<N>()` compiles declarations and the factory together. Add private helpers beside the node when necessary rather than splitting one declaration across central tables.

Settings validation and payload validation precede application callbacks. A payload has an exact versioned identity and encoded byte limit; `Setup::input::<P>` and `output::<P>` derive typed ports. Use explicit port options when preserving an existing carrier or protocol. Public reusable payloads follow root `contract/` governance. A local datatype cannot replace a canonical definition, and a new matching schema cannot create a route.

`Node::create` receives admitted settings and a `Runtime`; `start` opens resources, `input` handles an admitted value, and `stop` releases resources. Keep declarations and inspection free of device, network and model I/O. Lifecycle callbacks are synchronous and must cooperate with shutdown. Runtime failures and unsuccessful cleanup must remain visible to the composing host.

<a id="add-a-repository-built-in"></a>

## Add a repository built-in

Place a node leaf beneath `crates/isos-node/` using its declared layer/group/type name. Build-time deterministic discovery generates module wiring and the registry collection. Helpers use `<node>_<module>.rs`, `<group>/<group>.rs` or `<layer>/<layer>.rs`. If a handwritten layer root `<layer>/<layer>.rs` is present, it includes `include!(concat!(env!("OUT_DIR"), "/<layer>_modules.rs"));`; a handwritten group root similarly includes `/<layer>_<group>_modules.rs`. Without those roots, generated module roots provide the wiring. Generated outputs are not edited by hand. A new ordinary node needs no parallel catalog tuple or central constructor match.

A declaration does not itself supply owner admission. Keep graph/package validation, run fencing, HTTP/WebSocket transport and direct-child supervision under `crates/isos/`. A new specialized host or renderer must implement and qualify its boundary before a graph can use it. Existing Button and Vision identities and their saved graph instances remain compatible.

<a id="verify-and-deliver"></a>

## Verify and deliver

Verify typed success, malformed settings, unknown ports, malformed and oversized values, stale run/revision/path fences, callback failure and Stop at the intended host boundary. Compare built-in catalog identity, ports and exact route claims when moving a declaration. Validate the real repository demo against the compiled inventory; preserving only JSON shape is insufficient.

Inspection and export do not install a package or create a graph instance. Follow the [package contract][doc:sdk.package] for verified release provenance and host assets, then link/install, select an exact pin, validate, Apply, Run, inspect and Stop. The [worker protocol](#choose-the-host) owns the wire exchange; the [server interface][doc:interfaces.server.isos] owns independent input/read admission. See [contributing][doc:contributing.verify-the-changed-boundary] for checks and local evidence.

A contributed node declares `implementation:{"kind":"external","interface":"isos.ui.external.v1","version":"1","lifecycle_adapter":"unix-socket-v1"}` and an entrypoint in its exact verified package. IsOS starts it as a direct child with `ISOS_NODE_SOCKET`, `ISOS_NODE_PATH`, `ISOS_RUN_ID`, and `ISOS_GRAPH_REVISION`. The child binds a private Unix socket. Each connection carries one newline-terminated JSON request and reply, each at most 64 KiB; ordinary socket exchanges use a two-second timeout. Service waits account for the call deadline. The [manager implementation](../../../../crates/isos/src/runtime/manager/isos_external.rs) defines the executable exchange.

For verified types declaring settings, nonempty instance settings or a nonempty node extension list, IsOS additionally sets `ISOS_NODE_SETTINGS`: a compact UTF-8 JSON object of effective startup settings, combining declared defaults with instance overrides, bounded to 65,536 bytes. Instance settings and extension constraints are validated before any child receipt is created, and this environment value is fixed for the run. Workers read their configuration from this variable; it is separate from live input payloads. Types without any of these configuration inputs receive no variable, and an inherited parent value is removed. The request/reply protocol remains version 1.

<a id="worker-request-and-reply-schema"></a>

### Worker request and reply schema

| Request field | JSON type / unit | Purpose and validation | Absence/default |
| --- | --- | --- | --- |
| `schema_version` | integer / — | Literal `1` for this worker protocol. | Required; no default. |
| `op` | string / — | One of `health`, `capabilities`, `input`, `read`, `stop`, `call`, `action_send`, `action_status`, `action_cancel`. | Required; no default. |
| `run_id` | string / — | Exact active run fence supplied by IsOS. | Required; no default. |
| `revision` | string / — | Exact 64-character lowercase hex applied graph revision. | Required; no default. |
| `node_path` | string / graph path | Exact selected IsOS node path, four ASCII path segments. | Required; no default. |
| `payload` | JSON value / — | `null` for `health` and `stop`; `{ "port": "<registered input>", "value": <typed value> }` for `input`; `{ "port": "<registered output>", "value": null }` for `read`. | Required, including explicit `null`. |

The optional fenced `capabilities` operation accepts a null payload and returns `operations` as a list of supported `{op,port}` pairs.

For endpoint operations the payload carries the endpoint name `port`, a correlation `id` (1–128 ASCII letters, digits or `._-`) and a typed `value`. Status and cancel carry a null value. Submissions accept `deadline_ms` from 1 to 60000. The reply payload carries `id`, `status`, `result` and optional declared feedback. The SDK retains up to 1024 IDs per run and admits up to 16 active tasks. At capacity it rejects new work. Stop signals cancellation and waits for task termination.

| Reply field | JSON type / unit | Purpose and validation | Absence/default |
| --- | --- | --- | --- |
| `schema_version` | integer / — | Echoes literal `1`. | Required. |
| `ok` | boolean / — | `true` accepts the operation; `false` rejects it. | Required. |
| `run_id`, `revision`, `node_path` | strings / — | Echo the exact request fences and node path; a mismatch rejects the reply. | Required. |
| `payload` | JSON value / — | For `read`, the selected registered output value. For `health` and `stop`, no typed value is required. | Required for a typed `read` result; otherwise node-defined. |

The worker must use the selected port's registered data type. IsOS validates an `input` value before sending it and a `read` value before returning it. A worker reply is accepted only when `schema_version`, all three fences, and `ok:true` match. A missing, oversized, incomplete, rejected, or stale reply fails the call; it never becomes a typed output. The [HTTP external-node route][doc:interfaces.server.isos] and its [handler](../../../../crates/isos/src/app/server/routes/nodes.rs) perform the separate caller-side checks and return a `503 owner_unavailable` envelope when the worker exchange fails. Input requires a running deployment; read also permits degraded state. Stop completes only after a fenced reply and child exit. Graph edges to contributed external UI nodes require a registered typed delivery bridge.

The Rust worker SDK writes diagnostics to stderr as single lines beginning with `ISOS_NODE_LOG ` followed by a JSON object with `level`, `event`, `message`, and `port` (a string or null). This channel is independent of the worker socket. The manager adds worker identity from the launch it supervises.

For a registered `count` output, a valid worker read request and success reply are:

```json
{
  "schema_version": 1,
  "op": "read",
  "run_id": "run-1",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "node_path": "isos/ui/community/panel",
  "payload": {
    "port": "count",
    "value": null
  }
}
```

```json
{
  "schema_version": 1,
  "ok": true,
  "run_id": "run-1",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "node_path": "isos/ui/community/panel",
  "payload": {
    "count": 1
  }
}
```

A worker rejection uses `ok:false`. The host rejects this reply and returns an owner-unavailable error to the HTTP caller; the worker's payload does not become graph data.

```json
{
  "schema_version": 1,
  "ok": false,
  "run_id": "run-1",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "node_path": "isos/ui/community/panel",
  "payload": null
}
```

The exact `count` value above is illustrative: a package must register its own output schema, and IsOS checks the value against that selected schema. The [package process contract][doc:sdk.package.generic-process-contribution] defines entrypoint and resource declarations.

<a id="presentation"></a><a id="presentation--presentation-descriptor-boundary"></a><a id="presentation-descriptor-boundary"></a><a id="doc-sdk-isos-presentation-descriptor-boundary"></a>

## Presentation descriptor boundary

This page explains the typed descriptor used by the pure selector. It is for owner and client implementers. A descriptor identifies a registered output and one representation; it carries no payload bytes or endpoint authorization. The live HTTP route currently has no verified descriptor registration and returns 503 after input and run checks.

| Field | Type / unit | Purpose and validation | Absence/default |
| --- | --- | --- | --- |
| `node_path`, `port` | strings / graph path and port ID | Identify one output; both must be valid, bounded tokens. | Required. |
| `data_type` | `DataType` / semantic type | Carries codec, media type, schema, and payload bound for selection. | Required. |
| `representation_id` | string / identity | Distinguishes producer representations for one output. | Required. |
| `method` | enum / renderer | One of `json`, `text`, `chart`, `image`, `canvas`, `overlay`, `audio`. | Required. |
| `delivery` | enum / transport | `http` or `web_socket`; does not grant access. | Required. |
| `endpoint_id` | string / opaque key | Identifies a producer route; it is not a URL or private grant. | Required. |
| `run_id`, `graph_revision` | strings / run ID and SHA-256 | Fence the descriptor to one active run and graph revision. | Required. |

The pure [selector](#selection) checks field shape, codec/media/method compatibility, payload bound, and requested run/revision. Registered port/type binding is an upstream owner-admission responsibility; the current HTTP route cannot perform live descriptor selection. The [HTTP contract][doc:interfaces.server.isos.presentation-http-route] defines its current request and errors.

<a id="selection"></a><a id="selection--generic-output-data-selection"></a><a id="generic-output-data-selection"></a><a id="doc-sdk-isos-generic-output-data-selection"></a>

## Generic output data selection

<a id="selection--overview"></a><a id="overview"></a>
**Overview:**

The release `DataType` and registered output port are the type authority. Release validation checks the ID/version suffix; an owner registration must prove the port/type binding before descriptors reach the selector. IsOS selects public presentation metadata for an applied output; the producer owns payload bytes, encoding, endpoint authorization, and delivery. A MIME label or UI method alone cannot authorize decoding. No second presentation manifest is introduced.

<a id="selection--type-authority"></a><a id="type-authority"></a>
**Type authority:**

[Node data types][doc:sdk.node.node-data-types] are the single field authority for `id`, `version`, `purpose`, `media_type`, `codec`, `schema`, and `max_payload_bytes`. A registered output port binds that type. The owner descriptor then binds node path, port, representation, delivery, opaque endpoint ID, run ID, and graph revision; see [presentation descriptor](#presentation) for its fields. IsOS selects metadata only and never takes payload bytes or endpoint authorization.

<a id="selection--representation-families"></a><a id="representation-families"></a>
**Representation families:**

JSON records and text use `json` and `text`; JSON time series marked `time_series` use `chart`; JPEG/PNG use `image`; bounded RGB/RGBA/depth planes use `canvas`; JSON detections marked `detections` use `overlay`; Opus or PCM audio uses `audio`. Depth requires a unit; producer frame contracts must also define invalid-value semantics. Detections need coordinate space and image association, and audio needs sample rate and channel semantics. These payload fields belong to the producer contract, so IsOS does not invent them from a type name.

<a id="selection--availability"></a><a id="availability"></a>
**Availability:**

The current IsOS route checks input and run/revision fences, then returns 503 because the selected owner has not published a verified public descriptor. See [presentations][doc:interfaces.server.isos.presentation-http-route] for the exact request and current error. Stop, Restart, and Apply invalidate an earlier selection.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Graph deployment and process supervision][doc:design.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/core/isos</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Graph admission and deployment lifecycle](deployment.md)
  - [IsOS build and deployment preparation](init.md)
  - [Log aggregation design](logs.md)
  - [Built-in discovery and external worker hosting](node-host.md)
  - [Package manager design](packages.md)
  - [Model control of simulated robots](robot.md)
  - [Workbench design](workbench.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.isos]: <../isos.md>
[doc:interfaces.server.isos]: <../../../api/server/isos.md>
[doc:interfaces.server.isos.presentation-http-route]: <../../../api/server/isos.md#doc-interfaces-server-isos-presentation-http-route>
[doc:project]: <../../../../README.md>
[doc:sdk.node.node-data-types]: <../../../api/type/descriptors.md#doc-sdk-node-node-data-types>
[doc:sdk.package]: <../../../api/package.md>
[doc:sdk.package.generic-process-contribution]: <../../../api/package/contributions.md#doc-sdk-package-generic-process-contribution>
<!-- doc-links:end -->
