# Package contributions

[中文][doc:sdk.package.contributions:zh] · [Package overview][doc:sdk.package]

Declare node contributions, resource files, processes and runtime services. The [owner handoff][doc:interfaces.server.isos.bound-package-process-handoff] binds a verified process to one run and revision.

<a id="contribution-fields"></a>

## Contribution collections and implementation sources

The release parser rejects unknown fields; an omitted defaulted collection is empty. Authors should consult the actual [`Release` and contribution structs](../../../crates/isos/src/domain/registry/release.rs) when generating manifests, rather than inferring fields from a package kind. A structurally valid manifest still needs selected-owner support and valid referenced bytes.

| `node_contributions` collection | Meaning and authoritative detail |
| --- | --- |
| `node_types` | Registered full IDs, placement, settings, ports and implementation; [type contract][doc:sdk.node.type]. |
| `libraries` | `{path,sha256}` records for verified native libraries; [C ABI][doc:sdk.native]. |
| `data_types` | Exact payload identity, version, purpose, media type, codec, JSON Schema and bound; [descriptors][doc:sdk.node.node-data-types]. |
| `port_routes`, `bridge_adapters` | Exact implemented delivery routes and owner bridge capabilities; [edge admission][doc:sdk.node.graph-edges]. A declaration cannot manufacture an owner implementation. |
| `safety_adapters`, `adapter_families` | Owner-admitted safety and hardware adapter declarations; [EOS contributions][doc:sdk.eos]. |
| `processes` | Registered process type, verified entrypoint, lifecycle adapter, arguments, resources and host inputs; [process contract][doc:sdk.package.generic-process-contribution]. |
| `runtime_services` | Selected service executable, node types, local configuration and resource requirements; [service fields][doc:sdk.package.runtime-service-fields]. |
| `node_sets` | Reusable declared node templates and parameter bindings. They are authoring material and do not replace validation of the resulting graph. Exact `NodeSet`, `NodeParameter`, and `NodeTemplate` fields are defined in the linked source. |

A receipt is manager-owned verification evidence, not another publisher-authored manifest. Its current representation is [`Receipt`](../../../crates/isos/src/domain/packages/mod.rs); package authors supply release metadata and payload bytes, and IsOS writes the receipt only after verification. Never hand-edit a receipt to accept changed bytes. The [package guide][doc:packages] explains install, local linking, source refresh, and recovery. The [registry design][doc:design.isos.pkg] explains staging and atomic publication internally.

<a id="resources"></a><a id="resources--generic-package-resources"></a><a id="doc-sdk-package-generic-package-resources"></a>

## Generic package resources

A verified release may declare resources for selectors and process settings. The descriptor contract is `isos.package-resources@v1` with `schema_version:"0.1.0"`; it contains at most 256 resource records and is bounded to 256 KiB. IsOS bounds the descriptor, verifies declared file containment and digest, and exposes stable IDs. It does not parse resource bytes or interpret relationships in owner metadata. The selected core must validate semantics before readiness. A resource file is never a graph setting or executable authority.

| Field | Type / unit | Purpose and validation | Absence/default |
| --- | --- | --- | --- |
| `kind` | bounded string / family | Names the registered resource family; not a hard-coded package class. | Required. |
| `id` | bounded string / stable selector ID | Unique with `kind` in one release; path-free and suitable for graph storage. | Required. |
| `label` | bounded string / display text | Human-readable choice name; cannot affect admission. | Required. |
| `description` | bounded string / display text | Selection guidance; cannot affect admission. | Required. |
| `path` | safe relative string or null / payload path | Optional regular file within the verified payload. | Null for logical resources. |
| `sha256` | lowercase 64-hex string or null / file bytes | Exact digest, rechecked at admission; present iff `path` is present. | Null for logical resources. |
| `metadata` | bounded JSON value / owner-defined | At most 16 KiB serialized; opaque to IsOS, with relationships validated by owner. | Optional, null. |

Unknown IDs, duplicate `(kind,id)`, changed bytes, escaping paths, and symlinks fail with bounded package diagnostics. The canonical graph pointer is retained in errors. A stale revision fails before mutation. The same checks run before Apply, Run, and Restart.

```json
{
  "kind": "configuration",
  "id": "balanced",
  "label": "Balanced",
  "description": "General profile",
  "path": "profiles/balanced.json",
  "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
}
```

