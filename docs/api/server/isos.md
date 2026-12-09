# IsOS server interfaces

HTTP and WebSocket client interfaces, private manager IPC, and shared owner setup, handoff, logging, and Stop exchanges. Node ports and payload contracts belong to [nodes][doc:nodes.isos]; built-in Rust integration belongs to the [SDK][doc:sdk.isos]. The sections below retain their independently versioned wire identities.

<a id="interface-modules"></a>

The manager resolves catalog entries and package pins while preparing a graph, then applies the saved revision and coordinates owners during the run.

**Graph and catalog.** The [catalog][doc:interfaces.server.isos.catalog-http-api] resolves node declarations. The [graph API][doc:interfaces.server.isos.graph-api-v1] checks and applies a saved revision.

**Packages.** The [package routes][doc:interfaces.server.isos.packages-http-api] manage verified releases and package configuration selected by a graph.

**Runtime.** The [runtime API][doc:interfaces.server.isos.runtime-api-v1] exposes deployment control, status, and logs.

**Owner coordination.** IsOS uses the [core setup interfaces][doc:interfaces.server.isos.cores-api-v1] to prepare a run and coordinates cleanup through the [dependent Stop contract][doc:interfaces.server.isos.dependent-stop-contract].

<a id="http"></a><a id="http--local-http-routes"></a>

In managed owner interfaces, `run_id` carries the [manager-issued deployment ID][doc:design.isos.runtime.deployment-id]. The active revision identifies the exact graph digest bound to that deployment.

## Local HTTP routes

<a id="http_catalog"></a><a id="http_catalog--catalog-http-api"></a><a id="doc-interfaces-server-isos-catalog-http-api"></a>

## Catalog HTTP API

