# Package authoring and registry contracts

A package ID such as `vendor/custom` has publisher and package-name components; `{id,version}` identifies its exact release. This namespace is independent of the node's `core.layer.group.type` placement. Declared library and resource paths use their documented package roots; release asset URLs identify download locations. Neither is a graph reference. See [namespace scopes][doc:sdk.node.namespaces] before choosing contribution names.

This page is for package publishers and core authors. IsOS resolves package selectors to verified numeric builds; `kind` is descriptive metadata only. A package contributes registered node types, resources, processes, data types, and optional node sets through `node_contributions`. The owning core validates any payload-specific semantics before readiness.

**[Release](#release):** defines the package identity, version, provenance, assets, and contribution envelope; it is the entry point for a publisher.

**[Package-owned configuration form](#release--package-owned-configuration-form):** defines bilingual field metadata, validation bounds, and template values that the generic Web editor displays.

**[Resources](#resources):** defines stable IDs, kinds, display metadata, contained files, and digests that instances can select without path guessing.

**[Process](#process):** defines entrypoint, lifecycle adapter, host inputs, and resource references for an owner-run process.

**[Verification](#verification):** explains exact-pin, file, catalog, and owner capability checks applied before graph publication or launch.

The [registered node contract][doc:sdk.node.type] defines the same type and port rules for package and built-in nodes. The [core handoff][doc:interfaces.server.isos.bound-package-process-handoff] binds a verified process to one run and revision.

Package installation, linking, configuration, update and publication commands are documented in the [package manager guide][doc:packages]. This page owns the author-facing release and contribution contracts.

<a id="release"></a><a id="release--package-release-contract"></a><a id="doc-sdk-package-package-release-contract"></a>

## Package release contract

[中文][doc:sdk.package.package-release-contract:zh] · [Verification](#verification) · [Resources](#resources)

`isos.package@v1` is the active IsOS contribution identity. New releases use `"schema_version":"0.2.3"`; existing exact pins using `0.2.2`, `0.2.1`, `0.2.0`, and `0.1.0` remain readable. `node_contributions` declares registered node types, Linux `.so` libraries, external interfaces, routes, processes, resources, data types, and node sets. IsOS reads a release only through an exact `{id,version}` pin. A selected package type must be declared in that verified release before Apply, Run, or Restart; a runtime service list alone does not register a type. Historical releases with general EOS hardware names remain readable, but Apply requires an actual verified type declaration.

A release with extension-bearing node types must use manifest schema `0.2.2` and require `node-extensions-v1` for each affected type core in `compatibility.required_owner_capabilities`. Schema `0.2.2` requires strict node extension admission: older managers reject the unsupported manifest schema before they can ignore unknown declaration fields. The capability check additionally prevents a new configuration contract from reaching an unsupported owner; see [node extensions][doc:sdk.node.versioned-node-extensions]. Keep legacy deployments on their original exact pins.

| Field | Type / unit | Purpose and validation | Absence/default |
| --- | --- | --- | --- |
| `contract` | string / identity | Must equal `isos.package@v1`. | Required. |
| `schema_version` | string / version | New releases use `0.2.3`; `0.2.2`, `0.2.1`, `0.2.0`, and `0.1.0` are read for existing pins. | Required. |
| `id`, `version` | strings / exact package pin | Canonical package ID and exact release version; never infer latest. | Required. |
| `kind` | string / catalog class | Bounded stable descriptor for discovery; it is metadata and does not select behavior or a parser. | Required. |
| `source_commit` | 40-hex string / Git commit | Publisher provenance; independent of payload digest. | Required. |
| `description`, `license`, `source_url`, `release_url` | strings / display or URL | Catalog metadata only; cannot grant runtime capability. | Optional, absent. |
| `contracts` | string array / identities | Declared external capabilities; owner admission still verifies them. | Optional, empty. |
| `compatibility` | object / qualification bounds | `isos_min_inclusive` and `isos_max_exclusive` are SemVer bounds; `required_owner_capabilities[]` contains unique `{owner,capability}` pairs for `isos`, `ei`, or `eos`. IsOS rejects an incompatible installed build; the selected owner must advertise required capabilities before launch. | Optional for existing releases. |
| `node_contributions` | object / declarations | Types, libraries, processes, data types, routes, bridges, and node sets; IsOS validates structure and ownership. | Required for Apply/Run. |
| `assets` | array / candidate artifacts | Host-matched, bounded download candidates with URL, byte length, and SHA-256. | Required for archive install. |

**Dependencies and complete graphs:** Schema `0.2.3` adds optional `dependencies` and `graphs` arrays (both default empty). `dependencies[]` contains exact numeric `{id,version}` pins, at most 256 unique package IDs; self-dependencies, cycles and conflicting versions are rejected. A dependency never implicitly selects a source checkout. `graphs[]` contains at most 64 records with unique deployment-safe `id`, `description` (at most 1024 UTF-8 bytes), package-relative `path` and 64-hex `sha256`. Paths must be contained regular files without symlinks or empty, `.` or `..` components. Graph imports verify the digest, supported graph format and package references, with a 1 MiB graph bound. Graphs are complete draft contributions, separate from reusable node sets. Imports preserve their bytes and never overwrite an existing pool name or grant Apply/Run authority.

**Disk bounds:** Each asset may declare `unpacked_size_bytes`, an unsigned byte upper bound enforced during extraction. Omission means unknown, not zero. Installation previews aggregate downloads and available space; installed and peak disk bounds are unknown if any selected archive lacks a bound. Source build disk use is unknown. Dependency resolution and the complete download/disk preview precede approval; the approval digest binds the selected plan.

Schema `0.2.1` adds `node_contributions.runtime_services[]` and `package_config`. Each service declares an ID, package-relative entrypoint, bounded arguments (supported `${socket}` and declared resource placeholders expand), configuration service type, and contributed node type IDs. `package_config` binds a package-relative JSON descriptor and TOML template with SHA-256 digests. The descriptor contract is `isos.package-config@v1`, schema `0.1.0`; its `package`, `host`, and `services.<instance>` sections carry typed fields and bilingual labels and descriptions. Local TOML is stored per deployment and exact package pin outside the verified archive. Saving an unchanged configuration does not create a new revision; a rejected edit preserves the saved revision. The HTTP `packages/config` endpoint returns descriptor, TOML, parsed values, and revision; revision-checked `PUT` saves, and `packages/config/validate` checks without saving.

A release may contain owner-defined opaque metadata only inside a bounded owner extension. IsOS never interprets that metadata as scene, device, library, or adapter authority. The owning core validates its semantics before declaring readiness. The [process contract](#process) defines the generic contribution fields.

The package ID is a stable `namespace/name`; the version is an exact pin. A new version gets its own receipt and payload, so installing it does not replace older pins or rewrite saved graphs. Package kind and publisher name do not select a runtime parser. A contributed node type's core prefix and declared owner must agree; a managed process runs under its own core's `process` layer. The narrowly supported IsOS external UI worker instead uses the `isos/ui` placement described in [process contributions](#process). Historical receipts remain readable, while a cross-owner process placement is rejected at admission.

```json
{
  "contract": "isos.package@v1",
  "schema_version": "0.2.2",
  "id": "vendor/sample-a",
  "kind": "component",
  "version": "1.2.3",
  "source_commit": "0000000000000000000000000000000000000000",
  "node_contributions": {
    "node_types": [],
    "libraries": [],
    "port_routes": [],
    "bridge_adapters": [],
    "processes": [],
    "node_sets": []
  },
  "assets": [
    {
      "os": "linux",
      "arch": "x86_64",
      "url": "https://github.com/vendor/sample-a/releases/download/v1.2.3/sample-a.tar.gz",
      "size_bytes": 1,
      "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
    }
  ]
}
```

This envelope illustrates the field structure. Replace placeholder provenance, asset metadata and digests with real values; add the selected type and its implementation contributions before graph admission. The [CLI publication procedure][doc:design.isos.pkg] is separate from package admission.

<a id="release--package-owned-configuration-form"></a>

### Package-owned configuration form

A publisher can expose package settings in the Web package inspector by including `package_config` in the verified release. Its `descriptor` and `template` are package-relative files, each bound by its SHA-256 in the release manifest. IsOS returns the verified descriptor through `GET /api/isos/v1/packages/config?id=<id>&version=<version>`; the Web client renders its fields without package-specific UI code. The descriptor supplies the English and Chinese section and field labels, descriptions, and optional notes. Put package-specific wording and limits here, then publish a new exact version when they change. An already installed version retains its original verified descriptor.

The JSON descriptor has `contract:"isos.package-config@v1"`, `schema_version:"0.1.0"`, and `sections[]`. Each section has a unique `id` (`package`, `host`, or `services.<instance>`), bilingual `label` and `description`, and `fields[]`. Each field has a unique slug `name`, `type` (`string`, `integer`, `boolean`, `directory`, `file`, or `enum`), `required`, bilingual `label` and `description`, and optional bilingual `note`. An integer field may declare `min` and `max`; the form uses them as input bounds and IsOS validates them when saving. A `default` can fill an initially empty form input, but the package's TOML template must contain the actual configured value: the default alone is not written to TOML or passed to an owner. File and directory values must be absolute; selected services require existing paths of the declared kind. Runtime services and their environment templates may refer only to declared configuration fields.

An optional `setup` object may name a verified package-relative executable for interactive CLI configuration. It declares a `service` matching a `services.<instance>` section, `entrypoint`, bilingual `prompt`, and `outputs` naming declared host file or directory fields. When any output path is missing, `isos pkg configure <pin> --service <instance>` asks before running the helper. The helper receives a deployment-local data directory and an output JSON path, then writes only the declared absolute paths; IsOS checks their kinds and presents the populated TOML in the editor before saving. Declining keeps manual configuration available. Noninteractive configuration and the Web form do not execute helpers.

For a bounded string selector, declare `"type":"enum"` and a nonempty `options` array of `{ "value": "stable-id", "label": { "en": "Display name", "cn": "显示名称" } }` objects. Values must be distinct, nonempty strings; labels must be nonempty in both languages. An enum cannot use numeric bounds, and its optional `default` must match an option. IsOS rejects any TOML value outside the declared options, including edits through the raw TOML view or CLI. The default only initializes the form; include the desired value in the TOML template to make it active.

For example, a package can declare a `services.camera` integer field with `"name":"width"`, `"min":64`, `"max":2048`, bilingual labels and descriptions, and put `width = 1280` under `[services.camera]` in its template. The package owner still validates that value against its own camera implementation. The UI and IsOS do not assign camera semantics to the field. The [package configuration API][doc:interfaces.server.isos.packages-http-api] supports reading, validating, and revision-checked saving of this same generic form; configuration is stored per deployment and exact pin, separate from graph drafts. Saving changed configuration requires Apply before the next Run.

This small descriptor and template illustrate the file pair; the release manifest must bind their exact paths and digests:

```json
{
  "contract": "isos.package-config@v1",
  "schema_version": "0.1.0",
  "sections": [
    {
      "id": "package",
      "label": {
        "en": "Package",
        "cn": "软件包"
      },
      "description": {
        "en": "Exact pin identity.",
        "cn": "精确版本标识。"
      },
      "fields": [
        {
          "name": "id",
          "type": "string",
          "required": true,
          "label": {
            "en": "Package ID",
            "cn": "软件包标识"
          },
          "description": {
            "en": "Must match the release ID.",
            "cn": "须与发行包标识一致。"
          }
        }
      ]
    },
    {
      "id": "services.camera",
      "label": {
        "en": "Camera service",
        "cn": "相机服务"
      },
      "description": {
        "en": "Camera settings.",
        "cn": "相机设置。"
      },
      "fields": [
        {
          "name": "width",
          "type": "integer",
          "required": true,
          "min": 64,
          "max": 2048,
          "label": {
            "en": "Width (px)",
            "cn": "宽度（像素）"
          },
          "description": {
            "en": "Frame width.",
            "cn": "画面宽度。"
          }
        }
      ]
    }
  ]
}
```

```toml
[package]
id = "vendor/camera"

[services.camera]
width = 1280
```

<a id="release--runtime-service-fields-021"></a>

### Runtime service fields (`0.2.1`)

A service may declare `resources[]` with the same `{setting,kind,descriptor}` verified resource catalog reference used by a process. Its arguments may contain `${socket}` or a matching `${resource.<setting>.path}`. `environment[]` contains bounded `{name,value}` entries. Values may interpolate `${config.host.<field>}`, `${config.service.<field>}`, `${generation_id}`, and `${selected_nodes.settings_json}`. The last token expands to a JSON object keyed by selected device ID, containing only settings listed in `required_node_settings`. Unknown templates and reserved environment names are rejected. A service starts only when selected EOS hardware nodes reference its exact package pin and `service_instance`.

`runtime_services[].required_node_settings` is an optional map from a service node type ID to a nonempty list of setting names declared by that node type. Each selected node of that type must provide those settings at Apply and Run. The node type setting schema validates value types and bounds at Apply. Settings stay on the graph node, so an edited value takes effect after Apply and the next Run.

Apply records the selected service instances and SHA-256 of their deployment-local TOML. Run and Restart compare those values with the selected generation and reject a changed configuration until Apply is repeated. IsOS starts each selected service once per exact pin and instance before EOS readiness, and passes a private socket and service generation to EOS in the Run request. The socket and executable path are never graph-authored. EOS Stop proof precedes IsOS termination and reaping of these service children; an unconfirmed child exit is reported as unknown.

A `runtime_services[].requirements[]` entry has `{path,kind}`. `kind` is `file` or `directory`; `path` begins with `${config.host.<field>}` or `${config.service.<field>}` and may have a relative suffix. IsOS canonicalizes each selected path. For a file it records the content SHA-256 in the Apply generation and compares it at Run and Restart, so a local library replacement requires Apply again. This is generic package metadata; the package chooses which local files must be pinned.

<a id="resources"></a><a id="resources--generic-package-resources"></a><a id="doc-sdk-package-generic-package-resources"></a>

## Generic package resources

[中文][doc:sdk.package.generic-package-resources:zh] · [Release](#release) · [Process](#process)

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

[中文][doc:sdk.package.generic-process-contribution:zh] · [Resources](#resources) · [Owner handoff][doc:interfaces.server.isos.bound-package-process-handoff]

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

<a id="verification"></a><a id="verification--verified-package-admission"></a><a id="doc-sdk-package-verified-package-admission"></a>

## Verified package admission

[中文][doc:sdk.package.verified-package-admission:zh] · [Release](#release) · [Resources](#resources)

Installation verifies one exact `{id,version}` release and asset, then publishes receipt and payload atomically. A local link freezes the accepted metadata and payload fingerprint; changed linked bytes require explicit relink. A package installed with `pkg install --source <absolute-checkout> --allow-source-build` records the checkout as `local_source`. Development installs and explicit source refresh build the files currently on disk, including uncommitted changes, without requiring Git identity. Apply and Run verify and reuse the prepared package bytes; prepare source changes explicitly before Apply. A failed rebuild rejects that operation and preserves the previous package. Published packages remain pinned to exact versions and byte digests. No unrelated installed package can block a graph that does not pin it.

Admission is a single sequence: exact pin → release contract and payload receipt → registered node type and placement → declared resource IDs and contained file digests → owner and lifecycle capability → run-bound handoff. The pin collector covers all supported graph pin locations and sorts duplicate diagnostics by canonical graph pointer. There is no package-specific priority or fallback parser.

| Failure | Outcome | State effect |
| --- | --- | --- |
| Missing required generic contributions | `unsupported_package_contract` | No saved graph or active run change. |
| Invalid release, unsafe path, symlink, digest mismatch, or oversized metadata | Bounded package diagnostic with graph pointer and stage | No partial install or replacement. |
| Unknown registered type, placement, owner, or adapter | Typed admission diagnostic | No child spawn or graph publication. |
| Unknown resource ID or changed resource bytes | Typed resource diagnostic | No child spawn or graph publication. |
| Stale saved revision or run fence | Conflict diagnostic | No active replacement. |

Direct install/link errors use an empty graph pointer; graph-time errors use the actual selected node pointer. Diagnostics contain a stable code, stage, exact pin, sanitized message, and canonical pointer; they never expose local paths, raw metadata, or secrets. See [HTTP packages][doc:interfaces.server.isos.packages-http-api] for the response envelope.

<a id="verification--reader-and-feature-preflight"></a><a id="doc-sdk-package-reader-and-feature-preflight"></a>

### Reader and feature preflight

IsOS checks the selected executable and its exact verified package contributions before Apply, Run, and Restart. A product version, a different checkout, an executable path alone, or a package type suffix does not prove support. Capability probes are bounded, start no runtime, and must describe the bytes that will launch. A changed executable, interpreter, module tree, package receipt, or generated revision blocks replacement. Missing interpreter does not trigger `uv sync` or another bootstrap. The external setup reply uses schema 3; IsOS-owned HTTP contracts use `"0.1.0"` independently.

<a id="verification--reader-identity-fields"></a>

### Reader identity fields

| Field | JSON type / unit | Purpose, absence and validation |
| --- | --- | --- |
| `supported_graph_versions` | nonempty array of unique strings / graph versions | Exact versions read by the selected binary. Required when the selected reader declares graph-version support. |
| `supported_node_type_versions` | nonempty array of unique strings / type suffixes | Exact suffixes read by the binary; never sufficient to admit a full type ID. |
| `supported_node_types` | array of unique full IDs / types | Built-in IDs implemented by the reader. A contributed type additionally requires a verified exact package pin and owner catalog. |
| `features` | array of unique ASCII strings / capabilities | Actual capabilities of that binary. Missing means empty; required feature then fails. |
| `binary` | string / selected executable identity | Runtime `--capabilities` role, such as `aether-runtime`; setup uses `core`. |
| `product_version` | nonempty string / release version | Display and provenance only, not the compatibility predicate. |
| `setup_schema_version` | integer / external setup schema | Current selected setup identity must equal `3`. |

IsOS checks graph structure, exact pins and verified contributions before consuming the combined owner catalog. It then checks graph/type versions and required features against the selected setup reader, graph-reading runtime, and transport children. A `package-process-v1` contribution requires owner capability; the selected runtime may also require `managed-control-grants`, `managed-config-v1`, or `eos-gateway-client-v2` according to the admitted graph. A missing feature blocks before spawn. An owner declaring a feature does not prove readiness; health is checked separately. Diagnostics sort by canonical graph path, binary role, and feature ID.

When a selected package declares `compatibility.required_owner_capabilities`, IsOS compares each EI or EOS requirement against the exact selected owner's capability reply. The manager supports `node-extensions-v1` for IsOS-owned configuration extensions; other unsupported external-node capability requirements remain rejected. A missing capability rejects the selected pin before launch. The declared IsOS version range is checked when the release is verified; it does not substitute for a selected owner's capability proof.

<a id="verification--diagnostic-fields"></a>

### Diagnostic fields

| Field | JSON type / unit | Purpose and validation |
| --- | --- | --- |
| `code` | stable string / failure | One of `reader_identity_invalid`, `reader_graph_unsupported`, `reader_type_unsupported`, `reader_feature_unsupported`, `reader_binary_mismatch`, `reader_package_pin_mismatch`. |
| `path` | JSON Pointer / graph field | Exact selected type/package or `/version`; selected child errors may use `/settings/role`. |
| `message` | bounded string / repair text | Sanitized action; no raw stderr, local paths, or secrets. |
| `stage` | `graph`, `package`, `reader`, `feature` / phase | Identifies the failed admission step. |
| `reader.core`, `.binary`, `.binary_sha256` | strings and optional 64-hex / selected binary | Exact selected owner, executable identity, and byte provenance. |
| `reader.requested` | object / requested claim | Applicable graph version, full type, feature, and exact package pin; inapplicable values are null. |
| `reader.supported` | object / advertised claims | Sorted graph versions, type versions, full IDs, and features; untrusted claims are empty arrays. |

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
| `processes` | Registered process type, verified entrypoint, lifecycle adapter, arguments, resources and host inputs; [process contract](#process). |
| `runtime_services` | Selected service executable, node types, local configuration and resource requirements; [service fields](#release--runtime-service-fields-021). |
| `node_sets` | Reusable declared node templates and parameter bindings. They are authoring material and do not replace validation of the resulting graph. Exact `NodeSet`, `NodeParameter`, and `NodeTemplate` fields are defined in the linked source. |

A receipt is manager-owned verification evidence, not another publisher-authored manifest. Its current representation is [`Receipt`](../../../crates/isos/src/domain/packages/mod.rs); package authors supply release metadata and payload bytes, and IsOS writes the receipt only after verification. Never hand-edit a receipt to accept changed bytes. The [package guide][doc:packages] explains install, local linking, source refresh, and recovery. The [registry design][doc:design.isos.pkg] explains staging and atomic publication internally.

<a id="source-build"></a>

## Source build and checked publication

For `pkg install --source` and `pkg check`, the package checkout supplies a regular executable `build.sh` at its root. IsOS runs it with that checkout as the working directory and passes `--output <absolute-directory>` plus `--version <exact-version>` when a version is selected; check always passes both. There is no package-name-specific build command. The output directory must contain a regular `release.json` and the host-selected archive whose basename matches its manifest asset URL. Library/resource paths inside that archive must match the declarations; fill asset length, archive SHA-256 and contained-file digests from the actual bytes.

Development source installation accepts a regular source directory without Git and builds its current disk contents. Selecting `source` omits the `--version` build argument; the output manifest still supplies its numeric build version and a valid provenance-shaped `source_commit`, which development installation does not compare with HEAD. Source installation feeds the result through the ordinary archive verifier before publishing a local receipt. Checked publication remains stricter: `pkg check` requires a clean Git checkout, the same clean HEAD before and after building, and matching `source_commit`. Keep qualification build outputs outside tracked source or properly ignored. A failed build preserves the previous development candidate.

Current checked publication accepts canonical `0.2.x` versions and requires the next contiguous `v0.2.x` tag sequence, starting at `0.2.0`, with the exact catalog version unused. Source/release URLs identify the package GitHub repository and exact immutable version tag. `pkg check` requires an empty absolute output directory, captures `build.log`, verifies and installs the archive in an isolated store, and performs the required ABI/admission/runtime replays. It emits qualification evidence only after all gates pass. Schema `0.2.1` candidates require `--package-config`; replay graphs must cover every declared runtime service. Older schema checks reject that option. Schema `0.2.2` requires `--package-config` only when the manifest declares `package_config`; otherwise that option is rejected. Its checked publication still uses the existing service-oriented managed replay and rejects candidates that cannot satisfy that replay.

Service qualification uses saved graph `0.2.1` with exactly one EOS instance per replay graph. The replay verifies the complete selected service preset, applies canonical saved bytes, and routes readiness, observations, commands, and logs to that instance. Repeat `--graph` to cover all declared services. Legacy schema `0.2.0` process replay retains its `0.2.1` owner projection; it does not establish service qualification.

Pure EI/native-v1 extension packages can be installed, linked, and run through their supported owner interfaces, but do not currently have a supported checked-publication replay. A locally linked manifest may therefore be structurally valid without satisfying these stricter checked-release gates.

Schema `0.2.2` native qualification probes use explicit implementation ABIs. A library declaring both v1 and v2 is not qualified by a probe that proves only one ABI.

`pkg release --checked` consumes and rechecks the recorded candidate rather than rebuilding different bytes. Direct `upload`/`publish` commands reject schema `0.2.0`, `0.2.1`, `0.2.2`, and `0.2.3` and remain legacy compatibility only. Commands, authentication and recovery are in [package operations][doc:packages.qualification-and-publication]. The main SDK's native example verifies local registration, not publication or a runnable graph route.

<a id="minimal-native-release-example"></a><a id="doc-sdk-package-minimal-native-release-example"></a>

## Minimal native release example

The smallest native contribution needs a library, a type declaration, and a release manifest. The following example follows the native EI release validation fixture in [`release.rs`](../../../crates/isos/src/domain/registry/release.rs). It deliberately declares no ports, so it demonstrates registration and lifecycle without claiming a graph delivery route. The repository's [`demo_stage.c`](../../../ei/native/demo_stage.c) supplies a minimal v1 lifecycle implementation you can adapt.

```text
payload/
└── lib/
    └── custom.so
release.json
```

Compile the example for the same Linux architecture as the selected owner:

```sh
mkdir -p payload/lib
cc -shared -fPIC -I contract/node ei/native/demo_stage.c -o payload/lib/custom.so
sha256sum payload/lib/custom.so
```

This command assumes a repository checkout as a source reference; an independent package can vendor the public header and supply its own source. The library exports `isos_node_v1`; `create` receives admitted configuration, `start` makes it ready, `health` reports state, and `stop` must quiesce it before destruction. The example's echo callback is unused because this type declares no inputs or outputs.

```json
{
  "contract": "isos.package@v1",
  "schema_version": "0.2.2",
  "id": "vendor/custom",
  "kind": "component",
  "version": "1.0.0",
  "source_commit": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "node_contributions": {
    "libraries": [
      {
        "path": "lib/custom.so",
        "sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
      }
    ],
    "node_types": [
      {
        "id": "ei.cognition.custom.filter@v0.2",
        "core": "ei",
        "layer": "cognition",
        "group": "custom",
        "kind": "software",
        "description": "Community filter lifecycle example",
        "lifecycle": "internal",
        "capabilities": [],
        "settings": [],
        "inputs": [],
        "outputs": [],
        "implementation": {
          "kind": "native_plugin",
          "abi": "isos_node_v1",
          "library": "lib/custom.so"
        }
      }
    ]
  },
  "assets": [
    {
      "os": "linux",
      "arch": "x86_64",
      "url": "https://github.com/vendor/custom/releases/download/v1.0.0/custom.tar.gz",
      "size_bytes": 1,
      "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
    }
  ]
}
```

Replace the illustrative commit and digest with the package's actual source commit and compiled bytes. The release requires at least one host-matched asset even for local linking. Replace the example URL, size and archive digest with actual release metadata; use your target architecture rather than assuming `x86_64`. Follow [package operations][doc:packages] to link or install the verified release using the CLI's actual manifest/payload options. A changed local library requires relinking; editing a file beneath a linked payload does not authorize its new bytes.

After verification, add this entry to the existing graph's `nodes` map, alongside its required robot and EOS-instance envelope:

```json
{
  "ei/cognition/custom/filter": {
    "node_type": "ei.cognition.custom.filter@v0.2",
    "label": "Custom filter",
    "package": {
      "id": "vendor/custom",
      "version": "1.0.0"
    }
  }
}
```

This is a `nodes` fragment, not a complete graph. The map key is the instance identity: do not repeat it in an `id` field. The package pin selects exactly the declared release. IsOS checks the selected EI reader, library bytes, implementation support, placement, and settings before admitting it. Full graph structure and migration rules are in [node profiles][doc:sdk.node.node-profile-in-the-saved-graph].

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Package and extension SDK][doc:sdk]

**Read next:**

- [P01 frozen verification cases][doc:crates.isos.tests.fixtures.package-verification]
- [Reader feature cases][doc:crates.isos.tests.fixtures.reader-features]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/sdk</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [EOS node and skill SDK](eos.md)
  - [Shared IsOS foundation](foundation.md)
  - [Shared CPU bridge infrastructure](infra.md)
  - [IsOS node SDK and external workers](isos.md)
  - [Native plugin C ABI](native.md)
  - [Node authoring, graph profiles, and registration](node.md)
- Subfolders:
  - [ei/](ei/)
  - [eos/](eos/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:crates.isos.tests.fixtures.package-verification]: <../../../crates/isos/tests/fixtures/package_verification/README.md>
[doc:crates.isos.tests.fixtures.reader-features]: <../../../crates/isos/tests/fixtures/reader_features/README.md>
[doc:design.isos.pkg]: <../../core/isos/pkg.md>
[doc:interfaces.server.isos.bound-package-process-handoff]: <../server/isos.md#doc-interfaces-server-isos-bound-package-process-handoff>
[doc:interfaces.server.isos.packages-http-api]: <../server/isos.md#doc-interfaces-server-isos-packages-http-api>
[doc:packages]: <../../package.md>
[doc:packages.qualification-and-publication]: <../../package.md#doc-packages-qualification-and-publication>
[doc:project]: <../../../README.md>
[doc:sdk]: <../sdk.md>
[doc:sdk.eos]: <eos.md>
[doc:sdk.isos]: <isos.md>
[doc:sdk.native]: <native.md>
[doc:sdk.node.graph-edges]: <node.md#doc-sdk-node-graph-edges>
[doc:sdk.node.namespaces]: <node.md#doc-sdk-node-namespaces>
[doc:sdk.node.node-data-types]: <node.md#doc-sdk-node-node-data-types>
[doc:sdk.node.node-profile-in-the-saved-graph]: <node.md#doc-sdk-node-node-profile-in-the-saved-graph>
[doc:sdk.node.type]: <node.md#doc-sdk-node-type>
[doc:sdk.node.versioned-node-extensions]: <node.md#doc-sdk-node-versioned-node-extensions>
[doc:sdk.package.generic-package-resources:zh]: <../../../docs_cn/api/sdk/package_cn.md#doc-sdk-package-generic-package-resources>
[doc:sdk.package.generic-process-contribution:zh]: <../../../docs_cn/api/sdk/package_cn.md#doc-sdk-package-generic-process-contribution>
[doc:sdk.package.package-release-contract:zh]: <../../../docs_cn/api/sdk/package_cn.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.verified-package-admission:zh]: <../../../docs_cn/api/sdk/package_cn.md#doc-sdk-package-verified-package-admission>
<!-- doc-links:end -->