The hash is format-only. A publisher must use the real file digest.

<a id="process"></a><a id="process--generic-process-contribution"></a><a id="doc-sdk-package-generic-process-contribution"></a>

## Generic process contribution

A `node_contributions.processes[]` entry describes a package process without granting launch authority. IsOS resolves the exact verified pin, matches the registered node type and placement, checks declared resource IDs and digests, and selects the owning core. The owner verifies its lifecycle adapter. IsOS supervises only IsOS-owned direct children; another core supervises its own children.

The process paths in this section are owner-local; saved `0.2.1` EOS instances use `eos/<eos-instance>/process/<group>/<node>`. A managed owner package process uses a registered `<core>.process.<group>.<node>@v0.2` type at `<core>/process/<group>/<instance>`, where `<core>` is `isos`, `ei`, or `eos`. The process instance carries an exact `node.package` pin and stable resource IDs in settings. IsOS checks the selected package during preview and Apply; the selected owner must accept its lifecycle adapter before a run-bound handoff is admitted. The owner launches and stops its own direct child.

Managed process contributions use `implementation.kind: "managed_process"`, `lifecycle: "process"`, and the declared owner core and `process` layer. Historical `0.1.x` external process records remain readable under their original names but are not executable through this contract.

The supported IsOS external UI exception also declares its executable through `processes[]`. Its registered type has `core:"isos"`, `layer:"ui"`, `lifecycle:"internal"`, and the exact implementation `{ "kind":"external", "interface":"isos.ui.external.v1", "version":"1", "lifecycle_adapter":"unix-socket-v1" }`. Its instance uses `isos/ui/<group>/<instance>`. The process entry must select `lifecycle_adapter:"unix-socket-v1"`; `args`, `resources` and `host_inputs` must be empty because this host does not implement those bindings. The manager supplies the private socket, run/path/revision fences and effective settings through the [external UI worker contract][doc:sdk.isos]. This exception does not enable other external lifecycle families, cross-owner placements or graph delivery.

The current EOS owner accepts one package process per graph. A second pinned EOS process rejects before selecting a backend for launch or Stop. Historical cross-owner graph placements remain readable as records but are rejected at execution admission.

The legacy owner launch plan can contain an IsOS owner-process entry; package authors do not create manager-owned launch entries to select a service. IsOS selects owner programs from its admitted configuration. A package lifecycle family must be supported by the selected EOS catalog, through compiled code or a verified adapter library; a family with neither capability is rejected. Node-keyed `runtime_services` selection is a separate service-handoff path.

For managed processes, the optional `node_contributions.processes[].args` array contains at most 16 command arguments, each at most 256 bytes. An argument may be a literal, `${socket}`, or `${resource.<setting>.path}`. The owner binds `${socket}` to a private run socket and a resource placeholder to the verified selected file; unknown or missing placeholders reject the launch. The owner checks entrypoint and selected resource digests again before spawn. The declaration has no shell interpretation.

| Field | Type / unit | Purpose and validation | Absence/default |
| --- | --- | --- | --- |
| `node_type` | string / registered `@v0.2` identity | Links this process to one registered type. | Required. |
| `entrypoint` | safe relative string / payload path | Verified executable regular file; no fixed filename or package-ID rule. | Required for direct-child process. |
| `lifecycle_adapter` | string / owner capability | Must be declared and accepted by selected owner; unknown adapter fails. | Required. |
| `resources` | array / setting references | Each setting names a registered resource family and descriptor; selected ID is resolved against verified release. | Empty if none. |
| `host_inputs` | array / declared host requirements | Named inputs verified by the owner; values never enter release or saved graph. | Empty if none. |

For managed processes, the bound `isos.package-process@v1` handoff carries the verified executable and resources, owning core, lifecycle adapter, run ID, and saved revision. Dependency order and readiness/stop conditions remain in the IsOS runtime plan and owner policy; they are not fields in this handoff. Owner rejection, failed readiness, or uncertain stop never becomes a successful replacement. The [handoff contract][doc:interfaces.server.isos.bound-package-process-handoff] defines wire fields.

For example, `eos.process.vendor.worker@v0.2` at `eos/process/vendor/main` selects a declared lifecycle adapter and verified resources. A missing declaration, changed package byte, unavailable adapter, unknown resource ID, or wrong process placement rejects admission before the owner receives a launch.

