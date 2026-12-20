# IsOS server-owned UI node SDK

[中文][doc:sdk.isos:zh] | [Graph deployment and process supervision][doc:design.isos] > IsOS server-owned UI node SDK

Use the Rust `isos-node-interface` crate to declare typed settings, payloads, ports, and behavior. The compiled declaration supplies the catalog entry and the runtime factory. The IsOS server owns the active node instance and invokes it after validating the caller, active profile, run and revision.

<a id="choose-the-host"></a>

## Choose the host

Repository UI nodes live in `crates/isos-builtin-nodes/<layer>/<group>/<node>.rs`. Source and installed builds run the compiled declaration through the same IsOS server. Use the [execution guides][doc:develop.node-execution] for other owners and verified external package interfaces.

The IsOS UI node profile selects a registered type and settings through the standard saved graph. The shared [private settings profile contract][doc:sdk.node.private-settings] and `island_node_sdk::private_settings` provide reusable profile representation, encoding, decoding and declaration validation. IsOS server-owned UI node runtime support requires separate owner qualification. An IsOS UI event node has `implementation.kind: "built_in"`, `interface: "isos.ui.node.v1"`, and `version: "1"`. Its presentation extension has ID `isos.ui.component`, version `1`, kind `presentation`, and a `config` with a supported component and event. This metadata selects an installed Workbench component. Server admission determines whether the event can reach the node.

| Component | Event | Owning server path |
| --- | --- | --- |
| `button` | `activate` | [Button activation][doc:interfaces.server.isos.node-events] |
| `text_speak` | `submit` | [Input submission][doc:interfaces.server.isos.text-input] |

The browser renders the component and submits a typed request. The Rust node constructs the publication using the admitted event. For cross-owner delivery, IsOS uses the exact applied route and the receiving owner's admission. The browser cannot supply a custom route or grant.

<a id="run-the-single-file-example"></a><a id="doc-sdk-isos-run-the-single-file-example"></a>

## Run the single-file example

The [single-file example](../../../../crates/isos-node-interface/examples/isos_single_file.rs) declares a scale setting and handles typed input `sample` to publish `scaled`. Run from the repository root.

```sh
cargo run -p isos-node-interface --example isos_single_file -- local
cargo run -p isos-node-interface --example isos_single_file -- inspect
cargo run -p isos-node-interface --example isos_single_file -- export data/test/isos-sdk-example/inventory
```

Local execution prints the scaled value. Inspection and export exercise the declaration without instantiating a deployed graph node. Export writes deterministic inventory to the selected output directory.

<a id="declare-one-node"></a>

## Declare one node

Keep settings, payload models, ports and callbacks in the node leaf. `settings!` and `payload!` generate strict Serde models and closed object schemas. `Node::metadata()` supplies the versioned identity and placement. `Node::declare(&mut Setup)` declares ports without acquiring resources. `isos_node_interface::compile::<N>()` compiles the declaration and the factory together.

Declare a versioned datatype and encoded byte limit for each port. `Setup::input::<P>` and `output::<P>` bind typed ports. Use the existing carrier and protocol settings for an admitted route.

`Node::create` receives admitted settings and a `Runtime`. The owner invokes `start`, admits events or inputs, and calls `stop` to release resources. Keep inspection free of device, network and model I/O. Surface callback failures and unconfirmed cleanup to the runtime.

<a id="add-a-repository-built-in"></a>

## Add a repository built-in

Place the node leaf beneath `crates/isos-builtin-nodes/` in its declared layer and group. Deterministic build discovery generates module wiring and the registry. Put complex node implementation modules under `<node>/`. Shared modules use `<group>/<group>.rs` or `<layer>/<layer>.rs`. Handwritten roots include the corresponding generated module list. A renderer with new behavior also needs a built Workbench component.

<a id="verify-and-deliver"></a>

## Verify and deliver

Apply the same saved profile in a source build and the installed product. From Workbench, exercise the registered event, invalid data, stale run and revision, callback failure, and Stop. Verify that the publication matches the declared output and uses the admitted route. Verify Stop at any receiving owner. See [contributing][doc:contributing.verify-the-changed-boundary] for local evidence.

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

The current IsOS route checks input and run/revision fences, then returns 503 because the selected owner has not published a verified public descriptor. See presentations for the exact request and current error. Stop, Restart, and Apply invalidate an earlier selection.

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.isos]: <../isos.md>
[doc:develop.node-execution]: <../../../develop/node-execution.md>
[doc:interfaces.server.isos.node-events]: <../../../api/server/isos.md#doc-interfaces-server-isos-node-events>
[doc:interfaces.server.isos.presentation-http-route]: <../../../api/server/isos.md#doc-interfaces-server-isos-presentation-http-route>
[doc:interfaces.server.isos.text-input]: <../../../api/server/isos.md#doc-interfaces-server-isos-text-input>
[doc:sdk.isos:zh]: <../../../../docs_cn/specs/core/isos/node-sdk_cn.md>
[doc:sdk.node.node-data-types]: <../../../api/type/descriptors.md#doc-sdk-node-node-data-types>
[doc:sdk.node.private-settings]: <../../../api/node/declaration.md#doc-sdk-node-private-settings>
<!-- doc-links:end -->