[中文][doc:interfaces.server.isos.catalog-http-api:zh] · [Envelope](isos.md#http_envelope) · [Saved graph instances][doc:sdk.node.saved-node-instance]

Use the catalog routes to discover registered node types, resolve definitions for a saved graph, read node options, or preview node sets. The manager combines verified `node_contributions` with the selected owner catalog and applies the same parsing and priority rules to every package ID. To inspect installed package releases while owners are offline, use `GET /api/isos/v1/packages`. All routes require loopback Host/Origin admission.

Catalog entries for contributed types include their exact `package` `{id, version}`. The same type ID and placement may appear more than once when distinct installed releases contribute it. A launch profile filters contributed node catalogs to its selected package versions; shared installed inventory remains separate. A graph instance selects one definition with its top-level `package` pin; selectors, settings, and edge admission use that same identity. An unpinned or mismatched contributed instance is rejected rather than assigned to an arbitrary release. The current EOS runtime registry is keyed by type ID; Apply rejects a graph selecting two releases that contribute the same EOS type ID to one owner.

| Route | Result | State effect |
| --- | --- | --- |
| `GET /api/isos/v1/catalog/node-types` | Registered types and availability. | None. |
| `GET /api/isos/v1/catalog/node-types/selected` | Type definitions for the bound, saved graph and its revision. | None. |
| `GET /api/isos/v1/catalog/node-options` | Setting options and owner selectors for the currently saved graph. | None. |
| `POST /api/isos/v1/catalog/node-options` | Choices for declared settings, stable resource IDs, and contextual EOS/EI owner selectors for the supplied draft. | None. |
| `GET /api/isos/v1/catalog/node-sets` | Verified declared node sets. | None. |
| `POST /api/isos/v1/catalog/node-sets/preview` | Candidate graph composition; never publication. | None. |

Node-set preview preserves existing nodes. When an added node's path or EOS hardware instance ID is already used, IsOS assigns the first free `_2`, `_3`, … suffix to the added instance and rewrites references within the set to the assigned path. The response's `added_paths` reports the final paths. A preview still validates the complete candidate graph and rejects unsupported owner types, adapters, routes, and mixed execution modes; it never repairs an invalid existing node. A rejected preview returns `node_set_preview_rejected` with a bounded reason instead of an opaque validation error.

Requests use `schema_version:"0.1.0"` where a body is required. Malformed schema is 400; unknown exact pin, type, resource, or owner returns a bounded admission diagnostic. A stale draft revision is 409. Details of field identity and validation are in [graph][doc:sdk.node.saved-node-instance], [options][doc:sdk.node.settings-and-selectors], and [resources][doc:sdk.package.generic-package-resources].

For a package camera, node-options also offers `adapter.settings.service_instance` and `adapter.settings.device_id` from that exact verified package's camera node-set profiles. A service is available only when its configuration for the selected deployment and its local prerequisites validate; this is not a live process-health claim. Unavailable choices distinguish `package_service_config_invalid`, `package_service_requirement_missing`, `package_service_requirement_invalid`, and `package_service_undeclared`. Reasons identify declared configuration fields without exposing private paths or values. Choosing a service clears the previous device choice; choosing a device applies its declared frame and adapter profile while retaining the selected package pin, including `source`. A newly added camera has no implicit device. A selected value absent from the verified package remains visible as unavailable; Apply and Run reject an undeclared camera source.

Owner choice groups retain `node_path`, `setting`, the draft's `selected` value, and bounded `options` with availability and reason fields. Catalog sidecar selection verifies each exact package pin once per request and skips EOS or EI option previews when that owner supplies no selector in the draft. Required owner previews still validate the current draft. IsOS checks owner scope and group identity before returning them. The workbench ties the response to the current draft; a failed owner request leaves the selector unavailable. Draft type catalogs and options use the same selected local EOS/EI setup adapters, even when a persistent owner still runs an older admitted generation. Apply repeats validation with the live owner because a preview can become stale; a rejected Apply cannot start that draft.

Graph `0.2.1` adapter nodes receive an `adapter.type` choice group filtered by their exact package pin and device kind. Both compiled families and verified loadable families are selectable; unavailable implementations remain visible with a reason. Package camera service/device choices still require valid service configuration and local prerequisites. Package verification and service prerequisite checks are reused across camera nodes within one request; the next request checks them again.

### GET /api/isos/v1/catalog/node-options

Uses the currently saved graph for the same option projection as POST. POST accepts the edited draft and remains the editor path. An unavailable catalog or owner returns 503; invalid graph selections return 422. Neither method saves a graph or grants runtime admission.

<a id="http_cores"></a><a id="http_cores--cores-api-v1"></a><a id="doc-interfaces-server-isos-cores-api-v1"></a>

## Cores API v1

[中文][doc:interfaces.server.isos.cores-api-v1:zh] · [Owner boundaries](isos.md)

<a id="http_cores--get-apiisosv1coresreadiness"></a>

### GET /api/isos/v1/cores/readiness

Returns `data.cores`, graph and IsOS/UI configuration readiness. It validates the saved graph against the selected package and EI owner stage catalog, including each registered `isos.<layer>.<name>@v0.2` placement. It describes selected installed paths and compatibility; use deployment status and owner events for live readiness.

An enabled core with no selected generation reports `graph_configured: false` and asks the operator to Apply the saved graph. If a previously applied pool file is saved with new bytes, `configuration_diagnostic.code` is `pending_apply` and Run remains fenced until Apply. If a selected binary changed after Apply, `configuration_diagnostic.code` is `generated_launch_input_mismatch`, `ready` is false, and the action asks for another Apply. An invalid selected snapshot reports its diagnostic instead of being presented as an unsaved graph. A stopped but ready core asks the operator to run the saved graph. A core with owner layers but no process node reports that missing process explicitly. A truly empty graph leaves EOS and EI disabled without an error.

For the health-only three-core graph, EOS owner state `ready` and EI owner state `running` both set `running: true`. This field reflects the owner worker reported by deployment status; `ready` separately describes whether the saved configuration can run. If an owner fails, deployment status becomes degraded and the workbench records the affected owner state in its browser log.

<a id="http_cores--get-apiisosv1coressetup-status"></a>

### GET /api/isos/v1/cores/setup-status

Returns `data.ready`, `issues`, `graph_revision`, backend choices, and process summary. Example response: `{"schema_version":"0.1.0","ok":true,"data":{"ready":false,"issues":["selected owner setup is unavailable"],"graph_revision":null,"backends":[],"process":null},"error":null}`.

### GET /api/isos/v1/cores/setup/{role}/identity

Returns the selected setup binary `path` and product `version` for `ei` or `eos`, without loading a catalog or verifying the deployment snapshot. Either field may be null. A failed identity probe includes a `reason`.

<a id="http_cores--get-apiisosv1coressetuprolecatalog"></a>

### GET /api/isos/v1/cores/setup/{role}/catalog

Returns the selected EOS or EI owner setup catalog for the saved graph without publishing configuration. The route accepts only `eos` or `ei`; an unavailable owner returns 503.

<a id="http_cores--post-apiisosv1coressetuprolevalidate"></a>

### POST /api/isos/v1/cores/setup/{role}/options

Accepts `{schema_version:"0.1.0",graph}` and returns the selected owner's setup options for the supplied draft. Only `eos` and `ei` roles are accepted. Unknown roles/operations return 404, missing graph or schema mismatch returns 400, and an unavailable selected owner returns 503. This preview does not publish configuration.

### POST /api/isos/v1/cores/setup/{role}/validate

Send a current saved-graph draft, for example:

```json
{
  "schema_version": "0.1.0",
  "graph": {
    "version": "0.2.1",
    "requirements": {
      "isos_min_inclusive": "0.2.3",
      "isos_max_exclusive": "0.2.4",
      "packages": {}
    },
    "robots": {
      "robot": {
        "name": "Robot"
      }
    },
    "eos_instances": {
      "primary": {
        "robot_id": "robot"
      }
    },
    "nodes": {}
  },
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

This empty draft illustrates the public request shape; the selected owner may return incomplete-graph diagnostics. IsOS projects the graph for the selected owner and passes its revision without publishing configuration. The owner reply contains numeric `schema_version:3`, `ok`, `diagnostics`, `files`, and optional `identity` or `catalog`.

<a id="http_cores--post-apiisosv1coressetuprolerender"></a>

### POST /api/isos/v1/cores/setup/{role}/render

Uses the same request shape as validate and previews bounded relative generated files without publishing them. A missing graph is 400; unknown role or operation is 404; timeout, malformed reply, or setup identity without `setup_schema_version:3` is 503.

`schema_version` is string/— and must equal `0.1.0`; `role` is a closed string/— to prevent selecting arbitrary executables; `graph` is the registered profile object/—; `revision` is an optional 64-character lowercase SHA-256 string when the caller already has a saved-byte fence. The external setup wire uses schema 3 and bounded stdin/stdout; a product version does not imply setup compatibility.

<a id="http_cores--failure-example-and-field-contract"></a>
**Failure example and field contract:**

For `POST /api/isos/v1/cores/setup/eos/validate`, an illustrative structured failure is:

```json
{
  "schema_version": "0.1.0",
  "ok": false,
  "data": null,
  "error": {
    "code": "owner_unavailable",
    "message": "required owner is unavailable",
    "details": null,
    "correlation_id": "req-42"
  }
}
```

<a id="http_cores--verification"></a>

### Readiness and event admission

Readiness uses the selected EI stage catalog accepted at admission. An EI or EOS event with a node path must name an admitted node in the saved graph under that owner. A same-revision Apply can regenerate missing launch inputs; the resulting readiness reply reflects the new generated state.

<a id="http_envelope"></a><a id="http_envelope--local-http-envelope-v1"></a><a id="doc-interfaces-server-isos-local-http-envelope-v1"></a>

## Local HTTP envelope v1

[中文][doc:interfaces.server.isos.local-http-envelope-v1:zh] · [Interface catalog][doc:sdk]

<a id="http_envelope--overview"></a>
**Overview:**

The loopback API exposes several domains under `/api/isos/v1/`. Each handler returns a JSON envelope. Domain pages own route payloads; this page owns transport-wide rules. The API schema is independent of the IsOS product, graph, package, and owner protocol versions.

<a id="http_envelope--request-admission"></a>

### Request admission

This page is for implementers of the IsOS loopback API. The current listener binds to `127.0.0.1` on `ISOS_HTTP_PORT` (default `17000`). The bundled workbench shares this listener by default. Before a route runs, the transport checks that `Host` equals the configured loopback host and port. A supplied `Origin` must be the local IsOS origin, the configured IsosUI origin, or one of the hosted UI origins. A cross-site `sec-fetch-site` request without `Origin` is rejected. Current local requests do not carry an owner bearer token.

CORS preflight requires `Origin`; allowed requested methods are `GET`, `POST`, and `PUT`, and the only permitted requested header is `Content-Type`. A rejected Host, Origin, or preflight returns 403 before graph or runtime mutation. Individual routes still validate payload, run fence, and graph authority. The [node-event contract][doc:interfaces.server.isos.node-events] gives the first UI control request.

For a preflight from an approved local or hosted IsosUI origin with `Access-Control-Request-Private-Network: true`, the API returns `Access-Control-Allow-Private-Network: true`. Other origins receive no private-network grant.

<a id="http_envelope--interfaces"></a>
**Interfaces:**

Success has `schema_version:"0.1.0"`, `ok:true`, domain-specific `data`, and `error:null`. Example from the implemented system route:

```json
{
  "schema_version": "0.1.0",
  "ok": true,
  "data": {
    "api_schema_version": "0.1.0",
    "isos_version": "0.1.0"
  },
  "error": null
}
```

Failure has `schema_version:"0.1.0"`, `ok:false`, `data:null`, and a structured error. The `correlation_id` value below is illustrative; the server normally generates one for each failure; allocation failure uses the reserved marker described below.

```json
{
  "schema_version": "0.1.0",
  "ok": false,
  "data": null,
  "error": {
    "code": "invalid_request",
    "message": "invalid request",
    "details": null,
    "correlation_id": "req-42"
  }
}
```

| Field | Type / unit | Purpose and validation |
| --- | --- | --- |
| `schema_version` | string / version | Required wire discriminator, exactly `0.1.0`; a product version cannot substitute. |
| `ok` | boolean / none | True only for a successful operation. |
| `data` | JSON value or null / domain-specific | Domain result; null on failure. Do not infer a result from an error response. |
| `error` | object or null / none | Null on success; structured fault on failure. |
| `error.code` | string / none | Stable machine-readable category or domain diagnostic. |
| `error.message` | string / none | Safe human-readable fault; do not parse it as a protocol field. |
| `error.details` | JSON value or null / domain-specific | Optional bounded diagnostics; null means none supplied. |
| `error.correlation_id` | string / none | Server-issued identifier for matching sanitized logs; reserved correlation_unavailable means allocation failed and supplies no grouping identity. |

Malformed JSON and invalid input use 400. Host/Origin rejection uses 403, missing resources 404, revision conflicts 409, admission failure 422, and unavailable owners 503. A domain may issue a more specific stable `error.code`; clients branch on code, not message. JSON mutations requiring `schema_version` reject another value before publication. Unknown fields are rejected where the route's request type declares a closed shape; clients must not assume one global unknown-field policy.

**Correlation availability:** New locally generated identities use the [shared indexed foundation][doc:sdk.foundation]; existing accepted incoming IDs are preserved. If diagnostic identity allocation fails, preserve the real operation status/error and omit correlation from diagnostic events. The required HTTP string uses `correlation_unavailable`, a reserved nonunique marker that clients must not treat as a trace ID or a causal link. Correlation failure cannot block cancellation/Stop, and logs never replace actual command receipts.

An internal operation failure uses the same `correlation_id` in its HTTP response and the server's `http_request_failed` event, so the operator can find the underlying cause without exposing it in the browser. A Run rejected because EOS or EI still holds a prior run returns HTTP 409 with `error.code:"run_conflict"` and a diagnostic at `/owners/eos` or `/owners/ei`; the diagnostic includes bounded `run_id` and `revision` strings when the owner supplies them. Confirm Stop for that run before retrying. This differs from a graph revision conflict, which has its own code.

<a id="http_envelope--routes"></a>
**Routes:**

[Version](isos.md#http_version), [graph](isos.md#http_graph), [catalog](isos.md#http_catalog), [packages](isos.md#http_packages), [cores](isos.md#http_cores), [runtime](isos.md#http_runtime), and [presentations](isos.md#http_presentations) define their route payloads and side effects. The [node-event contract][doc:interfaces.server.isos.node-events] defines the eighth domain. The router is the source of truth for method/path pairs.

<a id="http_graph_pool"></a><a id="http_graph_pool--graph-pool-api-v1"></a><a id="doc-interfaces-server-isos-graph-pool-api-v1"></a>

## Graph pool API v1

[中文][doc:interfaces.server.isos.graph-pool-api-v1:zh] · [Active graph API](isos.md#http_graph)

The graph pool is the workspace for graph files under the local IsOS configuration directory. A deployment binding records only the selected pool name; the graph bytes exist only in the pool. All routes use the same loopback Host and Origin checks as the graph API. Saving the bound file changes its saved revision, so generated configuration must be refreshed with `PUT /api/isos/v1/graph` before Run. Saving does not start or stop a process.

<a id="http_graph_pool--get-apiisosv1graph-pool"></a>

### GET /api/isos/v1/graph-pool

Returns `data.graphs`, an array of `name`, exact-byte SHA-256 `revision`, and `version`, sorted by name. The pool accepts at most 128 drafts. Unsafe or oversized entries fail closed.

An empty pool returns:

```json
{
  "schema_version": "0.1.0",
  "ok": true,
  "data": {
    "graphs": []
  },
  "error": null
}
```

<a id="http_graph_pool--get-apiisosv1graph-poolname"></a>

### GET /api/isos/v1/graph-pool/{name}

Returns `data:{name,revision,graph}` for one draft. Names contain 1–48 ASCII letters, digits, hyphens, or underscores. An absent name returns 404.

<a id="http_graph_pool--put-apiisosv1graph-poolname"></a>

### PUT /api/isos/v1/graph-pool/{name}

Saves a `0.2.1` graph file. Saving regenerates [graph requirements][doc:sdk.node.requirements] from concrete node and adapter references, preserving the authored product range and rejecting different versions of one package. Start from the current robot demo with goal input, combined status, selected agent image, EOS Dispatcher and free spectator Vision returned by `GET /api/isos/v1/graph/new`, then send `{"schema_version":"0.1.0","revision":"","graph":<draft>}` to create a new name. To replace an existing file, send its exact revision returned by GET; the editor informs the user that saving to the same name replaces that file. A changed revision returns 409. Files may be incomplete while edited; Apply validates every saved node and its registered owner placement. Graphs are limited to 1 MiB.

The Web editor opens one named file from the pool. It combines the revision-checked selected owner catalog with the global catalog, so owner-only node types keep their settings and ports. Canvas positions and port mirroring are saved through the [graph layout API](#graph-layout); the last opened pool name remains browser-local. If that file disappears, the editor asks for a new name when saving.

<a id="graph-layout"></a><a id="doc-interfaces-server-isos-get-apiisosv1graph-poolnamelayout"></a>

### GET /api/isos/v1/graph-pool/{name}/layout

Reads visual geometry from config/graph-pool/web-ui-&lt;name&gt;.json, separately from the executable graph. The graph must exist; names use the same validation as graph-pool entries. Returns `data:{revision,layout}`. The revision is the layout file's exact-byte SHA-256, or an empty string when no layout file exists. Absent layouts return empty maps, including for `demo`; existing files are always read from disk without a bundled layout fallback. No file is created by GET. Missing graphs return 404; unsafe paths, invalid JSON or invalid stored layouts return 422. Normal graph API Host, Origin and authentication admission applies to both layout routes.

The layout contains required `schema_version:"0.1.0"`, `positions` and `mirrors`, with no other root fields. Both maps use canonical node paths: four segments for IsOS/EI and five for instance-scoped EOS. Each map permits at most 2048 entries; paths are at most 512 UTF-8 bytes and cannot contain empty, dot or parent segments. Each position has exactly finite numeric `x` and `y`, in canvas coordinates, each within ±1,000,000. Each mirror is a boolean; an absent mirror uses the editor default. Layouts are limited to 256 KiB. Entries do not grant node, routing or execution authority.

```json
{
  "revision": "",
  "layout": {
    "schema_version": "0.1.0",
    "positions": {
      "ei/cognition/context/robot": {
        "x": 1750,
        "y": 420
      }
    },
    "mirrors": {}
  }
}
```

### PUT /api/isos/v1/graph-pool/{name}/layout

Send `{"schema_version":"0.1.0","revision":<layout revision>,"layout":<layout>}`. Use an empty revision only for the first write. IsOS atomically replaces the layout file under the manager lock and returns the same data shape as GET. A stale layout revision returns 409 without overwriting the file. Unsupported request schema returns 400; invalid layout or an unsafe path returns 422. Missing graphs return 404. Saving layout neither changes graph bytes/revision nor requires Apply, and never starts, stops or commands hardware. Graph and layout saves are separate operations; a failed layout write can follow a successful graph save, and the client reports the failure rather than claiming the whole save succeeded.

<a id="http_graph"></a><a id="http_graph--graph-api-v1"></a><a id="doc-interfaces-server-isos-graph-api-v1"></a>

## Graph API v1

[中文][doc:interfaces.server.isos.graph-api-v1:zh] · [Node interface][doc:nodes.isos]

IsOS owns the saved graph and its exact-byte SHA-256 revision. All `/api/isos/v1/*` routes require loopback Host and Origin admission. JSON mutations use `schema_version: "0.1.0"`. Successful responses use `{ "schema_version": "0.1.0", "ok": true, "data": ..., "error": null }`; failures set `ok: false` and return a stable error code, safe message, and correlation ID. A stale revision returns 409, and graph admission failure returns 422.

`GET /api/isos/v1/graph` reads `{pool_name, revision, graph, read_only, diagnostics, warnings, missing_file}` from the bound pool file without modifying its bytes. If that file is missing, the response includes an editable flat-node starter draft, an empty revision, and `missing_file:true`. Save it under a pool name before Apply. `GET /api/isos/v1/graph/new` reads `graph-pool/demo.nodes.json` in the selected configuration directory, or uses the compiled software demo when the file is absent. An unreadable, unsafe, invalid or conflicted file rejects.

**Unavailable dependencies:** For a parseable saved graph, `GET /api/isos/v1/graph` still returns 200 when a package is missing, package verification fails or the selected owner catalog is unavailable. It preserves the graph and exact revision, sets `read_only:true` and returns diagnostics. Package failures retain their safe code, package ID, version, stage and graph path; other catalog failures use `selected_catalog_unavailable`. Warnings are empty when the catalog is unavailable; no edge admission is inferred. The selected catalog route still rejects unavailable catalogs, and validation, Apply and Run retain full admission checks.

`GET /api/isos/v1/graph/convert?revision=<sha256>` returns an unsaved `0.2.1` draft converted from a bound legacy graph only when `revision` matches its exact saved bytes. Conversion declares `robots` and `eos_instances`, scopes EOS node paths to their instance, and preserves registered type identity and package pins; identity collisions or mismatches are rejected. Save the draft through the normal graph-pool PUT using that revision; a concurrent edit returns 409. The workbench can open a legacy pool entry read-only and preview the same conversion. Its Save action checks the entry revision; Apply then verifies and binds the converted graph.

`POST /api/isos/v1/graph/validate` accepts `{schema_version, graph}` and returns `{valid, diagnostics}`. `PUT /api/isos/v1/graph` accepts `{schema_version, pool_name, revision}` and returns the applied `{revision, graph, pool_name, warnings}`. The revision must equal the named pool file's exact-byte digest. IsOS verifies the node paths, registered owner types, static links, package pins, and owner projections, publishes a generation, and binds the deployment to that pool file. A missing file returns 404; a stale revision returns 409. Legacy callers may still provide `{schema_version, revision, graph}`; this updates the currently bound pool file and should not be used by the editor.

After saving `demo` in the graph pool, Apply uses its returned revision. The digest below is illustrative; the caller copies the actual value from the pool GET response.

```json
{
  "schema_version": "0.1.0",
  "pool_name": "demo",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

`POST /api/isos/v1/graph/connection` previews one draft connection. It accepts `{schema_version, graph, source, output, target, input}` after the draft contains that input reference. `source` and `target` are canonical node paths (four segments for IsOS/EI, five for EOS); `output` and `input` are port names. It returns `{allowed:true, edge}` with the exact admitted `source`, `output`, `target`, `input`, route class, channel, and QoS fields, or `{allowed:false, diagnostic}`. Other required inputs and fixed binding targets may still be unconnected during this preview. The selected catalog must be available (503 otherwise); malformed API versions return 400. This read does not save the draft, and Apply repeats full admission.

The current saved graph format is `0.2.1`. See [saved node instances][doc:sdk.node.saved-instances] for placement and exact package references. The software demo imports no package and selects no EOS instance. Existing graph files are preserved by init. Live worker health is read through deployment status.

<a id="ei-eos-projection"></a><a id="doc-interfaces-server-isos-ei-to-eos-projection-compatibility"></a>

### EI-to-EOS projection compatibility

IsOS preserves the activation source `ei/bridge/output/<id>` in saved graphs, EI projections and EOS owner projections. The built-in forwarder and EOS ingress both declare this route; EOS validates the same canonical source at setup, preflight and Run. Projection converts EOS instance paths to the selected owner's local paths without renaming EI nodes. Package nodes and other sources still require their own admitted declarations and routes.

`POST /api/isos/v1/graph/validate` returns `warnings` alongside `valid`, `diagnostics`, and admitted `edges`. A missing registered required input is an `edge_required_input` warning at the input pointer, with target node and input name; it does not make the graph invalid or read-only. Connected edges still require full type and route admission. The warning never authorizes runtime delivery along a disconnected path.

<a id="http_owners"></a><a id="http_owners--owner-control-projection"></a><a id="doc-interfaces-server-isos-owner-control-projection"></a>

## Owner control projection

[中文][doc:interfaces.server.isos.owner-control-projection:zh] · [HTTP routes](isos.md) · [EOS control contract][doc:interfaces.server.eos.eos-control-admission]

<a id="http_owners--overview"></a>
**Overview:**

IsOS manages startup of the EI and EOS services and exposes a bounded projection of the selected EOS public control bridge for its Web UI. IsOS checks the active run and saved graph revision, resolves the bridge's loopback address from the verified graph, and forwards only public operations. EOS remains responsible for command admission and actuator safety. This route cannot select an arbitrary owner endpoint or supply a private grant.

<a id="http_owners--authentication"></a>
**Authentication:**

The caller must pass the IsOS loopback Host and approved Origin checks. The request carries no token or owner secret. The EOS control bridge requires a running deployment with a known run ID, matching saved graph bytes, and a running bridge process. The owner bridge performs its own admission.

<a id="http_owners--interfaces"></a>
**Interfaces:**

The EOS control route uses JSON for requests and replies. The IsOS [envelope](isos.md#http_envelope) has schema `0.1.0`; its `data` is the bounded EOS public reply, retaining EOS's `ok` and operation fields. Request bodies are at most 20,480 bytes and owner replies at most 65,536 bytes. The operation must be one of `discover`, `status`, `health`, `observe`, `time`, `result`, `primitive`, `primitive_typed`, or `manual`. Top-level `grant`, `token`, and `endpoint` fields are rejected. EOS's [control contract][doc:interfaces.server.eos.eos-control-admission] owns operation-specific fields and validation.

<a id="http_owners--routes"></a>
**Routes:**

### POST /api/isos/v1/owners/{core}/launch

IsOS starts its idle owner setup services on startup. To request or retry setup explicitly, send an empty POST with `core` set to `ei` or `eos`. EI starts its private setup service. EOS starts the setup service for the bound graph’s single EOS instance. The request returns when the selected services are ready. Repeating the request reuses running services. A fresh launch leaves the deployment stopped.

The response uses the standard envelope, for example `{"core":"eos","owners":["eos-primary"]}` in `data`. The loopback Host and Origin checks apply. An unknown core returns 400, a rejected Host or Origin returns 403, and an unavailable service returns 503. EOS launch also returns 503 if the manager cannot read the bound graph or resolve an EOS instance. EOS launch, Apply, and Run reject multiple EOS instances with HTTP 501 and the `multi_eos_not_implemented` diagnostic. Graph Check reports the same diagnostic with `valid:false`.

<a id="http_owners--post-apiisosv1ownerseoscontrol"></a>

### POST /api/isos/v1/owners/eos/control

The IsOS Web UI sends an EOS public operation as a JSON object. For example, `{"op":"time"}` returns `{"schema_version":"0.1.0","ok":true,"data":{"ok":true,"monotonic_ns":123},"error":null}` when EOS accepts it. Status `400` rejects malformed JSON or an unlisted operation; `403` rejects Host or Origin; `409` rejects a stale graph revision; `413` rejects an oversized request; `422` reports EOS rejection; `502` reports an invalid or oversized owner reply; `503` reports unavailable run, manager, endpoint, or bridge. A failure uses the same envelope, for example `{"schema_version":"0.1.0","ok":false,"data":null,"error":{"code":"owner_bridge_unavailable","message":"EOS bridge is unavailable","details":null,"correlation_id":"req-1"}}`.

<a id="http_packages"></a><a id="http_packages--packages-http-api"></a><a id="doc-interfaces-server-isos-packages-http-api"></a>

## Packages HTTP API

[中文][doc:interfaces.server.isos.packages-http-api:zh] · [Envelope](isos.md#http_envelope) · [Generic package contract][doc:sdk.package]

All routes require loopback Host/Origin admission. Requests and responses use `schema_version:"0.1.0"`. Install/link/preview never change the saved graph or active run. The package ID is data, never a parser switch.

| Method and route | Input | Success | Failure |
| --- | --- | --- | --- |
| `GET /api/isos/v1/packages` | Optional Boolean query parameters `include_uuid_store` and `include_historical`, both default false. | `data.installed` has named rows with exact pin and verification status. With `include_uuid_store=true`, `data.uuid_installed` lists verified schema 3 UUID receipts and each row’s `configurable` flag. Set both parameters to true to also include verified schema 4 receipts with `historical_attestation_sha256`. | 400 invalid query, 403 Host/Origin, 503 store error. |
| `GET /api/isos/v1/packages/updates/signed` | No parameters. | `data.rows` contains the highest installed pin per signed identity and verification context. Each row has `id`, `version`, `source`, `key_id`, `uuid_store`, optional `package_uuid`, `profiles` selecting that exact slot and `status`. `status` is `available`, `current`, `index_unavailable`, `authority_changed` or `unsupported`. An available row has an exact `candidate` with `id`, `version` and canonical manifest digest `release_sha256`. Discovery reads the verified local index and leaves installation to the preview and approval routes. | 403 Host/Origin rejection, 503 store or profile state unavailable. |
| `POST /api/isos/v1/packages/uninstall-preview` | JSON `{id, version, package_uuid?}` selects one exact installed slot. Omit the UUID for named storage. For UUID storage, send the installed receipt’s original manifest ID and full UUID. | `data` contains the exact selector, `receipt_sha256` and `approval`. The manager verifies the receipt and checks references without removing the release. | 400 invalid selector, 403 Host/Origin, 404 missing release, 409 verification or reference conflict, 503 store unavailable. |
| `POST /api/isos/v1/packages/uninstall` | Same selector plus the preview’s `approval`. | `data.removed` is true. The manager verifies the exact receipt and rechecks removal guards in the same locked operation as removal. | Same failures as preview. A stale or mismatched approval returns 409. |
| `GET /api/isos/v1/packages/catalog` | Optional `q` (up to 100 bytes), `offset` (default 0, maximum 100000) and `limit` (default 20, range 1–50). | `data.items` contains Package Center search records and `data.next_offset` is null or the pagination offset. | 400 invalid input, 403 Host/Origin rejection, 410 retired manifest, 502 catalog unavailable or invalid response. |
| `GET /api/isos/v1/packages/catalog/release` | `id` and `version`, with `latest` allowed for discovery. | `data` contains the approved manifest checked against the requested identity. | 400 invalid input, 403 Host/Origin rejection, 404 release missing or withdrawn, 410 retired manifest, 502 catalog unavailable or invalid response. |
| `GET /api/isos/v1/packages/sources` | No parameters. | `data.sources` lists configured source records, including disabled entries, sorted by ID. | 403 Host/Origin rejection, 503 configuration unavailable. |
| `POST /api/isos/v1/packages/sources` | Required `id`, `url` (HTTPS origin), `public_key` and `namespaces`. Optional `enabled` (default true), `index_schema` (default 1 for third-party sources, v2 for the official Center), `refresh_interval_seconds` (default 86400), `mirror` and `rotation_proof_file`. | `data` contains the newly saved source record. Use the refresh route to fetch and verify the index. | 400 invalid source or request, 403 Host/Origin rejection, 409 duplicate ID or trust policy conflicts with a retained index, 503 configuration unavailable. |
| `DELETE /api/isos/v1/packages/sources/{source}` | Exact source ID. | `data` contains the removed source record. The existing verified cache and installed receipts are retained. | 400 invalid ID, 403 Host/Origin rejection, 404 source missing, 409 still referenced as a mirror, 503 configuration unavailable. |
| `GET /api/isos/v1/packages/index/sources` | No parameters. | `data.sources` is the sorted array of enabled configured Center IDs. An absent source configuration produces an empty array. | 403 Host/Origin rejection, 503 invalid or unreadable configuration. |
| `GET /api/isos/v1/packages/index` | Configured `source`, optional `q`, `offset`, `limit` with the catalog search bounds. Optional `revalidate=true` enables refresh on access. Optional `owner` (`isos`, `ei`, `eos`), `contribution` (`node`, `type`, `service`, `adapter`, `graph`) and `compatible_only=true` filter before pagination. | `data.index` carries the source, revision, generation and expiry in Unix seconds, `expired`, `stale`, last refresh outcome, `last_success_at` (Unix seconds or null) and `age_seconds` (age since last known successful refresh or snapshot generation). `data.items` are exact release summaries, and `data.next_offset` is null or a continuation offset. | 400 invalid input, 403 Host/Origin rejection, 503 missing, disabled or unverifiable cache. |
| `GET /api/isos/v1/packages/index/release` | Configured `source`, exact `id` and `version`. | `data.index` carries the same snapshot status, `data.release` contains the approved manifest, and `data.discovery` is its discovery summary. `data.versions` lists up to 20 recent exact `{id,version}` pins from the same verified name history or exact manifest ID. | 400 invalid input, 403 Host/Origin rejection, 404 pin absent, 503 missing, disabled or unverifiable cache. |
| `POST /api/isos/v1/packages/index/refresh` | JSON object with the optional configured `source`. Send `{}` to refresh all enabled sources. | With `source`, `data` contains the source, verified revision, expiry and release count, with `via` when a mirror carried the refresh. In batch mode, `data.sources` contains records sorted by source, each with `source`, `status` (`refreshed` or `failed`), `index` (verified cache status or null), and `error` with `code` and `message` on failure. A completed batch returns HTTP 200, including partial failures. | 400 invalid input, 403 Host/Origin rejection, 503 unavailable settings or failed single-source refresh. |
| `POST /api/isos/v1/packages/preview-download` | Exact `id`, `version` and optional signed `center`. Optional Boolean `uuid_store` defaults to false and requires `center` when true. | Selected asset URL, size, SHA-256, publisher/source, trust state and an approval digest. A UUID preview adds `package_uuid` and `plan.uuid_store:true`. This route does not download assets. | 400 invalid or incompatible release. |
| `POST /api/isos/v1/packages/install` | Exact `id`, `version`, `approval`, and the preview’s optional `center` and `uuid_store`. | Verified path and updated named inventory. A UUID install adds `data.uuid_receipt` with the verified receipt and `configurable`. | 400 missing/stale approval or missing required Center, 409 duplicate named pin, 422 unsupported contract or unsafe asset. |
| `POST /api/isos/v1/packages/link` | Exact `id`, `version`, absolute `path`, optional absolute `manifest`. | Verified link receipt and inventory. | 400 malformed; 409 duplicate pin; 422 unsupported or changed payload. |
| `POST /api/isos/v1/packages/preview-link` | Absolute bundle `path`, optional `manifest`. | `id`, `version`, `ready`, bounded `issues`; no publication. | 400 malformed; 422 unsafe bundle. |
| `GET /api/isos/v1/packages/config?id=<id>&version=<version>` | Exact installed pin in query. | `data` contains `descriptor`, `toml`, parsed `values`, and `revision` for this deployment and pin. | 422 missing or invalid descriptor or configuration. |
| `POST /api/isos/v1/packages/config/validate` | `schema_version`, exact `id` and `version`, and exactly one of `toml` or `values`. | `data.valid` and bounded `data.diagnostics`; does not save. | 400 malformed edit; 422 missing configuration. |
| `POST /api/isos/v1/packages/config/check` | Same draft as config validation. Optional query `graph_revision` selects a saved graph revision. Optional `graph` names a graph pool file and requires `graph_revision`. | `data.valid`, `data.diagnostics` and `data.package_check` with state `passed`, `rejected`, `failed` or `skipped`. Does not save. | 400 malformed request, 503 checker busy. |
| `GET /api/isos/v1/packages/config/check-status` | Exact `id`, `version`, saved `graph_revision`, and optional graph pool name `graph`. | `data.state` (`checked`, `unchecked` or `not_declared`), `data.config_revision`, and `data.graph_revision`. | 409 stale graph revision, 422 unavailable package selection. |
| `GET /api/isos/v1/packages/config/check-history` | Exact `id` and `version`. Pass the full UUID as `id` for UUID storage. | `data.entries` contains up to 20 recent explicit Check outcomes for this deployment and slot, newest first. Each entry has `timestamp`, `scope`, `state` and, when present, `message`, `reason`, `correlation_id` and `receipt_sha256`. | 400 invalid selector, 403 Host/Origin rejection, 503 history unavailable. |
| `PUT /api/isos/v1/packages/config?id=<id>&version=<version>` | Same edit plus the current `revision`; query and body identity must match. | Saved `revision` and `toml`; a changed configuration needs Apply before Run. | 400 malformed or mismatched edit; 409 stale revision or invalid configuration. |

The explicit refresh and access-time revalidation follow the selected origin’s configured transport. When a mirror is configured, IsOS validates the response and caches it under the origin. See [signed source configuration][doc:packages].

Signed release summaries include the publication namespace in `publisher`, contributed `owners` and `contributions`, and `availability`. The availability `state` is `compatible`, `incompatible` or `unknown`, with a `reason` when applicable. The reasons are `incompatible_isos_version`, `no_matching_asset` and `unsupported_release_metadata`. This summary describes catalog metadata and host asset selection. Owner capability and dependency admission remain part of the install and Apply workflow.

For a signed Center selection, `data.preview.release_sha256` is the canonical manifest digest. The update review checks this digest against the listed candidate before presenting approval.

For a selection Check, IsOS loads the named graph or the deployment’s bound graph and compares the saved revision. A stale revision returns HTTP 409. IsOS derives the package and service selection from that graph, then binds a successful check to its verified package inventory, the submitted configuration and declared external inputs. Save the same configuration and Apply can reuse that result. A Check without a graph revision checks the draft alone.

For a release in UUID storage, pass the full UUID as `id` to read, validate, check or save configuration. The saved document returns the original manifest `id` and an additional `package_uuid`. Configuration values keep the original `[package].id`. Selection Check and status resolve the exact slot from the saved graph, where either its manifest ID or its bound UUID identifies that slot.

An explicit check records a deployment-scoped `package_config_checked` event for the verified slot. It includes the scope, outcome and sanitized result message when present. A failed execution uses the same manager code in `package_check.reason` and the first diagnostic. Check and its retained history include a fixed message for that code. See the [checker contract][doc:sdk.package.configuration] for the execution codes.

This read-only status resolves the saved configuration and matches its current inputs to the last successful selection receipt. Declared checker files are included by content, independent of the TOML revision. Missing or modified inputs can return `unchecked` without running the checker. The editor displays the status only for its exact saved graph and configuration revisions.

Overlapping explicit Checks can share an outcome after IsOS verifies matching request inputs in the same deployment and scope. The overlap window is 30 seconds and uses the host boot clock. A new request after a rejection or execution failure runs the checker again. A successful selection result can serve subsequent Check and Apply requests for the same parsed checker values, verified package closure, selected services and file contents. The `config_revision` still describes the saved TOML bytes. A formatting-only save therefore requires Apply before Run even if Check remains passed.

The IsOS server validates draft values against the verified configuration descriptor and exact package ID. It does not contact EI or EOS, execute package helpers, or save the draft. A diagnostic can include a JSON Pointer in `path`, such as `/services/camera/width` for an integer outside the declared bounds. A whole-document error can omit the path. Selection-dependent requirements remain part of graph admission.

```json
{
  "schema_version": "0.1.0",
  "id": "vendor/sample-a",
  "version": "1.2.3",
  "path": "/absolute/bundle",
  "manifest": "/absolute/bundle/release.json"
}
```

The download preview also contains `plan`. Each entry in `packages[]` records `id`, `version`, `installed` and optional local `source`. `download_bytes` is the aggregate download size. `installed_bytes` and `peak_bytes` are byte bounds or null when unknown. Its `approval` binds the full dependency plan, including selected asset identities. The top-level approval is this same plan digest. Install recomputes the plan and rejects stale approval before fetching or building. The workbench shows the package versions, dependency aliases and disk bounds before confirmation. These package client fields are owned by `contract/client/packages.v0.1.4.ts`. For signed installs, `plan.center` carries `source`, `key_id`, `revision`, `snapshot_sha256` and `expires_at`. Newly acquired package receipts carry the same provenance.

A signed UUID plan entry includes `dependency_aliases` when the Center’s reviewed name history resolves an exact dependency under a different manifest name. Map keys are the names declared in that entry’s manifest and values are the resolved manifest names. The UUID receipt retains the same map for offline verification. See [package dependencies][doc:sdk.package.package-release-contract] for edge identity and exact-name precedence.

When a signed Center uses version 2, index search and release inspection support [signed package names][doc:packages]. Signed preview and install accept an attested alias with an exact version. The plan and installed receipt retain the original release ID. Send the same requested ID, version, Center and storage mode with the preview’s approval digest when installing. Verified UUID inventory reads disk without contacting a Center. It omits a slot if its receipt or payload fails verification.

A successful link returns `{"schema_version":"0.1.0","ok":true,"data":{"verified":true,"source_kind":"local_link"},"error":null}` plus the documented receipt and inventory fields. A contribution missing required registered declarations fails admission. Package removal refuses saved or active exact-pin references. Fields of the release, receipt, resources, and diagnostics are authoritative under [package interfaces][doc:sdk.package].

The approval digest binds the package ID, version, source commit and URL, and selected asset URL, size, and SHA-256. Install checks current live metadata or reloads the selected verified index and rejects stale approval before downloading. The [package operator guide][doc:packages] owns CLI approval and offline archive options.

<a id="http_presentations"></a><a id="http_presentations--presentation-http-route"></a><a id="doc-interfaces-server-isos-presentation-http-route"></a>

## Presentation HTTP route

This contract is for local clients requesting a representation of one active graph output. The route is implemented but no owner currently registers verified public descriptors, so a valid current request returns 503. The [data type][doc:sdk.isos.generic-output-data-selection] and [descriptor][doc:sdk.isos.presentation-descriptor-boundary] contracts define the internal selection boundary.

<a id="http_presentations--authentication-and-request"></a>

### Authentication and request

`POST /api/isos/v1/presentations/select` requires loopback Host/Origin admission. It accepts a JSON body with `schema_version: "0.1.0"`; unknown fields and malformed JSON fail. The shared [envelope](isos.md#http_envelope) defines errors and correlation IDs.

| Field | Type / unit | Purpose and validation | Absence/default |
| --- | --- | --- | --- |
| `schema_version` | string / version | Must equal `0.1.0`; numeric values fail with `unsupported_schema_version`. | Required. |
| `node_path` | string / graph path | Canonical output owner path (four segments for IsOS/EI, five for EOS); bounded and validated. | Required. |
| `port` | string / output port ID | Identifies one output; bounded and validated. | Required. |
| `accept` | nonempty array / renderer methods | Client-supported `json`, `text`, `chart`, `image`, `canvas`, `overlay`, or `audio`; order is preference. | Required. |
| `run_id` | string / run identity | Must match the active run. | Required. |
| `graph_revision` | string / SHA-256 | Must match the active revision. | Required. |

```json
{
  "schema_version": "0.1.0",
  "node_path": "isos/eos_interface/gate/front",
  "port": "preview",
  "accept": ["image", "canvas"],
  "run_id": "r7-cde",
  "graph_revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

<a id="http_presentations--current-results"></a>

### Current results

Malformed selection returns 400 `invalid_request`; wrong schema returns 400 `unsupported_schema_version`. A stale run or revision returns 409 `revision_conflict`. A current request with no registered descriptor returns 503 `owner_unavailable`:

```json
{
  "schema_version": "0.1.0",
  "ok": false,
  "data": null,
  "error": {
    "code": "owner_unavailable",
    "message": "presentation owner has not registered a public delivery descriptor",
    "details": null,
    "correlation_id": "req-43"
  }
}
```

[中文][doc:interfaces.server.isos.presentation-http-route:zh]

<a id="http_runtime"></a><a id="http_runtime--runtime-api-v1"></a><a id="doc-interfaces-server-isos-runtime-api-v1"></a>

## Runtime API v1

[中文][doc:interfaces.server.isos.runtime-api-v1:zh] · [Stop proof](isos.md#core_dependent_stop) · [Log cursors](isos.md#manager_log_cursors)

**Implemented on the IsOS side:** IsOS owns deployment command admission, status, and bounded log reads. All routes require loopback Host/Origin admission. The common HTTP envelope is `{schema_version:"0.1.0",ok,data,error}`; errors carry stable `code`, safe `message`, and `correlation_id`. A command returns only after the manager responds, and a stop result is never called confirmed without owner proof.

<a id="http_runtime--get-apiisosv1runtimeprocess-status"></a>

### GET /api/isos/v1/runtime/process-status

Every process entry includes the required numeric `restarts` field. Owner-managed and package-service entries use `0` because they are not automatically restarted within the run; an available explicit counter is preserved. This keeps the same client contract valid for package-backed graphs and their live status stream.

Returns the manager's status including saved and active revisions, process state, run ID, and retained terminal outcome. Example response shape: `{"schema_version":"0.1.0","ok":true,"data":{"state":"stopped","run_id":null,"processes":[],"packages":[]},"error":null}`. `packages` is an array of exact `{id,version,path}` graph pins; an empty array means no selected pins. Additional health fields follow the [status contract](isos.md#core_dependent_stop).

The manager keeps status responsive while Run or Restart validates the installed package files and starts owners. These commands reuse verified packages on disk and never rebuild source packages. During startup, status returns `state:"starting"`, `startup_phase` describing the active step, such as `waiting_for_setup`, `validating_graph`, `starting_package_services`, `starting_owner:eos-primary`, or `confirming_run`, and null `run_id` and `active_revision`. Stop fences startup and status reports `state:"stopping"` until it completes. Simultaneous read-only status polls for the same deployment share one pending manager request. A partially started or unavailable owner is reported as `state:"degraded"` with process details after the command completes. A stopped or unresponsive manager returns 503. Clients use `run_id` and `active_revision` to fence each read and refresh after a command reply.

The owner-managed status adds optional boolean `data_admission_open` (no unit). It is true only after complete startup and before Stop begins. Missing or false closes Vision access in a degraded deployment; a running legacy deployment retains its existing behavior. Stop persists this fence before contacting owners, so failed Stop cannot reopen data access. Consumer degradation may leave it true while independent sources continue.

An active session-aware deployment also reports `core_sessions` as an object from configured core instance keys to their [persisted session IDs][doc:design.isos.runtime.deployment-id]. The field is absent or null for sessionless status.

<a id="http_runtime--get-apiisosv1runtimestatusws"></a>

### GET /api/isos/v1/runtime/status/ws

The browser upgrades this read-only route to WebSocket. The same loopback Host and approved Origin admission as the HTTP API applies at upgrade; there are no query parameters, client messages, or credentials. The first event is sent immediately. Each `snapshot` contains the raw `data` shapes of [process status](#http_runtime--get-apiisosv1runtimeprocess-status) and [system health](#http_version--get-apiisosv1systemhealth), without HTTP envelopes:

```json
{
  "type": "snapshot",
  "sequence": 1,
  "process_status": {
    "schema_version": "0.1.0",
    "state": "stopped",
    "run_id": null,
    "processes": []
  },
  "system_health": {
    "service": "isos",
    "api_schema_version": "0.1.0",
    "state": "ready",
    "owners": []
  }
}
```

IsOS probes at most every 200 ms and sends a new event only when either projection changes. `sequence` is a positive integer starting at one per connection, not a durable cursor. If a projection fails, the server sends `type:"error"` with the next sequence and `error:{"code":"status_unavailable","unavailable":["process_status"]}`; the `unavailable` array may contain `process_status`, `system_health`, or both. Recovery sends a complete snapshot. A WebSocket ping occurs every 15 seconds. Closing the socket ends its probes; clients reconnect and use HTTP status routes as fallback. These snapshots report state, not graph admission, readiness, or Stop proof.

<a id="http_runtime--post-apiisosv1runtimecontrol"></a>

### POST /api/isos/v1/runtime/control

Request `{"schema_version":"0.1.0","operation":"stop","revision":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}`. `operation` is `run`, `start`, `stop`, `stop_dispatcher`, or `restart`; `revision` is an optional exact saved-byte SHA-256 fence for whole-deployment operations. For `stop_dispatcher`, `revision`, `eos_instance`, and `dispatcher` are required. `eos_instance` is the saved EOS instance ID; `dispatcher` is the dispatcher node ID within that instance, without a path prefix. For example, `{"schema_version":"0.1.0","operation":"stop_dispatcher","revision":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","eos_instance":"primary","dispatcher":"control"}` stops that Dispatcher's admission and bound hardware parts. The two dispatcher fields are invalid for other operations. Successful `data` is the manager's operation result. A stale revision returns 409; owner failure or uncertain stop returns a structured fault and never claims success. This route cannot bypass EOS actuator admission.

<a id="http_runtime--get-apiisosv1runtimelogs"></a>

### GET /api/isos/v1/runtime/logs

Reads bounded sanitized JSONL with query `source`, `cursor`, `limit`, `level`, and optional current-run `view`. Example request: `GET /api/isos/v1/runtime/logs?source=all&limit=100&level=info`; `data` contains `lines`, `next_cursor`, and `rotated`. EOS and EI sources are read from IsOS's durable owner log pools, so a new UI connection can page through retained startup and runtime records. `limit` is at most 200 records and 64 KiB per call; a rotated cursor is explicit. See [log cursors](isos.md#manager_log_cursors) for current-run anchors and gap diagnostics.

<a id="doc-interfaces-server-isos-managerlogcursors"></a><a id="manager_log_cursors"></a><a id="manager_log_cursors--current-run-log-cursors"></a><a id="doc-interfaces-server-isos-logcursors"></a><a id="log_cursors"></a><a id="log_cursors--current-run-log-navigation--p07-ui-contract"></a><a id="log_cursors--selection-and-ordering"></a><a id="log_cursors--rows-errors-and-bounds"></a>

The log API reads IsOS's manager JSONL and its bounded EOS and EI owner log pools, then merges accepted records by timestamp. EOS and EI provide a filtered owner page over their private sockets; IsOS stores selected records before serving UI readers. A continuation cursor is opaque to clients and signed by IsOS. It binds the source filter, run identity, file identities, and offsets; a forged token is rejected. A changed run or replaced file produces a gap diagnostic and starts at a safe boundary. Logs are observations, not proof of worker health; use deployment status for that.

**Operation progress:** `operation_progress` events describe selected-catalog checks, node-option resolution, owner configuration readiness checks, graph preparation and deployment startup while work is pending. IsOS emits INFO `started`, emits JSONL-only flow `waiting` observations every two seconds while pending (subject to the configured detail/sampling policy), then emits INFO `completed` or WARN `failed`. Readable logs retain the start and terminal status once, without repeated waiting lines. Human-readable messages name the stage and elapsed time. Completion is recorded only after that stage's boundary acknowledges success; an error or cancellation cannot produce a successful completion. Waiting means the operation is still pending, not that its dependencies are healthy, and completed catalog or readiness checks do not establish deployment readiness. A completed readiness check may report that an owner is unready. Records omit credentials and private paths.

| Progress field | JSON type / unit | Meaning |
| --- | --- | --- |
| `fields.stage` | string / — | `selected_catalog`, `node_options`, `readiness`, `graph_preparation`, `launch_selection`, `package_services`, `isos_workers`, or an owner key (`ei`, `eos`, `eos-<instance-id>`). |
| `fields.status` | string / — | `started`, `waiting`, `completed`, or `failed`. |
| `fields.elapsed_ms` | nonnegative integer / ms | Elapsed duration measured with the manager's monotonic clock. |

The completed-stage `deployment_run_stage` timing events remain available alongside operation progress; their existing fields and meaning are unchanged. After all selected owners and IsOS workers start and the receipt with `pending:false` is persisted, INFO `deployment_run_ready` records “Deployment running: all selected owners and services are ready” with empty `fields` and the normal run ID context; this identifies the successful Run boundary, not Stop proof.

**Run timing:** IsOS records completed measured stages as INFO `deployment_run_stage` events in the deployment manager log. `fields.stage` is a string naming `graph_preparation`, `launch_selection`, `package_services`, or the owner key (`ei`, `eos`, or `eos-<instance-id>`); it has no unit. `fields.elapsed_ms` is a nonnegative integer duration in milliseconds measured with the manager's monotonic clock. `fields.ok` is a required Boolean describing that measured stage's success. The fields are diagnostic observations, not readiness or Stop proof; a missing stage record does not establish that the stage completed. `graph_preparation` covers graph validation, rendering and generation checks; `launch_selection` covers final package selection and launch-request preparation; `package_services` covers selected package-service startup; each owner key measures that owner's Run exchange. Compare these records to locate a slow Run.

In an idle `manager_session` log view, IsOS includes retained EOS and EI pool records from earlier manager sessions, even when their `run_id` differs from the current manager session ID. IsOS's own records stay bound to the current manager session. Once a deployment run is selected, its `deployment_run` view includes only records for that exact run ID from all three sources. A source or severity filter applies inside either scope; neither an old owner record nor a visible log line grants run control.

While process status is `starting`, the current-log view uses the receipt's run scope when a receipt exists, otherwise the current `manager_session`. During Restart, the prior receipt can remain selected until Stop is confirmed; writing the candidate's pending receipt selects its new diagnostic scope. These startup records are observations only: runtime `run_id` remains null until the deployment is ready. A log-scope transition resets the cursor; outside startup, the existing last-admitted-run history selection remains unchanged. `GET /api/isos/v1/runtime/logs?view=current` selects `manager_session` before any run is admitted and `deployment_run` afterward. The last admitted run remains selected across Stop and manager restart until another run is admitted. The manager anchor selects the first retained package or Apply failure before launch; validation-only failures do not qualify. The deployment anchor selects the first retained ready or failure event, ordered by IsOS reception sequence across sources. A pending anchor has null `event`; available progress records may still appear in `lines`; an unavailable anchor reports `log_anchor_unavailable`. Once found, the anchor is independent of detail filters and `lines` follow it. A filtered empty page with an advancing cursor and no diagnostic means no matching detail, not lost records.

| UI input or owner field | JSON type / unit | UI validation and use |
| --- | --- | --- |
| `view` | literal `current` / — | Required for current-run navigation; any other value is an IsOS error. |
| `source`, `level` | source ID or `all`; severity enum / — | Default `all` and `info`; filter detail only. Do not use source/level to select an anchor. |
| `node_path` | canonical saved-graph node JSON Pointer / — | Optional exact filter, at most 512 UTF-8 bytes; reject malformed or member pointers before request. A rejected filter returns HTTP 400 `log_node_path_invalid` at `/query/node_path`. |
| `correlation_id` | ASCII ID / — | Optional identity filter, 1–64 letters, digits, `_` or `-`. A canonical foundation ID matches itself and complete-segment descendants; legacy IDs match exactly. Never free-text search. A rejected filter returns HTTP 400 `log_correlation_id_invalid` at `/query/correlation_id`. |
| `limit` | integer / events | Default 100, range 1–200; clamp UI input before request. |
| `cursor`, `next_cursor` | opaque ASCII string / position | Incoming cursor is at most 512 bytes; pass the returned value unchanged with the same query. Never parse or store across runs; changed filters reset it. Reusing a filter-mismatched cursor returns HTTP 400 `log_cursor_filter_mismatch` at `/query/cursor`; a malformed or tampered cursor returns `log_cursor_invalid` at the same path. The fixed diagnostic omits the token and filter values. |
| `scope` | object `{kind,run_id,active_revision}` / — | Required; `kind` is `manager_session` or `deployment_run`, ID is 1–64 ASCII bytes, active revision is a digest or null. Identity selects log history, not live health. |
| `process-status.run_id`, `run_id_state` | string or null; enum / run identity | `run_id_state` is `none`, `known` or `unavailable`; only `known` has the last admitted run ID, 1–64 ASCII bytes. `none` permits manager scope; `unavailable` blocks a current-run claim. |
| `anchor` | object `{kind,state,event}` / — | Required; pending/unavailable has null event, found has a complete sanitized log event. Pinned above all filters. |
| `lines`, `rotated` | event array; Boolean / — | At most `limit` same-scope events strictly after anchor; `rotated` alone does not mean loss. |
| `diagnostics` | array of `{code,count}` / lost events | `code` is `log_run_changed`, `log_cursor_expired`, `log_collector_gap` or `log_anchor_unavailable`; nonnegative count or null if unknown. Show a persistent accessible notice for loss or run change. |

IsOS publishes the new run scope before starting children. HTTP 500 `log_scope_publish_failed` at `/run_id` means scope publication was uncertain, not that the previous run remains current. Re-read process status and `view=current` before selecting a run; no child readiness follows from that error.

**Indexed operation tracking:** Use the existing `correlation_id` filter with a [canonical foundation scope][doc:sdk.foundation] to retrieve that scope and its descendants across the selected sources/run. For example, querying `id1_0123456789abcdef0123456789abcdef_1` can include `_1_2`, but not sibling `_10` or another root. Matching compares parsed segments, not raw string prefixes. Unknown/malformed candidate IDs cannot broaden the scope; noncanonical legacy queries remain exact. Cursors retain their original query/filter binding, so changing the scope requires a fresh cursor. The `correlation_unavailable` HTTP marker is not a tracking scope.

### POST /api/isos/v1/runtime/logs/browser

Persists best-effort UI diagnostics through the deployment log writer under the selected root data tree. Send `{schema_version:"0.1.0",entries:[{timestamp,level,event_code,message}]}`. A batch has 1–16 entries and at most 32 KiB; timestamps are RFC3339 UTC with `Z`, messages have 1–2048 UTF-8 bytes without control characters, event codes have 1–64 lowercase letters/digits/underscores, and severity uses the shared five levels. Unknown fields and invalid batches return 400; oversized bodies return 413; the process-wide 64-entry/second limit returns 429. Normal Host/Origin admission applies. Success returns `data.accepted`; storage failure returns 500.

IsOS supplies the source `isos.ui.browser@aether-v0.2.3`, reception timestamp, and current server scope; the browser cannot supply owner/run authority. The producer timestamp is retained as `fields.client_timestamp`. The configured severity floor applies before persistence. Eligible operational records enter readable `isos.log`; JSONL detail follows the shared policy. A valid accepted batch may contain records filtered by that policy. UI records are diagnostic text and never readiness or Stop evidence. The browser batches once per second, retains a bounded local ring, and drops failed batches without replay or recursive logging.

### GET /api/isos/v1/runtime/logs/ws

The browser upgrades this read-only route to WebSocket to follow current-run logs. The route accepts the same `source`, `level`, `node_path`, `correlation_id`, `cursor`, and `limit` query fields as the current log read. A `page` message contains the same current log page as the HTTP `data` field, including its opaque `next_cursor`, scope, anchor, and gap diagnostics. The server advances the cursor and emits pages when rows, scope, or anchor change; it probes at most every 200 ms and pings every 15 seconds. A failure emits `{"type":"error","status":503,"error":{"code":"log_scope_unavailable"}}`. The same loopback Host and approved Origin admission applies. The client closes the socket when the log panel is hidden and reconnects from its last cursor. HTTP remains available for bounded historical reads and environments without WebSocket support.

`schema_version` is string/— and must equal `0.1.0` on mutations; `operation` is string/— and required; `revision` is an optional string/SHA-256 for whole-deployment control and required for `stop_dispatcher`; `eos_instance` and `dispatcher` are required only for `stop_dispatcher`; `cursor` is opaque string/— and never parsed by clients; `level` is one of five shared severities. These fields separate a saved edit from the active run and keep log reads bounded. Stop, readiness, and errors are observable through the manager result and the deployment event stream.

<a id="http_runtime--failure-example-and-field-contract"></a>
**Failure example and field contract:**

For `POST /api/isos/v1/runtime/control`, an illustrative structured failure is:

```json
{
  "schema_version": "0.1.0",
  "ok": false,
  "data": null,
  "error": {
    "code": "invalid_request",
    "message": "operation must be run, start, stop, stop_dispatcher, or restart",
    "details": null,
    "correlation_id": "req-42"
  }
}
```

`operation` is required `run`, `start`, `stop`, `stop_dispatcher`, or `restart`; `run` and `start` select the same manager start operation. `revision` is an exact saved-byte fence, required for scoped Dispatcher Stop. `cursor` is opaque, and `limit` is a bounded record count. A successful control response contains the manager operation data inside the shared envelope. The example correlation ID is generated per failure; see [HTTP](isos.md#http_envelope) for common envelope fields and status mapping.

<a id="http_version"></a><a id="http_version--version-and-health-api"></a><a id="doc-interfaces-server-isos-version-and-health-api"></a>

## Version and health API

[中文][doc:interfaces.server.isos.version-and-health-api:zh]

**Implemented on the IsOS side:** IsOS owns the local compatibility identity and owner connection overview. All three routes require loopback Host/Origin admission and use the shared schema-0.1.0 structured HTTP envelope. None of these routes launches another core.

### GET /api/isos/v1/system/ui-config

Returns the selected `default_interface`, `locale`, resolved `api_origin`, and `poll_interval_ms` in the shared envelope. Web and terminal clients use this read-only configuration without inspecting deployment files. The normal Host/Origin checks apply; invalid local configuration returns 500.

<a id="http_version--get-apiisosv1systemversion"></a>

### GET /api/isos/v1/system/version

Returns the independent API schema, IsOS package version, and bundled local version-support map. Example response: `{"schema_version":"0.1.0","ok":true,"data":{"api_schema_version":"0.1.0","isos_version":"0.2.3","version_support":{"schema":"isos.version-support@v2","product_version":"0.2.3","target_graph_format":"0.2.1","isos_http_schema":"0.1.0","package_contract":"isos.package@v1","package_schema":"0.2.3"}},"error":null}`. The version map is compiled from `contract/version-support.toml` and does not contact GitHub. Package inventory and exact release metadata come from the IsOS package manager, not this build map. Clients reject an unsupported `api_schema_version`; a product version is not a wire compatibility test. A rejected Host or Origin returns a safe structured 403 error.

| Field | Type / unit | Purpose and validation | Absence/default |
| --- | --- | --- | --- |
| `api_schema_version` | string / contract version | Exact current IsOS HTTP envelope schema, `0.1.0`. | Required. |
| `isos_version` | string / product SemVer | Installed IsOS source package version; independent of HTTP. | Required. |
| `version_support.schema` | string / identity | Bundled map contract, `isos.version-support@v2`. | Required. |
| `version_support.product_version` | string / product SemVer | Must match the built IsOS package version. | Required. |
| `version_support.target_graph_format` | string / graph format | Target saved graph format for this build; `0.2.1`. | Required. |
| `version_support.isos_http_schema` | string / contract version | Must match this response's HTTP schema. | Required. |
| `version_support.package_contract`, `.package_schema` | strings / package contract | Exact manifest identity and schema accepted by the current package reader. | Required. |

<a id="http_version--failure-example-and-field-contract"></a>
**Failure example and field contract:**

For `GET /api/isos/v1/system/version`, an illustrative structured failure is:

```json
{
  "schema_version": "0.1.0",
  "ok": false,
  "data": null,
  "error": {
    "code": "unauthorized",
    "message": "unauthorized",
    "details": null,
    "correlation_id": "req-42"
  }
}
```

The route has no request body and no query fields. The example correlation ID is generated per failure; see [HTTP](isos.md#http_envelope) for common envelope fields and status mapping.

<a id="http_version--get-apiisosv1systemhealth"></a>

### GET /api/isos/v1/system/health

Returns IsOS `state:"ready"` and a bounded `owners` array for EOS and EI. Each available entry has `core`, `state`, and nullable `run_id` and `revision` from the owner's private `GET /v1/health`; an unavailable entry has `core`, `state:"unavailable"`, and a reason. An idle owner has null run identity. An owner may report `state:"starting"` before its private socket is available. Managed owners expose `processes`, an inventory of actual launch targets with `id`, `state`, and optional `pid` and `kind`. `current_process` names the current launch target when known. The setup HTTP listener answers launch health requests independently of the runtime operation. The manager verifies setup health before admitting Run. The shared WebSocket status snapshot uses the same owner fields. A selected owner's identity is surfaced before IsOS requests its catalog or other inner configuration. This quick overview does not claim deployment readiness or Stop proof; use runtime process status for the fenced run. Owner probes run concurrently in stable owner order, with a 500 ms timeout per probe. A slow or absent owner is shown as unavailable while the IsOS HTTP server remains responsive.

<a id="manager_protocol"></a><a id="manager_protocol--manager-ipc-v1"></a><a id="doc-interfaces-server-isos-manager-ipc-v1"></a>

## Manager IPC v1

[中文][doc:interfaces.server.isos.manager-ipc-v1:zh] · [Boundary index](isos.md) · [Runtime HTTP](isos.md#http_runtime)

<a id="manager_protocol--overview"></a>
**Overview:**

The IsOS CLI and loopback HTTP server call the IsOS-owned manager over an owner-only Unix socket. This wire is `isos.manager@v1`; it is separate from HTTP schema, graph version, and owner setup. The manager serializes deployment mutations.

Start and restart validate the saved `0.2.1` graph and its exact byte revision before preparing a launch; current owner-local readers receive their separately versioned `0.2.1` projections. The resulting deployment plan always uses managed admission, including control grants and owner readiness checks.

<a id="manager_protocol--authentication-and-transport"></a>

### Authentication and transport

The socket checks same-UID peer identity. A request is one bounded newline-delimited JSON object with a deadline; an oversized, malformed, timed-out, or unknown operation fails before dispatch. The socket is private and must never be projected into a browser endpoint.

The manager admits at most 16 incomplete clients, each with a two-second total intake deadline and a 2,000,000-byte request limit including the newline. An independent reader queues at most 16 complete requests for serialized dispatch, so an idle or partial request does not prevent another client's status or Stop request from being received. Time spent waiting in the complete-request queue does not consume the intake deadline. Excess connections or requests close without dispatch. Replies have a two-second total write deadline. These transport bounds do not shorten a dispatched lifecycle operation's own deadline or establish a Stop outcome.

<a id="manager_protocol--interfaces"></a>
**Interfaces:**

The request has `schema_version:"0.1.0"`, snake-case `op`, and the payload belonging to that operation. Extra fields in a typed payload are rejected. Example stop request:

```json
{
  "schema_version": "0.1.0",
  "op": "deployment_stop",
  "payload": {
    "deployment": "default",
    "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
  }
}
```

The response has `schema_version:"0.1.0"`, `ok`, operation-specific `data`, and optional `error` with stable `code`, safe `message`, and `correlation_id`. Example failure:

```json
{
  "schema_version": "0.1.0",
  "ok": false,
  "data": null,
  "error": {
    "code": "revision_conflict",
    "message": "request conflicts with current state",
    "correlation_id": "req-42"
  }
}
```

| Field | Type / unit | Purpose and validation |
| --- | --- | --- |
| `schema_version` | string / version | Required, exactly `0.1.0`. |
| `op` | closed snake-case string / none | Selects one operation and payload type; unknown values reject. |
| `payload.deployment` | slug string / none | Selects a manager-owned deployment; required for deployment and append operations. |
| `payload.revision` | optional string / SHA-256 | Exact saved-byte fence for deployment mutations; absence accepts the current saved revision. |
| `payload.service_id` | string / none | Required only for service target/log operations. |
| `payload.cursor` | optional opaque string / none | Service log continuation; clients do not decode it. |
| `payload.limit` | optional unsigned integer / records | Bounds a service log read. |

<a id="manager_protocol--operations"></a>

### Operations

No-payload operations: `manager_identity`, `manager_shutdown`, `services_list`, `services_validate`, and `services_status`. Deployment operations: `deployment_start`, `deployment_restart`, `deployment_stop` use `deployment` and optional `revision`; `deployment_status` and `deployment_active_packages` use `deployment` only. Service mutations: `services_start`, `services_stop`, `services_restart` use `service_id`; `services_logs` adds optional `cursor` and `limit`. A cross-operation field such as `service_id` in `deployment_stop` is invalid. A stop is confirmed only by owner proof; see [dependent stop](isos.md#core_dependent_stop).

`deployment_stop_dispatcher` requires `deployment`, the exact active `revision`, `eos_instance` ID, and `dispatcher` node ID. The manager verifies that the saved graph contains that Dispatcher in the selected EOS instance and forwards a local `eos/dispatcher/parts/<dispatcher>` identity to that EOS owner. It returns the owner’s Stop result for that Dispatcher.

<a id="core"></a><a id="core--core-owner-contracts"></a>

## Core owner contracts

These pages are for cores that accept IsOS-admitted nodes. A core owns its execution, lifecycle adapter, health, and physical safety; IsOS verifies exact package bytes, registered placement, and a run fence before handoff. The exchanges below carry bounded identities and outcomes, not package-specific scene or device semantics.

**[Setup](isos.md#core_setup):** tells a core which verified graph and configuration it must read before becoming ready.

**[Handoff](isos.md#core_handoff):** binds a declared process, executable, resources, owner, run ID, and revision to one owner acceptance.

**[Events](isos.md#core_events):** reports owner state back to IsOS with enough identity to reject stale observations.

**[Control grants](isos.md#core_control_grants):** carries owner-scoped permission to issue control; a graph edge alone cannot grant actuation.

**[Dependent stop](isos.md#core_dependent_stop):** requires terminal evidence before IsOS treats stop as complete or permits replacement.

Private manager IPC and service configuration live in [development](isos.md).

[中文][doc:interfaces.server.isos:zh]

<a id="doc-interfaces-server-isos-owner-session"></a>

### Owner discovery and sessions

The manager uses these shared private HTTP exchanges to discover the selected EI and EOS owners, then binds their lifecycle and data requests to a run.

**Core session fence.** `GET /v1/health` includes nullable `session_id` when the owner supports core sessions. For a new managed run, `POST /v1/run` includes a canonical foundation ID as `session_id`. Lifecycle Status and Stop must present the same ID alongside the run and revision, and successful replies echo it. A malformed ID returns HTTP 400 `invalid_core_session`. A missing or different ID on a session-bound Status or Stop returns HTTP 409 `core_session_mismatch`. Retained sessionless runs still use their original lifecycle exchanges. For private run-bound HTTP data requests, the caller sends the receiving core's session as `core_session_id` alongside the existing run and revision. Successful replies echo it, and callers check the echo. Session-bound owners reject missing or stale identities with HTTP 409 `core_session_mismatch`. The CPU bridge uses the [session-aware handshake][doc:sdk.infra] for graph input.

The private `GET /v1/setup-identity` returns the setup service’s `core` and product `version` independently of runtime lifecycle operations.

The private `GET /v1/processes` returns the owner’s launch inventory even while a selected runtime is starting. IsOS exposes this inventory through its [system health and status stream][doc:interfaces.server.isos].

<a id="doc-interfaces-servers-owner-node-debugging"></a><a id="shared-owner-node-debugging"></a>

### Owner node debugging

The private owner accepts `POST /v1/debug-read` and `POST /v1/debug-pub`, with numeric `schema_version:1`, its own `core`, matching `op`, exact `run_id`/`revision`, owner-local `node`, registered `port`, `after_sequence` and `payload`. IsOS selects the owner; each owner interface defines its local node-path form. These calls are not browser routes. The [IsOS debug contract][doc:interfaces.server.isos.post-apiisosv1nodesdebug] owns the public fields and replies; the [instance allowlist][doc:sdk.node.debug-input-admission] owns publication admission. The runtime reads existing retained publications or admits normal typed software input; hardware and Dispatcher inputs cannot be directly debug-published. Stop and stale identities reject. An unavailable or unsupported output is explicit rather than an invented empty observation.

<a id="core_control_grants"></a><a id="core_control_grants--control-grant-boundary"></a><a id="doc-interfaces-server-isos-control-grant-boundary"></a>

## Control-grant boundary

[中文][doc:interfaces.server.isos.control-grant-boundary:zh] · [Design][doc:design.isos]

The implemented IsOS grant bundle consists of private per-run files. The two control grant files are random, distinct secrets delivered only through reserved owner environment paths. The private `verifier.json` has the exact fields below. IsOS checks owner-only directory/file permissions, no symlink ancestors, the selected run and revision, and grant hashes. Stop and replacement revoke the files. EOS owns actuator command admission; a package contribution cannot create another route.

| `verifier.json` field | Type / unit | Purpose and validation | Absence/default |
| --- | --- | --- | --- |
| `schema_version` | integer / version | Current private verifier value `1`. | Required. |
| `run_id` | string / run identity | Exact bundle generation. | Required. |
| `active_revision` | lowercase 64-hex / SHA-256 | Binds saved graph bytes. | Required. |
| `operator_control_sha256` | lowercase 64-hex / grant bytes | Digest of second private grant. | Required. |

<a id="core_dependent_stop"></a><a id="core_dependent_stop--dependent-stop-contract"></a><a id="doc-interfaces-server-isos-dependent-stop-contract"></a>

## Dependent stop contract

[中文][doc:interfaces.server.isos.dependent-stop-contract:zh] · [Design][doc:design.isos]

Current IsOS reads a strict, newline-terminated terminal-stop receipt from the selected owner pipe. The receipt uses schema `1`. IsOS binds the receipt to the selected `run_id`, owner PID, active revision, admitted package process node and expected parts. The owner proves its descendants and physical stop; IsOS independently proves its own direct process group exit. Missing, malformed, stale, late, or contradictory proof yields `unknown`.

| Receipt field | Type / unit | Purpose and validation | Absence/default |
| --- | --- | --- | --- |
| `schema_version`, `type` | integer `1`; string `eos_terminal_stop` / identity | Exact currently accepted owner receipt shape. | Required. |
| `run_id`, `active_revision` | strings / run and SHA-256 | Must match selected run and graph revision. | Required. |
| `eos_pid`, `backend_node` | integer; graph path / owner and node | Must match admitted owner process and backend node. | Required. |
| `backend_pid`, `backend_pgid` | integers or null / process IDs | Bind admitted descendant process group. | Required fields; values may be null. |
| `generation_id`, `stop_epoch` | strings or null / owner generation | Owner-issued stop correlation. | Required fields; values may be null. |
| `admission_closed`, `backend_group_drained`, `backend_reaped`, `sockets_removed` | booleans / stop facts | All required facts are checked before `stopped`. | Required. |
| `parts` | array / selected physical outcomes | Each entry gives `node_path`, registered hardware group as `kind`, and `stopped` or `unknown`; sorted paths must cover the admitted backend references exactly. | Required. |
| `outcome`, `reason_code` | string and optional string / terminal result | `unknown` remains conservative. | Required outcome. |

Restart cannot replace a run when physical stop remains uncertain.

<a id="core_dependent_stop--interrupted-three-core-owner-run"></a>

### Interrupted three-core owner run

The three-core demo keeps a private `default.owner-run.json` receipt with `run_id`, `revision`, `pending`, `attempted`, and `stopped`. The normal deployment Stop removes it only after both EI and EOS confirm Stop for that run. If the owners have lost the run, IsOS retains the receipt and reports the owners unavailable; monitor reads return 409 because the old run is no longer valid.

<a id="core_dependent_stop--local-emergency-stop"></a>

### Local emergency Stop

The CLI command `isos stop` is an emergency shutdown available even when the IsOS server is absent or the owners reject the saved run ID. It sends SIGTERM to local processes identified as belonging to the selected checkout or bound to its exact owner sockets, and escalates to SIGKILL if they remain. The saved run ID is not an admission condition. Once no matching processes remain, IsOS retires the stale owner-run receipt and records an emergency audit entry. The audit means that processes exited; it **does not prove physical actuator safety** or replace a terminal-stop receipt. The command prominently warns that it may interrupt active hardware. The operator must independently inspect hardware before another Run.

The operating system's same-user process permissions govern this command by default. An optional `config/isos/emergency-stop.toml` file may contain `code_sha256 = "<64 lowercase hex characters>"`; `ISOS_STOP_CODE_SHA256` overrides that value. When configured, the command requires `--code-stdin` and reads the code from standard input. A mismatch rejects the command before signaling. The code must not be supplied as a command-line argument, where shell history and process listings could expose it. This optional code supplements local OS permissions; it does not grant the command authority over other users' processes.

The workspace `kill.sh` script is the process-signaling implementation used by a source-checkout `isos stop` and also supports a dry-run preview. It selects this checkout's processes and owners bound to this workspace's exact `eos-owner.sock` or `ei-owner.sock`, even if those owners were launched from another checkout; their descendants are included. It reports the PIDs it signals. IsOS retires the receipt only after the script verifies that no matching processes remain. A private emergency-stop marker makes offline status report `stopped` with terminal outcome `emergency_signal_unproven`; a new Run clears the marker. The source launcher waits for the Stop stderr relay to finish before returning to the shell, so its final warning appears before the next prompt. Verify physical safety before relaunching.

An operator who has independently verified physical safety may run `isos physical-stop recover --run-id <exact-id> --attest-safe` after stopping the IsOS manager. The CLI requires an exact, regular, private owner-run receipt and no process candidates from its local scan. It writes a private audit record with the run ID, revision, receipt SHA-256, and `operator_attestation` before retiring the receipt. A missing attestation, running manager, changed receipt, wrong run ID, or possible process candidate rejects recovery. This command does not signal an owner or prove physical safety; the operator's attestation supplies that judgment. Run must still pass normal graph, owner, and generation admission afterward.

**Reply validation:** Stop returns stopped (reaped direct-child IDs) and terminal (an object or null), separately from process status. Confirmation requires terminal.outcome confirmed, the exact requested run ID, null reason and confirmed outcomes for every child. Process IDs must be unique and every stopped ID must appear in terminal.processes. Missing, malformed, mismatched or incomplete evidence cannot confirm Stop. A null terminal with authoritative run_id_state none means there was no managed run; a nonempty stopped list with null terminal remains unconfirmed. An unknown outcome carries reason_code. Client rendering and reconciliation belong to [GUI][doc:design.isos.ui.webui].

**Status after Stop.** While a requested Stop is incomplete, `terminal` identifies the run and reports each attempted owner’s confirmation separately. Once all owner acknowledgements and service cleanup complete, status retains the confirmed outcome in the deployment’s runtime directory. `terminal.run_id` identifies the stopped run even when no run is active. A newly admitted run supersedes this record. A pending startup alone has no Stop outcome.

<a id="core_events"></a><a id="core_events--local-core-log-contract"></a><a id="doc-interfaces-server-isos-local-core-log-contract"></a>

## Local core log contract

[中文][doc:interfaces.server.isos.local-core-log-contract:zh] · [Runtime logging][doc:design.isos.logger]

Each core writes a private operational `.log` and a same-name UTF-8 JSONL diagnostic companion. Readable logs retain process milestones, changed status, warnings and errors; explicit debug severity also enables debug status. Tagged data/flow details remain JSONL-only under the [shared policy][doc:sdk.foundation]. Text uses `<module>@IsOS-aether-v0.2.3[LEVEL][UTC timestamp]: message` with embedded controls escaped; canonical JSON source IDs keep `@aether-v0.2.3`. Terminal/Web views share that header, default to INFO and color severity only: error red, warning yellow, info green, debug blue. Files remain plain text. EOS/EI expose operational records through private `GET /v1/logs`; IsOS validates and retains bounded per-core pools for API/workbench history. Logs never prove health or actuator state; deployment status and owner replies remain authoritative.

| Field | Type | Rule |
| --- | --- | --- |
| `timestamp` | RFC3339 UTC string | Required; producer time with `Z` suffix. |
| `level` | string | Required: `trace`, `debug`, `info`, `warn`, or `error`. |
| `source` | string | Required logical identity: `<core>.<layer>.<group>.<node>@aether-v0.2.3` for a graph node, or a core-qualified system component such as `isos.runtime.manager.diagnostic@aether-v0.2.3`. |
| `message` | string | Required bounded human diagnostic; no secrets or raw hardware payloads. |
| `event_code` | string | Required stable machine code; missing or invalid codes are rejected and reported as a collector gap. |
| `run_id`, `correlation_id` | strings | Optional operation identity for joining status and HTTP errors. |
| `node_path` | string | Optional canonical graph path when the event belongs to a node. |
| `fields` | object | Optional bounded structured details. |

A representative record is:

```json
{
  "timestamp": "2026-11-09T09:24:22.340Z",
  "level": "info",
  "source": "eos.hardware.mock.adapter@aether-v0.2.3",
  "message": "Mock hardware is ready",
  "event_code": "mock_hardware_ready",
  "run_id": "r-example"
}
```

Robot observations, images, commands and episode recordings have their own admitted data interfaces and stores. Logs contain bounded diagnostics and metadata, not a robot-data recording stream.

Producer paths use the concrete shared directory selected by the [IsOS launch policy][doc:isos.first-use]: flat `data/log/` by default or `data/log/<UTC-launch-time>/` when replacement is disabled. Files are `isos.*`, `ei.*` and `eos-<instance>.*`; standalone EOS uses `eos.*`. Collector pools and cursors live in `data/isos/state/logging/<deployment>/`, not in the diagnostic tree. IsOS reads bounded complete lines, checks source cores and merges accepted operational records by timestamp. Owner pages exclude tagged flow/detail records and retain important overview status, warnings and errors; severity aliases normalize before pooling. Raw producer JSONL retains configured detailed flow observations independently. Malformed/oversized/replaced files produce gap diagnostics rather than trusted events. Local files remain private and log APIs retain Host/Origin admission.

Node-attributed diagnostics share these files and the existing `node_path` log filter.

<a id="core_handoff"></a><a id="core_handoff--bound-package-process-handoff"></a><a id="doc-interfaces-server-isos-bound-package-process-handoff"></a>

## Bound package process handoff

[中文][doc:interfaces.server.isos.bound-package-process-handoff:zh] · [Process declarations][doc:sdk.package.generic-process-contribution] · [Core index](isos.md)

The `isos.package-process@v1` handoff is one bounded, private, run-bound JSON message. It is written only after exact-pin release, payload, registered type, resource, and owner-capability verification. The selected owner must recheck its adapter and package-specific semantics before readiness. An unknown owner or adapter rejects without child spawn.

| Field | Type / unit | Purpose and validation | Absence/default |
| --- | --- | --- | --- |
| `contract` | exact string / identity | `isos.package-process@v1`. | Required. |
| `schema_version` | exact string / version | `0.1.0`. | Required. |
| `owner_core` | string / core ID | Registered owner for the selected node type. | Required. |
| `run_id`, `graph_revision` | bounded string; lowercase 64-hex / run and SHA-256 | Fence this handoff to one admitted run and saved graph. | Required. |
| `node_path`, `node_type` | strings / canonical path and registered type | Identify the selected process. | Required. |
| `package` | `{id,version}` / exact pin | Selects one verified release, never latest. | Required. |
| `entrypoint`, `resources` | verified paths and digests / files | Contained executable and selected resource files; no package-specific filename. | Required; resources may be empty. |
| `entrypoint_sha256` | lowercase 64-hex / file bytes | Pins the executable bytes selected after IsOS verifies the payload tree; the owner compares it before spawn. | Required. |
| `args` | array of at most 16 strings / arguments | Literal tokens or the bounded `${socket}` and `${resource.<setting>.path}` templates; no shell expansion. | Empty array. |
| `lifecycle_adapter` | registered string / owner capability | Owner must accept it before spawn. | Required. |
| `release_sha256`, `payload_sha256` | lowercase 64-hex / bytes | Bind accepted manifest and payload. | Required. |

Dependency order and readiness/stop conditions remain in the runtime plan and owner policy; they are not fields in this handoff. It is not a public endpoint, graph field, or actuator grant.

<a id="core_setup"></a><a id="core_setup--selected-core-setup-adapter"></a><a id="doc-interfaces-server-isos-selected-core-setup-adapter"></a>

## Selected core setup adapter

[中文][doc:interfaces.server.isos.selected-core-setup-adapter:zh] · [Cores HTTP](isos.md#http_cores)

The implemented external owner setup exchange uses **schema 3**. IsOS selects the configured owner executable; a client cannot supply a path. Input is bounded to 1 MiB, output to 4 MiB, and the deadline is 10 seconds. `identity`, `catalog`, and `options` are read-only; `options` returns contextual selector choices from the owner projection; `validate` rechecks the draft before Apply; `render` previews bounded generated files. IsOS rejects wrong core, incompatible identity, malformed or oversized reply, escaping path, and timeout before publication. This external wire is independent of the IsOS-owned HTTP `"0.1.0"` schema.

After launch, each EI or EOS service listens on its private Unix socket under the IsOS runtime directory. IsOS calls `POST /v1/identity`, `/v1/catalog`, `/v1/options`, `/v1/validate`, and `/v1/render` over HTTP/1.1 on those sockets. The transport request uses `schema_version:1`; the owner translates it to this schema 3 setup operation and returns a schema 3 reply. The request includes only that owner's graph projection, verified package store receipts, endpoints, and revision. A missing owner socket fails the operation; IsOS never selects another owner. Standalone offline setup checks still invoke the selected adapter directly.

The service health route is `GET /v1/health`; it reports schema 1, the selected core identity, current lifecycle state, and available run/revision identity. Idle is only one possible state. Current owners implement run-fenced Run, Stop, status, and their documented input/result routes. Apply publication remains IsOS-owned; EI `/v1/apply` returns HTTP 501 rather than publishing a graph. Exact lifecycle and health replies are defined in the EI and EOS server modules.

IsOS owner HTTP calls use the [bounded infrastructure exchange][doc:sdk.infra]: setup/runtime calls have a ten-second total deadline, and health/log reads have a 500 ms total deadline. These include connection and all I/O, so partial progress does not restart the timer. A saturated or inaccessible active socket is retained; only a missing or refused listener permits replacing a stale pathname. Transport failure preserves an uncertain operation outcome and never triggers automatic replay.

When an owner rejects a setup request with typed diagnostics, IsOS records up to 32 diagnostic `path` and `code` pairs under `setup_owner_diagnostic` in its local manager log. The graph response retains its stable public rejection code; the local log gives the operator the owner's exact node mismatch location without copying arbitrary diagnostic messages into the shared cursor. For direct offline adapter invocation, exit status 2 is accepted only with a valid schema 3 reply where `ok` is false and diagnostics are present. Other nonzero exits and a success reply with exit status 2 fail closed.

```json
{
  "schema_version": 3,
  "ok": true,
  "diagnostics": [],
  "files": [],
  "identity": {
    "core": "eos",
    "setup_schema_version": 3,
    "product_version": "0.2.3",
    "graph_version": "0.2.1",
    "node_type_version": "0.2"
  }
}
```

| Field | Type / unit | Purpose and validation | Absence/default |
| --- | --- | --- | --- |
| `schema_version` | integer / external owner schema | Exactly `3` for request and reply. | Required. |
| `op` | `identity`, `catalog`, `options`, `validate`, `render` / operation | Selects one bounded operation. | Required in request. |
| `core` | string / owner role | Must match selected configured owner. | Required in request. |
| `graph`, `revision` | JSON object and optional 64-hex / graph and SHA-256 | Validate/render draft and optional saved-byte fence. | Operation-specific. |
| `ok`, `diagnostics`, `files` | boolean and arrays / result | Closed reply; diagnostic entries have `path`, `code`, `message`; file entries have safe relative `path`, `content`. | Required in reply. |
| `identity`, `catalog` | JSON or null / owner metadata | Present according to operation; identity has `setup_schema_version:3`. | Optional. |

For `options`, `catalog.setting_options` is a bounded array of `{node_path, setting, selected, options}` groups. Each option has `value`, `label`, `description`, `available`, `reason_code`, and `reason`. The `node_path` belongs to the requested owner projection; `setting` names a declared owner selector or an owner-owned hardware field. The owner reports an unavailable selected value rather than silently replacing it. IsOS checks group identity, limits, and the selected draft value before exposing the result. This read-only preview does not authorize Apply: `validate` and `render` recheck the selected settings against the current owner inputs.

EOS may return adapter choices for an incomplete hardware instance. The missing selection is `null`; this operation does not validate a runnable profile. IsOS adds camera service and device choices from the exact verified package's node-set profiles to its public catalog response. A device choice may carry that verified instance `profile` for the editor to copy; the editor retains its own node identity and graph edges. Apply and Run validate the resulting instance anew.

<a id="doc-interfaces-server-isos-node-events"></a>

## Node event HTTP routes

[中文][doc:interfaces.server.isos.node-events:zh] · [Node types][doc:nodes.isos]

IsosUI sends one general activation from a registered button node to IsOS with `POST /api/isos/v1/nodes/events`. IsOS verifies local Host and Origin, the active run and saved revision, and the exact declared path through EI and EOS before forwarding to the private EI owner. The browser cannot choose an arm, joint target, owner address, or actuator grant.

For a contributed `isos.ui.external.v1` node, the workbench sends `POST /api/isos/v1/nodes/external` with `{schema_version:1,node_path,run_id,active_revision,op,port,payload}`. `op` is `input` or `read`; `read` requires a null payload. IsOS checks the active run, exact saved graph revision, selected package node instance, registered port, and JSON Schema data type before reaching the package child's private Unix socket. A read response is checked against the declared output data type. The response contains `{node_path,port,run_id,active_revision,payload}`. This interface has no graph edge delivery or actuator route.

```json
{
  "schema_version": "0.2.0",
  "source_node": "isos/ui/button/trigger",
  "output": "activation",
  "data_type": "button_activation@v0.2",
  "run_id": "run-1",
  "active_revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "payload": {
    "event_id": "click-1",
    "kind": "activate"
  }
}
```

All fields are required; unknown fields are rejected. `source_node` has four ASCII path segments of at most 48 bytes each, using letters, digits, `_`, or `-`. `event_id` has 1–64 ASCII letters, digits, `_`, `-`, or `.`; `run_id` uses the same grammar and at most 128 bytes. The revision is 64 lowercase hexadecimal characters. The body is at most 2048 bytes. A distinct click uses a fresh event ID; an uncertain click retains its original ID.

The graph must have one admitted path from the button through EI input and cognition, then EOS ingress, skill, dispatcher, and mock arm. IsOS sends `{core:"ei",op:"activate",run_id,revision,source_node,event_id,kind}` on the EI owner socket. A successful submission returns the event ID, command ID, and `accepted` status after EOS reserves the command. A duplicate ID returns its recorded status without another movement. The browser does not wait for arm movement in the submission request.

The public submission success wraps the EI owner result in the IsOS HTTP envelope:

```json
{
  "schema_version": "0.1.0",
  "ok": true,
  "data": {
    "ok": true,
    "run_id": "run-1",
    "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    "event_id": "click-1",
    "command_id": "command-1",
    "status": "accepted"
  },
  "error": null
}
```

`POST /api/isos/v1/nodes/events/result` reads the correlated result without resubmitting movement. Its exact request is `{schema_version:"0.2.0",source_node,run_id,active_revision,event_id}` with the same identities as submission. IsOS checks the active run, saved graph, and declared path before asking EI for the result; it rechecks the run before replying. The response includes `event_id`, `command_id`, and `status`: `accepted`, `running`, `succeeded`, `failed`, `cancelled`, or `outcome_unknown`. Only `succeeded` includes six finite `joint_positions_rad` values. IsosUI reads this route until a terminal status or a bounded wait ends; a later read uses the same event ID.

The workbench generates new button `event_id` values in the [Foundation identity format][doc:sdk.foundation]. The existing button API keeps its event lookup and returns its existing `command_id` field.

```json
{
  "schema_version": "0.2.0",
  "source_node": "isos/ui/button/trigger",
  "run_id": "run-1",
  "active_revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "event_id": "click-1"
}
```

Invalid submission fields return `400 node_event_invalid`, an oversized body `413 node_event_oversized`, a stale run or graph `409 run_fence_stale` or `graph_fence_stale`, and an invalid route `422 node_route_invalid` or `node_edges_invalid`. Invalid result reads return `400 node_result_invalid`, `413 node_result_oversized`, `422 node_route_invalid`, or `503 owner_result_unavailable` or `owner_result_invalid` as appropriate. Owner transport failure or uncertain submission returns `503 owner_outcome_unknown`; query the result using the same event ID before considering another submission. Stop closes admission before worker exit.

## Monitor HTTP and WebSocket routes

`GET /api/isos/v1/nodes/monitor` uses the normal IsOS API envelope. Its data is `{state, data_type, run_id, active_revision, observation}`. A stopped deployment returns `state:"stopped"` with null identities and observation. For a running or degraded deployment, IsOS checks the saved revision and exact declared EOS status reader and mock observer, requests `status_snapshot` from the selected EOS owner, validates the returned run, revision, node, port, and observation, then rechecks the active run before replying. A missing reader returns `status_pool_invalid` (422); an unavailable or stale EOS snapshot fails closed rather than returning old positions. IsosUI clears old values on Stop or run change. `GET /api/isos/v1/nodes/monitor/ws` exposes the same read-only snapshot at `refresh_hz=1`–`5` (default 5), with bounded error events and periodic pings. The browser uses the WebSocket route for live monitoring. Both routes use loopback Host and approved Origin admission.

When the active run uses an older saved revision, the endpoint returns `graph_fence_stale` (409). IsosUI keeps the monitor empty until that run is stopped or recovered and the saved graph is run.

`GET /api/isos/v1/monitor/models` returns snapshots for the selected IsOS model monitors in the active run. A monitor with an unavailable owner reply retains its entry with `result: null` and `info: {"status":"unavailable","error_code":"model_monitor_unavailable"}`. Other monitor results remain available in the same response.

<a id="doc-interfaces-server-isos-vision-bindings-and-websocket-frames"></a>

## Vision bindings and WebSocket frames

`GET /api/isos/v1/vision/bindings` returns the active `run_id`, graph `revision`, and one `{monitor_path,transfer_path,source_path,label,interval_ms}` binding per monitor. A stopped, stale, or unavailable run fails closed. After reading the bindings, the browser opens `/api/isos/v1/vision/ws` and sends one text subscription `{monitor_path,run_id,revision}`. IsOS accepts only a binding in the active saved graph. Each outbound binary WebSocket message is `[u32 big-endian header length][JSON header][JPEG bytes]`. The header contains `{op:"frame",run_id,revision,monitor_path,transfer_path,source_path,output_sequence,sample,width_px,height_px,encoding:"jpeg"}`. The header is at most 4096 bytes. JPEG length is bounded by the active EOS source’s explicitly admitted encoded image limit, converted conservatively from base64 to raw bytes and capped by the unsigned 32-bit worker packet framing. IsOS obtains this finite limit from the fenced private owner subscription ticket; a missing or invalid limit rejects the stream before allocating a frame. There is no fixed 20 MiB or resolution ceiling in this relay. `output_sequence` is the native graph's capture output sequence; `sample.sequence` is the source clock's sample sequence and may advance independently. IsOS checks each packet against the selected binding and fences; a changed graph, EOS failure, Stop, or socket closure ends the stream. The browser retains only the newest output sequence and clears the view when the stream closes or its run changes.

For saved graph `0.2.1`, the camera and transfer belong to the same declared EOS instance. Binding responses and WebSocket headers retain their canonical `eos/<instance>/...` paths. IsOS selects that instance’s owner and translates only the private owner/worker exchange to owner-local `eos/...` paths. A source from another instance is rejected.

The camera captures at its configured frequency. EOS pushes each new JPEG through a separate bounded worker data connection after admitting the exact run, revision, transfer, and source route. IsOS applies the authored delivery interval before sending. The package output port's optional official `frequency_hz` does not schedule capture or limit delivery. The lower `desired_rate_hz.max` on the two downstream inputs limits delivery when present; otherwise delivery is uncapped. `interval_ms` reports only that delivery cap (`null` means no representable interval). A cap below one frame per year delivers the first frame and closes the stream. Long delivery waits recheck the active run and discard buffered frames when it stops or changes. An upgraded socket must send its subscription within five seconds.

If the bindings read fails or the stream closes during a server or owner restart, the visible Vision panel retries with bounded backoff. Every attempt fetches bindings again and checks the exact current run ID, revision, and monitor path before subscribing. The panel clears its image on disconnect and never replays a control request. A hidden panel waits until it becomes visible.

A camera stream with no packets closes after three times its delivery interval clamped to 30–300 seconds. Without a declared interval the timeout is 30 seconds. The workbench resets its retry delay after a valid frame.

<a id="control"></a><a id="control--browser-primitive-control-and-result-contract"></a><a id="control--typed-boundary"></a><a id="control--run-and-revision-fence"></a><a id="control--visible-states-and-stop"></a><a id="control--per-binding-node-control"></a><a id="control--active-binding-and-request"></a><a id="doc-interfaces-server-isos-browser-command-forwarding"></a>

## Browser command forwarding

The graph-bound IsOS [owner control route](#http_owners) forwards admitted typed requests to EOS. The [EOS typed request][doc:interfaces.server.eos.typed-browser-request] and [result contract][doc:interfaces.server.eos.authorized-browser-result] define their fields, status and errors. IsOS checks the saved/active run and revision and adds private authority; callers cannot supply a grant. The [Stop contract](#core_dependent_stop) owns terminal proof. Client request tracking and display behavior belong to [GUI][doc:design.isos.ui.webui].

<a id="graph_loading"></a><a id="graph_loading--graph-loading-and-status-projection"></a>

**Client graph and subscription behavior:** [GUI][doc:design.isos.ui.webui].

<a id="workspace_panels"></a><a id="workspace_panels--u03-workspace-panel-contract"></a>

**Client graph and subscription behavior:** [GUI][doc:design.isos.ui.webui].

## Independent service definition

```toml
version = "1.0.0"
id = "example"
command = ["/absolute/verified/launcher"]
cwd = "/absolute/verified"
depends_on = []
restart = "on_failure"
max_restarts = 2
start_timeout_ms = 30000
stop_timeout_ms = 5000

[artifact]
path = "/absolute/verified/launcher"
sha256 = "<64 lowercase hexadecimal digits>"

[readiness]
kind = "tcp"
target = "127.0.0.1:18003"
```

| Field | Type / unit | Purpose and validation | Absence/default |
| --- | --- | --- | --- |
| `version`, `id` | strings / definition version and stable ID | Exact parser version and service identity. | Required. |
| `command`, `cwd` | string array and absolute path / process input | Explicit launch input, never inferred from package ID. | Required. |
| `depends_on` | string array / service IDs | Order among independent services; cycles reject. | Empty if none. |
| `restart`, `max_restarts` | enum and integer / policy, attempts | Bound automatic recovery. | Required. |
| `start_timeout_ms`, `stop_timeout_ms` | positive integers / milliseconds | Bound readiness and termination. | Required. |
| `artifact.path`, `.sha256` | absolute path and 64-hex / bytes | Bind the selected executable. | Required. |
| `readiness.kind`, `.target` | strings / probe | Owner checks declared readiness before success. | Required. |

A service definition does not provide a package-specific parser or bypass the generic package contribution path for graph nodes.

<a id="robot-input"></a>

## POST /api/isos/v1/nodes/robot

The authenticated local UI sends retained operator text and explicit robot-session controls through IsOS to EI. Requests are bounded to 65,536 bytes. Version 1 uses `{schema_version:1,run_id,active_revision,node,op,request_id,text?}`. `op` is `goal`, `start`, `stop`, or `status`. `request_id` is 1–128 ASCII alphanumeric/`._-` characters beginning with an alphanumeric character. `text` is present only for `goal`; it follows the [text node bounds][doc:nodes.isos.ui.input]. The [client type](../../../contract/client/robot.v0.1.ts) names the wire fields.

The current workbench sends a [version 2 request](../../../contract/client/robot.v0.2.ts) with `schema_version:2` and an `event_id` in the [Foundation identity format][doc:sdk.foundation]. Version 1 uses `request_id`. IsOS preserves the identity string when forwarding to EI and echoes `event_id` in a successful version 2 response. Reuse the same identity and text to retry the same goal. Both versions share the retained goal records.

For `goal`, `node` identifies the selected IsOS text source, with exactly one authored `text → controller.goal` binding (direct, source-list, and rate-wrapped bindings are supported). IsOS assigns and retains the attributed payload before delivery. For the other operations, `node` identifies an admitted `ei.cognition.context.robot_event@v0.2` or `ei.cognition.context.robot@v0.2` controller or a legacy `ei.bridge.command.robot@v0.2` instance. Ambiguous goal targets are rejected. Start and Stop carry `model_control@v0.2` with the request ID; status is read-only. EI receives the private `robot-input` or `robot-status` operation. The explicit context controller assembles context and manages the session; the graph routes llama text through an EI command bridge to EOS ingress and Dispatcher. IsOS does not call inference or dispatch hardware commands. The response is the EI reply inside the normal IsOS data envelope, with `ok:true`, `run_id`, `revision`, and session state. Acknowledgement does not prove goal completion. In opt-in single-request task mode, ordinary goal text queues independent work and the text node also carries explicitly correlated clarification replies. The Context node owns that subprotocol and its task status. A rejected EI input returns HTTP 422 with `error.code:"robot_input_rejected"`; optional `error.details.reason` is a string of at most 512 characters describing the node rejection, such as queue capacity or a stale clarification. The webpage displays this reason and never automatically replays a rejected mutation.

```json
{
  "schema_version": 2,
  "run_id": "run-42",
  "active_revision": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
  "node": "isos/ui/text/command",
  "op": "goal",
  "event_id": "id1_0123456789abcdef0123456789abcdef",
  "text": "Move the available gripper a small distance upward."
}
```

Invalid JSON or fields return 400, an oversized request returns 413, stale run/graph identity or conflicting message attribution returns 409, an undeclared route or EI rejection returns 422, and unavailable transport or a mismatched reply fence returns 503. Existing local Host, Origin and authentication checks apply. Status reads may inspect a degraded active run; they never start execution. Session Stop cancels that EI session; deployment Stop retains responsibility for the complete physical Stop result.

<a id="vision-camera-control"></a><a id="doc-interfaces-server-isos-post-apiisosv1visioncontrol"></a>

## POST /api/isos/v1/vision/control

Monitor virtual-camera control uses existing authentication. The request carries current `run_id`, `revision`, bound `ui_path`, `source_path` and required `control_node`, plus `operation` (`acquire`, `pose`, `release`), ASCII `session_id` (1–128 characters), and increasing unsigned `sequence`. A `pose` contains `position` (three world coordinates in meters, each bounded to ±1000), `yaw_deg` (±360; 0 faces +X, 90 faces +Y), and `pitch_deg` (±89; positive upwards). Requests are bounded to 4096 bytes; all pose numbers must be finite. Acquire omits the pose and returns the acknowledged current pose. Success uses the standard `data` envelope with pose, session, sequence, `lease_ms:3000`, and `max_rate_hz:30`. Clients retain only the latest pose and cap transmission rate. EOS enforces a monotonic 30 Hz admission bound; faster new poses reject as `camera_rate_limited`, while release bypasses the rate bound.

The applied graph must connect `isos.ui.control.camera@v0.2.control` through `eos.interface.ingress.camera_control@v0.2.control` to the displayed camera’s `control` input. `control_node` must match that source. Bindings include its saved path and `ingress_path`; absent or mismatched chains remain read-only.

Bindings expose optional `control` only after EOS verifies `virtual-camera-control-v1` on the selected private service. It names mode `free_fly`, position/pitch bounds, rate, lease and default/maximum speed (2/10 meters per second). The browser supplies no device, socket or generation. EOS resolves the camera from the same admitted graph binding; ordinary sensors gain no control. Each camera has one session with a three-second idle expiry. Identical duplicate requests are idempotent; conflicting or older sequences reject. Release and expiry preserve the last pose. Stop, run replacement, service loss and foreign instances fence this lane. Invalid arguments return 400, stale identity or service rejection returns 409, and an unavailable run returns 503.

<a id="doc-interfaces-server-isos-post-apiisosv1nodesdebug"></a>

## POST /api/isos/v1/nodes/debug

The local CLI and Web workbench use this JSON route with the normal loopback Host/Origin checks and IsOS response envelope. The IsOS server resolves the canonical node and EOS instance from the selected graph, validates the active run/revision, then delegates to the EI/EOS owner runtime. IsOS-owned contributed external workers use the fenced worker protocol. Unsupported runtime capabilities reject explicitly. Request bodies are limited to 128 KiB; typed publication payloads are limited to the smaller of 64 KiB and their registered encoded bound.

| Field | JSON type / unit | Meaning, default and validation |
| --- | --- | --- |
| `schema_version` | integer / — | Required literal `1`. |
| `op` | string / — | Required `list`, `info`, `echo`, `pub`, `call`, `action_send`, `action_status` or `action_cancel`. |
| `owner` | string or null / — | Optional list filter: `isos`, `ei`, or `eos`; absent/null selects all. |
| `node` | string / graph path | Required except for list; four segments for IsOS/EI, five for EOS including its instance. |
| `port` | string / registered name | Echo selects an output port, pub selects an input port, and service or action operations select an endpoint name. |
| `run_id`, `active_revision` | strings / run and SHA-256 | Required for all operations except list and info. Must match the active run and exact saved graph revision. Pub, call and action_send require running state. |
| `after_sequence` | unsigned 64-bit integer / cursor | Optional, default `0`; echo returns only newer retained data where the runtime supplies a cursor. |
| `payload` | JSON value / registered type | Registered typed value for pub, call and action_send. Omit or send null for other operations. |
| `id`, `deadline_ms` | string, integer ms | Endpoint operations require a correlation ID. Calls also require a deadline from 1 to 60000 ms. |

Endpoint operations require the active run and revision fences. The port selects the admitted endpoint. For call and action_send, payload uses its registered input type. Replies include id, status, result and any available feedback. Inspect debug_capabilities in the info reply for operation-specific availability and reasons.

List returns `nodes` with canonical `node`, `node_type`, `owner` and `owner_state`, plus saved `revision`, `run_id` and `active_revision`. Info adds the full authored `instance` and registered `definition`, including ports and settings defaults; `connections` lists incoming and outgoing graph edges. `data_types` groups the used input/output port bindings by exact datatype ID, with the complete registered `descriptor` and separate `provenance` (`origin` is `canonical` or `package`, with the package pin when present). Missing definitions report `available:false`; descriptor bounds are declarations, not owner-reported effective runtime overrides. Owner state reports process availability, not per-node health. A saved revision differing from the active revision remains visible for inspection; echo/pub reject that mismatch.

Echo returns `sample` (null when no newer retained publication exists), `dropped`, `node`, `port`, `node_type`, `data_type`, `run_id`, `revision`, `origin:"debug"` and IsOS `received_at` (UTC reception time, not measurement time). A sample contains `sequence` and `output:{port,payload}`. EI also supplies host `published_monotonic_ns`; original source clocks remain in the typed payload. The CLI bounds list/info replies to 4 MiB and echo/pub replies to 256 KiB. EI and native EOS retain latest data only; `dropped` counts overwritten publications since a nonzero supplied cursor, and is zero on the initial read. EOS mock snapshots may report null when exact loss is unavailable. IsOS external reads have null sequence/loss; clients suppress identical consecutive values and cannot infer how many intermediate values were lost. Media and values larger than 64 KiB are represented by `{summary:true,encoded_bytes}`. Echo never captures a new hardware observation. EOS cached data is subject to its existing 60-second maximum retention age.

Pub requires the applied [debug input allowlist][doc:sdk.node.debug-input-admission] and payload schema/byte validation. It is sent once without automatic retry. The reply carries active identities and debug provenance; acceptance is not an execution receipt. Stop, owner loss and run/revision replacement invalidate debug operations. The server rechecks the run and saved revision after owner delivery; a rejected post-check can mean an input was already delivered, so it is not permission to retry.

Malformed requests return 400; oversized requests/payloads return 413; absent nodes return 404; stale run/graph fences return 409; unknown ports, unsupported runtime features, invalid payloads and owner rejections return 422; unavailable owners/catalogs or mismatched owner reply fences return 503. Debug calls do not start the deployment.

```json
{
  "schema_version": 1,
  "op": "echo",
  "node": "ei/bridge/input/debug",
  "port": "activation",
  "run_id": "run_1",
  "active_revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "after_sequence": 0
}
```

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/server</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [EI server interfaces](ei.md)
  - [EOS server interfaces](eos.md)
  - [Verified package admission](package-admission.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos]: <../../specs/core/isos.md>
[doc:design.isos.logger]: <../../specs/core/isos/logs.md>
[doc:design.isos.runtime.deployment-id]: <../../specs/core/isos/deployment.md#doc-design-isos-runtime-deployment-id>
[doc:design.isos.ui.webui]: <../../specs/core/isos/workbench.md>
[doc:interfaces.server.eos.authorized-browser-result]: <eos.md#doc-interfaces-server-eos-authorized-browser-result>
[doc:interfaces.server.eos.eos-control-admission]: <eos.md#doc-interfaces-server-eos-eos-control-admission>
[doc:interfaces.server.eos.typed-browser-request]: <eos.md#doc-interfaces-server-eos-typed-browser-request>
[doc:interfaces.server.isos]: <isos.md>
[doc:interfaces.server.isos.bound-package-process-handoff:zh]: <../../../docs_cn/api/server/isos_cn.md#doc-interfaces-server-isos-bound-package-process-handoff>
[doc:interfaces.server.isos.catalog-http-api]: <isos.md#doc-interfaces-server-isos-catalog-http-api>
[doc:interfaces.server.isos.catalog-http-api:zh]: <../../../docs_cn/api/server/isos_cn.md#doc-interfaces-server-isos-catalog-http-api>
[doc:interfaces.server.isos.control-grant-boundary:zh]: <../../../docs_cn/api/server/isos_cn.md#doc-interfaces-server-isos-control-grant-boundary>
[doc:interfaces.server.isos.cores-api-v1]: <isos.md#doc-interfaces-server-isos-cores-api-v1>
[doc:interfaces.server.isos.cores-api-v1:zh]: <../../../docs_cn/api/server/isos_cn.md#doc-interfaces-server-isos-cores-api-v1>
[doc:interfaces.server.isos.dependent-stop-contract]: <isos.md#doc-interfaces-server-isos-dependent-stop-contract>
[doc:interfaces.server.isos.dependent-stop-contract:zh]: <../../../docs_cn/api/server/isos_cn.md#doc-interfaces-server-isos-dependent-stop-contract>
[doc:interfaces.server.isos.graph-api-v1]: <isos.md#doc-interfaces-server-isos-graph-api-v1>
[doc:interfaces.server.isos.graph-api-v1:zh]: <../../../docs_cn/api/server/isos_cn.md#doc-interfaces-server-isos-graph-api-v1>
[doc:interfaces.server.isos.graph-pool-api-v1:zh]: <../../../docs_cn/api/server/isos_cn.md#doc-interfaces-server-isos-graph-pool-api-v1>
[doc:interfaces.server.isos.local-core-log-contract:zh]: <../../../docs_cn/api/server/isos_cn.md#doc-interfaces-server-isos-local-core-log-contract>
[doc:interfaces.server.isos.local-http-envelope-v1:zh]: <../../../docs_cn/api/server/isos_cn.md#doc-interfaces-server-isos-local-http-envelope-v1>
[doc:interfaces.server.isos.manager-ipc-v1:zh]: <../../../docs_cn/api/server/isos_cn.md#doc-interfaces-server-isos-manager-ipc-v1>
[doc:interfaces.server.isos.node-events]: <isos.md#doc-interfaces-server-isos-node-events>
[doc:interfaces.server.isos.node-events:zh]: <../../../docs_cn/api/server/isos_cn.md#doc-interfaces-server-isos-node-events>
[doc:interfaces.server.isos.owner-control-projection:zh]: <../../../docs_cn/api/server/isos_cn.md#doc-interfaces-server-isos-owner-control-projection>
[doc:interfaces.server.isos.packages-http-api]: <isos.md#doc-interfaces-server-isos-packages-http-api>
[doc:interfaces.server.isos.packages-http-api:zh]: <../../../docs_cn/api/server/isos_cn.md#doc-interfaces-server-isos-packages-http-api>
[doc:interfaces.server.isos.post-apiisosv1nodesdebug]: <isos.md#doc-interfaces-server-isos-post-apiisosv1nodesdebug>
[doc:interfaces.server.isos.presentation-http-route:zh]: <../../../docs_cn/api/server/isos_cn.md#doc-interfaces-server-isos-presentation-http-route>
[doc:interfaces.server.isos.runtime-api-v1]: <isos.md#doc-interfaces-server-isos-runtime-api-v1>
[doc:interfaces.server.isos.runtime-api-v1:zh]: <../../../docs_cn/api/server/isos_cn.md#doc-interfaces-server-isos-runtime-api-v1>
[doc:interfaces.server.isos.selected-core-setup-adapter:zh]: <../../../docs_cn/api/server/isos_cn.md#doc-interfaces-server-isos-selected-core-setup-adapter>
[doc:interfaces.server.isos.version-and-health-api:zh]: <../../../docs_cn/api/server/isos_cn.md#doc-interfaces-server-isos-version-and-health-api>
[doc:interfaces.server.isos:zh]: <../../../docs_cn/api/server/isos_cn.md>
[doc:isos.first-use]: <../../start.md>
[doc:nodes.isos]: <../../specs.md#doc-specs-nodes-isos>
[doc:nodes.isos.ui.input]: <../../specs/node/isos/ui/button.md>
[doc:packages]: <../../start/cli/packages.md>
[doc:sdk]: <../node/authoring.md>
[doc:sdk.foundation]: <../node/foundation.md>
[doc:sdk.infra]: <../node/infra.md>
[doc:sdk.isos]: <../../specs/core/isos/node-sdk.md>
[doc:sdk.isos.generic-output-data-selection]: <../../specs/core/isos/node-sdk.md#doc-sdk-isos-generic-output-data-selection>
[doc:sdk.isos.presentation-descriptor-boundary]: <../../specs/core/isos/node-sdk.md#doc-sdk-isos-presentation-descriptor-boundary>
[doc:sdk.node.debug-input-admission]: <../node/registry-and-inspection.md#doc-sdk-node-debug-input-admission>
[doc:sdk.node.requirements]: <../node/saved-instances.md#doc-sdk-node-requirements>
[doc:sdk.node.saved-instances]: <../node/saved-instances.md>
[doc:sdk.node.saved-node-instance]: <../node/saved-instances.md#doc-sdk-node-saved-node-instance>
[doc:sdk.node.settings-and-selectors]: <../node/declaration.md#doc-sdk-node-settings-and-selectors>
[doc:sdk.package]: <../../api.md#doc-api-packages>
[doc:sdk.package.configuration]: <../package/configuration.md>
[doc:sdk.package.generic-package-resources]: <../package/contributions.md#doc-sdk-package-generic-package-resources>
[doc:sdk.package.generic-process-contribution]: <../package/contributions.md#doc-sdk-package-generic-process-contribution>
[doc:sdk.package.package-release-contract]: <../package/manifest.md#doc-sdk-package-package-release-contract>
<!-- doc-links:end -->