<a id="process--generic-skill-selection"></a>

### Generic skill selection

A skill library is selected only by exact package pin and a declared regular file with SHA-256. IsOS verifies the release and selected bytes; the owning runtime validates ABI and callable semantics. Recursive file discovery never grants execution authority. Selection changes require revision-checked Apply and revalidation before Run and Restart. A missing or changed library fails before active replacement.

<a id="release--runtime-service-fields-021"></a><a id="doc-sdk-package-runtime-service-fields"></a>

## Runtime service fields (`0.2.1`)

A service may declare `resources[]` with the same `{setting,kind,descriptor}` verified resource catalog reference used by a process. Its arguments may contain `${socket}` or a matching `${resource.<setting>.path}`. `environment[]` contains bounded `{name,value}` entries. Values may interpolate `${config.host.<field>}`, `${config.service.<field>}`, `${generation_id}`, and `${selected_nodes.settings_json}`. The last token expands to a JSON object keyed by selected device ID, containing only settings listed in `required_node_settings`. Unknown templates and reserved environment names are rejected. A service starts only when selected EOS hardware nodes reference its exact package pin and `service_instance`.

`runtime_services[].required_node_settings` is an optional map from a service node type ID to a nonempty list of setting names declared by that node type. Each selected node of that type must provide those settings at Apply and Run. The node type setting schema validates value types and bounds at Apply. Settings stay on the graph node, so an edited value takes effect after Apply and the next Run.

A runtime service can declare `depends_on` with up to 32 distinct service IDs from the same release. For example, a camera front end can declare `"depends_on": ["device-service"]`. Select both services explicitly on the same EOS instance and configure each through its own service section. IsOS rejects unknown IDs, self-dependencies, ambiguous provider configuration types and cycles. Apply also rejects a graph that omits a selected service’s provider. Builds that understand this field enforce it at Run.

Apply records the selected service instances and SHA-256 of their deployment-local TOML. Run and Restart compare those values with the selected generation and reject a changed configuration until Apply is repeated. IsOS starts each selected service once per exact pin and instance before EOS readiness, and passes a private socket and service generation to EOS in the Run request. The socket and executable path are never graph-authored. EOS Stop proof precedes IsOS termination and reaping of these service children; an unconfirmed child exit is reported as unknown.

A `runtime_services[].requirements[]` entry has `{path,kind}`. `kind` is `file` or `directory`; `path` begins with `${config.host.<field>}` or `${config.service.<field>}` and may have a relative suffix. IsOS canonicalizes each selected path. For a file it records the content SHA-256 in the Apply generation and compares it at Run and Restart, so a local library replacement requires Apply again. This is generic package metadata; the package chooses which local files must be pinned.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Package authoring and registry contracts][doc:sdk.package]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/package</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Develop an external package](authoring.md)
  - [Package payload bindings](bindings.md)
  - [Package configuration and checkers](configuration.md)
  - [Package release manifest](manifest.md)
  - [Minimal native release example](native-example.md)
  - [Source build and checked publication](qualification.md)
  - [Package scaffolds](scaffolds.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos.pkg]: <../../specs/core/isos/packages.md>
[doc:interfaces.server.isos.bound-package-process-handoff]: <../server/isos.md#doc-interfaces-server-isos-bound-package-process-handoff>
[doc:packages]: <../../start/cli/packages.md>
[doc:project]: <../../../README.md>
[doc:sdk.eos]: <../../specs/core/eos/node-sdk.md>
[doc:sdk.isos]: <../../specs/core/isos/node-sdk.md>
[doc:sdk.native]: <../node/native.md>
[doc:sdk.node.graph-edges]: <../node/data-and-connections.md#doc-sdk-node-graph-edges>
[doc:sdk.node.node-data-types]: <../type/descriptors.md#doc-sdk-node-node-data-types>
[doc:sdk.node.type]: <../node/declaration.md#doc-sdk-node-type>
[doc:sdk.package]: <../package.md>
[doc:sdk.package.contributions:zh]: <../../../docs_cn/api/package/contributions_cn.md>
[doc:sdk.package.generic-process-contribution]: <contributions.md#doc-sdk-package-generic-process-contribution>
[doc:sdk.package.runtime-service-fields]: <contributions.md#doc-sdk-package-runtime-service-fields>
<!-- doc-links:end -->
