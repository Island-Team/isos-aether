<a id="api-reading-map"></a>

# API

The IsOS API describes how callers declare, deploy, and interact with graph components.

<a id="interface-modules"></a>

## How the interfaces fit together

A saved graph contains node instances. Each instance selects a node type, which declares its execution core and its input and output ports. Each port references the exact datatype of the payload it accepts or emits.

```mermaid
flowchart TD
    BuiltIns["Built-in SDK declarations"] -->|discovered by the core| Catalog["Selected node catalog"]
    Package["External package release"] -->|verified contributions by exact pin| Catalog
    Catalog -->|provides| NodeType["Node type"]
    Graph["Saved graph"] -->|contains| Node["Node instance"]
    Node -->|selects| NodeType
    NodeType -->|declares input and output| Port["Port"]
    Port -->|references| DataType["Datatype descriptor"]
    NodeType -->|declares its execution core| Core["IsOS, EI, or EOS"]
```

Built-in types and external package types enter the same selected catalog through different paths. An instance selects a built-in type by its type ID. An external type also requires the exact package pin. The IsOS manager verifies package selections and applies the saved graph. Each execution core hosts its admitted nodes. A matching datatype is one requirement for connecting ports. The owners also check the delivery contract and route.

**Packages.** An [external package][doc:sdk.package] supplies versioned declarations and implementations. IsOS verifies the release selected by the graph.

**Nodes.** A [node type][doc:sdk.node] declares behavior, settings, and ports. The graph selects a type and records each instance’s configuration.

**Datatypes.** A [datatype descriptor][doc:types] defines payload meaning, encoding, schema, and size bounds.

**Servers.** The [server interfaces][doc:interfaces.servers] expose catalog and deployment operations to clients and define exchanges among IsOS, EI, and EOS.

The [architecture][doc:system.overview.unified-extensions] describes the unified contribution target and its implementation status. The [runtime specifications][doc:design] document current owner bindings and shipped implementations.

[中文][doc:interfaces:zh]

<a id="doc-api-packages"></a><a id="package-interfaces"></a><a id="package-authoring-and-registry-contracts"></a>

## Packages

An external package ships an exact release of node declarations, datatypes, runtime services, or resources. This section follows an SDK package from scaffold through deployment, then describes the editable source entry and the release manifest.

<a id="package-features"></a>

### Standard package workflow

Start with the SDK scaffold, add the declarations and runtime options the package needs, then deliver a checked release.

```mermaid
flowchart LR
    Scaffold["Scaffold"] --> Declare["Declarations"] --> Configure["Configuration"] --> Launch["Launch plan"]
    Launch --> Build["Build"] --> Check["Qualification"] --> Publish["Publication"] --> Deploy["Deployment"]
```

**Scaffold**. Run `isos pkg new` to create the package directory and its `isos-package.json`. The source entry records the package identity, version, UUID, and build targets.

**Declarations**. Define each node’s execution core, ports, settings, and implementation. Ports can reuse built-in datatypes or reference descriptors contributed by the package. Verified release contributions enter the selected catalog.

**Configuration**. Add an operator form, TOML template, and optional checker where needed. The package can also carry resource files, reusable node sets, and complete graphs for import.

**Launch plan**. For managed workers or services, declare entrypoints, startup dependencies, and resources. The responsible manager or execution owner handles startup, readiness, and Stop.

**Build**. Run `isos pkg build` to create the archive and `release.json`. The release manifest records provenance, asset digests, compatibility, and exact dependencies.

**Qualification**. Run `isos pkg check` to rebuild from a clean checkout and qualify that exact candidate archive against its graphs. Keep the archive and qualification evidence.

**Publication**. Run `isos pkg release --checked` with the checked candidate. GitHub hosts its archive, and the IsOS Package Center receives its manifest for approval.

**Deployment**. After Center approval, install the exact version and select it in a saved graph. Check and Apply the graph, then Run, inspect, and Stop. Graph Check validates the deployment selection.

A package ID such as `vendor/custom` has publisher and package-name components; `{id,version}` identifies its exact release. This namespace is independent of the node's `core.layer.group.type` placement. Declared library and resource paths use their documented package roots; release asset URLs identify download locations. Neither is a graph reference. See [namespace scopes][doc:sdk.node.namespaces] before choosing contribution names.

### Package source and release schemas

`isos-package.json` is the editable SDK build entry. `release.json` accompanies the built archive and is used for publication and install verification. These sketches show common fields. The ellipses omit detail.

**Source entry.** See [package source and scaffolds][doc:sdk.package.scaffolds] for the schema and defaults.

```text
{
  package: { id: string, version: string, uuid: string, ... }
  nodes: [{ language: string, target: string, ... }, ...]
  contributions: string
  launch: string
  files: [string, ...]
  package_config: { ... }
  compatibility: { ... }
  dependencies: [{ id: string, version: string, uuid: string }, ...]
}
```

`package`. Declares the package ID, release version, UUID, and publication metadata.

`nodes`. Selects SDK languages and build targets.

`contributions`. Points to a JSON file with additional [contribution declarations][doc:sdk.package.contributions].

`launch`. Points to a JSON file with [runtime service declarations][doc:sdk.package.runtime-service-fields].

`files`. Lists additional package-relative paths to include in the archive.

`package_config`. Selects the [configuration form, template, and optional checker][doc:sdk.package.configuration].

`compatibility`. Declares product version bounds and required owner capabilities.

`dependencies`. Declares exact package dependencies, including verified UUIDs where available.

**Release manifest.** See the [release manifest contract][doc:sdk.package.manifest] for the full fields and version rules.

```text
{
  contract: "isos.package@v1"
  schema_version: string
  id: string
  version: string
  kind: string
  source_commit: string
  contracts: [string, ...]
  compatibility: { ... }
  node_contributions: { node_types: [...], data_types: [...], runtime_services: [...], ... }
  package_config: { ... }
  adapters: [...]
  graphs: [...]
  dependencies: [{ id: string, version: string, ... }, ...]
  assets: [{ os: string, arch: string, url: string, size_bytes: integer, sha256: string, ... }, ...]
  ...
}
```

`contract`. Identifies the release manifest contract.

`schema_version`. Selects the manifest field and validation rules.

`id`. Identifies the package.

`version`. Identifies the exact release of that package.

`kind`. Is the catalog category used for discovery.

`source_commit`. Records the Git commit used for the build.

`contracts`. Lists declared contract identities, including lineage tokens where present.

`compatibility`. Records the product version range and required owner capabilities.

`node_contributions`. Holds the prepared declarations for [node types, datatypes, runtime services, and other contributions][doc:sdk.package.contributions].

`package_config`. Binds the packaged configuration descriptor and template by digest.

`adapters`. Lists [hardware adapter][doc:sdk.eos.hardware] families and their libraries.

`graphs`. Lists complete graphs available to import as drafts.

`dependencies`. Records exact release dependencies. The schema version determines the UUID rules.

`assets`. Lists archives by host and identifies each file to verify by its download URL, byte length, and SHA-256.

<a id="release"></a><a id="release--package-release-contract"></a><a id="doc-sdk-package-package-release-contract"></a>

**[Package release manifest][doc:sdk.package.manifest].** Read the build’s release manifest for the exact version, assets, provenance, and dependencies.

<a id="release--package-owned-configuration-form"></a>

**[Package configuration and checkers][doc:sdk.package.configuration].** Declare the configuration form, validation inputs and checker protocol.

<a id="contribution-fields"></a><a id="resources"></a><a id="resources--generic-package-resources"></a><a id="doc-sdk-package-generic-package-resources"></a><a id="process"></a><a id="process--generic-process-contribution"></a><a id="doc-sdk-package-generic-process-contribution"></a><a id="process--generic-skill-selection"></a><a id="release--runtime-service-fields-021"></a>

**[Package contributions][doc:sdk.package.contributions].** Declare node contributions, resource files, processes and runtime services.

<a id="verification"></a><a id="verification--verified-package-admission"></a><a id="doc-sdk-package-verified-package-admission"></a><a id="verification--reader-and-feature-preflight"></a><a id="doc-sdk-package-reader-and-feature-preflight"></a><a id="verification--reader-identity-fields"></a><a id="verification--diagnostic-fields"></a>

**[Verified package admission][doc:sdk.package.verification].** Review how IsOS verifies installed bytes, reader capabilities and receipts.

<a id="source-build"></a>

**[Source build and checked publication][doc:sdk.package.qualification].** Build from source, qualify the exact archive against its owning runtimes, and prepare checked publication.

**[Package source and scaffolds][doc:sdk.package.scaffolds].** Create the JSON entry and link package contributions, launch declarations, and configuration.

<a id="doc-sdk-package-generated-payload-bindings"></a>

**[Package payload bindings][doc:sdk.package.bindings].** Use official SDK bindings or generate bindings for a package-owned datatype.

<a id="minimal-native-release-example"></a><a id="doc-sdk-package-minimal-native-release-example"></a>

**[Minimal native release example][doc:sdk.package.native-example].** Inspect the files and graph entry for a minimal native contribution.

<a id="doc-sdk-package-authoring"></a><a id="develop-an-external-package"></a>

### Author an external package

An external package supplies node declarations and implementations to a selected runtime. This workflow covers development, graph integration, and qualification of the release.

1. **Implement and inspect the node.** Keep typed payloads and bounds, ports, settings and defaults, validation, lifecycle, and Stop behavior together. Inspect and export the declaration without starting a device or a model service. Exercise the behavior locally.
2. <a id="build-one-package"></a>**Build a release.** Use the exported inventory to prepare a [minimal native release][doc:sdk.package.minimal-native-release-example]. Declare implementation entrypoints, host assets and digests, resources, dependencies, required capabilities and supported route claims in the [package manifest][doc:sdk.package.package-release-contract]. Supply real release provenance before publishing.
3. <a id="add-communication-and-configuration"></a>**Select the package in a graph.** [Install or link the package][doc:packages]. Choose its exact pin in a [saved node instance][doc:sdk.node.saved-node-instance], then configure its [settings][doc:sdk.node.settings-and-selectors] and [typed connections][doc:sdk.node.graph-edges]. Refresh requirements, validate and Apply the saved revision, then [run the deployment][doc:isos.first-use].
4. <a id="verify-run-evolve"></a>**Verify at the owner boundary.** Exercise a successful typed call, invalid settings or payload rejection, dependency or callback failure, stale run or revision rejection, and Stop. Use the readiness and failure evidence to [qualify the package for admission][doc:sdk.package.verified-package-admission]. For changes in the IsOS repository, follow the [source verification workflow][doc:contributing.verify-the-changed-boundary].

<a id="doc-api-nodes"></a><a id="node-authoring-overview"></a>

## Nodes

A node type describes what an execution owner implements. A saved node profile places one instance of that type in a graph. Use this contract to read a profile, declare a type or check which parts of a declaration a selected owner can execute. The [built-in node reference][doc:nodes] describes individual behaviors.

### Built-in node workflow

Built-in nodes ship with the IsOS product. Their declarations and implementations live in the owning core’s source tree and use its SDK. Built-ins and external packages share the node, port, and datatype contracts and use the same selected catalog for graph admission.

```mermaid
flowchart LR
    Place["Source layout"] --> Declare["SDK declaration"] --> Discover["Discovery"] --> Verify["Verification"]
```

**Source layout**. Put the declaration and implementation in the owning node tree, `crates/isos-node/`, `ei/node/`, or `eos/node/`. External packages use their own checkout layout and declare their packaged implementations through the verified release.

**SDK declaration**. Describe the type, ports, settings, and lifecycle through the owning SDK and bind the canonical datatypes.

**Discovery**. IsOS and EOS generate built-in registries and bindings at build time. EI discovers its shipped Python declarations at runtime. A saved graph selects a built-in by its type ID.

**Verification**. Check admission, node behavior, and Stop through the selected catalog and owning runtime. See the [change verification guide][doc:contributing.verify-the-changed-boundary].

<a id="profile"></a><a id="profile--node-profile-in-the-saved-graph"></a><a id="doc-sdk-node-node-profile-in-the-saved-graph"></a>

### Node profile in the saved graph

**Node.** A configured instance of a reusable [node type][doc:sdk.node.type].

**Namespace.** The [type namespace][doc:sdk.node.namespaces] identifies the execution owner, layer, group, local type and interface version. In `isos.ui.button.trigger@v0.2`, these are `isos`, `ui`, `button`, `trigger`, and `v0.2`.

**Profile.** An entry in the saved graph’s `nodes` map, keyed by an instance path such as `isos/ui/button/trigger`. It selects the type and records settings and connections.

This schema sketch shows common saved-profile fields. The ellipses omit detail. See [saved node instances][doc:sdk.node.saved-instances] for presence rules and owner-specific fields.

```text
nodes: {
  "<instance-path>": {
    node_type: string
    label: string
    description: string
    settings: { ... }
    inputs: { "<input>": { node: string, output: string }, ... }
    package: { id: string, version: string }
    resources: { ... }
    service_bindings: { ... }
    debug_inputs: [string, ...]
    debug_endpoints: [string, ...]
    hardware_id: string
    adapter: { ... }
    ...
  }
}
```

`nodes`. Uses the node’s [full instance path][doc:sdk.node.saved-node-instance] as its map key.

`node_type`. Selects the [registered node type][doc:sdk.node.declaration].

`label`. Is the display name.

`description`. Is optional display text for the instance.

`settings`. Holds [setting values][doc:sdk.node.settings-and-selectors] declared by the selected type.

`inputs`. Maps a destination input name to the source instance path `node` and source port name `output`. See [port connections][doc:sdk.node.data-and-connections] for other binding forms.

`package`. Selects the package ID and version for an external type. Built-in instances omit it.

`resources`. Binds declared dependencies to owner-supported resources such as EOS pools.

`service_bindings`. Binds declared dependencies to supported, versioned owner services.

`debug_inputs`. Lists inputs that may accept debug publication.

`debug_endpoints`. Lists service and action endpoints that may accept debug calls. Both lists remain subject to [debug admission][doc:sdk.node.debug-input-admission].

`hardware_id`. References a robot-local [hardware binding][doc:sdk.eos.hardware].

`adapter`. Configures the selected EOS hardware adapter. For a package adapter, `adapter.package` selects its release.

**Connection example.** These two entries come from the [software demo](../config/graph-pool/demo.nodes.json). The excerpt omits the graph envelope and other nodes.

```json
{
  "nodes": {
    "isos/ui/button/trigger": {
      "description": "Send a sample activation to the EI input",
      "label": "Send activation",
      "node_type": "isos.ui.button.trigger@v0.2"
    },
    "ei/bridge/input/trigger": {
      "description": "Receive button activation",
      "inputs": {
        "activation": {
          "node": "isos/ui/button/trigger",
          "output": "activation"
        }
      },
      "label": "EI input",
      "node_type": "ei.bridge.input.trigger@v0.2"
    }
  }
}
```

Read the destination first. The `inputs.activation` entry on `ei/bridge/input/trigger` names the source instance and its output. The [button declaration](../crates/isos-node/ui/button/trigger.rs) and [EI input declaration](../ei/node/bridge/input/trigger.py) both bind `button_activation@v0.2` to the `unix_socket` carrier and protocol `{owner:"isos", id:"button-activation", version:"1"}`. The EI declaration also names the button type and output as its ingress. During Run, the button publishes an [activation value][doc:types.button-activation] over that admitted connection. The [button reference][doc:nodes.isos.ui.input.button-group-interface] covers event handling and Stop.

<a id="find-the-contract-you-need"></a>

**Node modules**

<a id="namespaces"></a><a id="doc-sdk-node-namespaces"></a><a id="doc-sdk-node-type"></a><a id="type"></a><a id="type--registered-node-type"></a><a id="ports"></a><a id="ports--node-ports"></a><a id="doc-sdk-node-node-ports"></a><a id="selectors"></a><a id="selectors--settings-and-selectors"></a><a id="doc-sdk-node-settings-and-selectors"></a><a id="extensions"></a><a id="doc-sdk-node-versioned-node-extensions"></a><a id="authoring"></a><a id="authoring--node-declaration-rules"></a><a id="doc-sdk-node-node-declaration-rules"></a>

**[Node declarations][doc:sdk.node.declaration].** Define type identity, settings, ports, interaction roles, service and action endpoints, and implementation.

<a id="data_types"></a><a id="data_types--node-data-types"></a><a id="doc-sdk-node-node-data-types"></a><a id="doc-sdk-node-unified-datatype-registration"></a><a id="data_types--isolated-library-and-scene-descriptor-identities"></a><a id="edges"></a><a id="edges--graph-edges"></a><a id="doc-sdk-node-graph-edges"></a><a id="doc-sdk-node-publication-multiplicity"></a>

**[Node datatypes and connections][doc:sdk.node.data-and-connections].** Reuse a shared datatype and check whether two ports can connect.

<a id="registry"></a><a id="registry--custom-node-registry-v023"></a><a id="doc-sdk-node-custom-node-registry-v023"></a><a id="registry--package-and-core-registry-boundary"></a><a id="registry--implementation-forms"></a><a id="registry--data-and-carrier"></a><a id="doc-sdk-node-inspection"></a><a id="doc-sdk-node-debug-input-admission"></a>

**[Node registry and inspection][doc:sdk.node.registry-and-inspection].** Read the verified package and owner catalog. Apply checks the exact revision and route. Inspection reports saved and active revisions, owner state, and debug capabilities.

<a id="instance"></a><a id="instance--saved-node-instance"></a><a id="doc-sdk-node-saved-node-instance"></a><a id="requirements"></a><a id="doc-sdk-node-requirements"></a><a id="robot-bound-graph"></a><a id="doc-sdk-node-robot-bound-graph-031"></a><a id="migration"></a><a id="doc-sdk-node-migrate-a-saved-profile-or-package-implementation"></a>

**[Saved node instances][doc:sdk.node.saved-instances].** See instance paths, type selections, settings, connections, and exact package pins. Review graph requirements or migrate a saved graph.

<a id="doc-api-datatypes"></a><a id="datatype-interfaces"></a>

## Datatypes

A datatype is a payload contract shared by built-in nodes and external packages. Its descriptor defines the exact versioned ID, meaning, encoding, shape, and byte bound. Ports reference the descriptor by ID.

<a id="find-a-datatype"></a>

Use the [datatype contracts guide][doc:types.descriptors] for registration rules, the built-in descriptor catalog, and the authored schemas and generated resources behind them. Read the [cognition][doc:types.cognition], [hardware][doc:types.hardware], or [scene][doc:types.scene] reference for payload fields and units. To ship a new descriptor with a package, follow the [contribution manifest][doc:sdk.package.contributions] and [binding workflow][doc:sdk.package.bindings].

### Use a datatype between node ports

1. **Choose or define a type.** Reuse a descriptor with the right semantics, or register a new exact, versioned ID. External packages declare their descriptors in `node_contributions.data_types`.
2. **Declare the ports.** Set `data_type` to the same exact ID on the output and the receiving input. Each port also declares its transport and delivery contract.
3. **Connect and check.** In the saved graph, point the receiving input at the source node and output port. IsOS checks port compatibility and route availability using the [connection rules][doc:sdk.node.graph-edges]. At runtime, the receiving owner checks the payload against the descriptor and its admission rules.

For example, the IsOS button publishes [`button_activation@v0.2`][doc:types.button-activation] on its `activation` output. The demo graph connects it to the EI trigger’s `activation` input. The shared ID defines what both ports mean by the payload. Delivery also depends on the supported transport and owner admission for that route. See the [saved graph example][doc:sdk.node.node-profile-in-the-saved-graph].

<a id="doc-api-servers"></a><a id="server-interfaces"></a>

## Servers

The IsOS manager serves operator clients and coordinates deployments. EI and EOS expose owner interfaces for lifecycle and runtime data.

| Server | Clients and transport | Contract |
| --- | --- | --- |
| [IsOS][doc:interfaces.server.isos] | Web/TUI/CLI over local HTTP/WebSocket; private manager IPC | Graphs, catalogs, packages, deployment control, owner handoffs, status, logs and monitoring |
| [EI][doc:interfaces.server.ei] | Private owner Unix HTTP; northbound WebSockets | Setup, lifecycle, node delivery, operator input, missions and snapshots |
| [EOS][doc:interfaces.server.eos] | Private owner HTTP, resource/service exchange and compatibility transports | Setup, command admission, results, observations and Stop |

<a id="identity-admission-and-failure"></a>
**Identity and admission:** Follow the receiving server's public or owner-local path form and transport checks. [Graph naming][doc:sdk.node.namespaces] defines identities; [architecture][doc:system.overview] defines collaboration. A shared payload does not establish an executable route.

<a id="doc-interfaces-servers-versions-and-compatibility"></a><a id="versions-and-compatibility"></a>
**Compatibility:** Each interface states its accepted protocol and capability requirements. [Version identities][doc:versions.current-version-identities] are independent; product upgrades do not select new package pins or silently migrate saved graphs.

The [shared owner contract][doc:interfaces.server.isos.owner-session] covers session fencing, setup identity, and launch inventory. The [owner debugging contract][doc:interfaces.servers.owner-node-debugging] covers run-bound reads and software input. The [deployment and data trace][doc:system.overview.time-trace] explains how run and publication identities relate.

<!-- doc-navigation:start -->
<details>
<summary>Folder: docs</summary>

Browse documents and subfolders here.

- [Repository](../README.md)
- Documents in this folder:
  - [Documentation map](README.md)
  - [System architecture](architecture.md)
  - [Repository changelog](changelog.md)
  - [Contributing](contributing.md)
  - [Coding and Documentation Conventions](conventions.v2.0.3.md)
  - [Unified IsOS release](release.md)
  - [Runtime specifications](specs.md)
  - [IsOS first use](start.md)
- Subfolders:
  - [api/](api/)
  - [specs/](specs/)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design]: <specs.md>
[doc:interfaces.server.ei]: <api/server/ei.md>
[doc:interfaces.server.eos]: <api/server/eos.md>
[doc:interfaces.server.isos]: <api/server/isos.md>
[doc:interfaces.server.isos.owner-session]: <api/server/isos.md#doc-interfaces-server-isos-owner-session>
[doc:interfaces.servers]: <#servers>
[doc:interfaces.servers.owner-node-debugging]: <api/server/isos.md#doc-interfaces-servers-owner-node-debugging>
[doc:interfaces:zh]: <../docs_cn/api_cn.md>
[doc:isos.first-use]: <start.md>
[doc:nodes]: <specs.md#doc-specs-nodes>
[doc:nodes.isos.ui.input.button-group-interface]: <specs/node/isos/ui/button.md#doc-nodes-isos-ui-input-button-group-interface>
[doc:packages]: <start/cli/packages.md>
[doc:sdk.eos.hardware]: <specs/core/eos/adapters.md>
[doc:sdk.node]: <#nodes>
[doc:sdk.node.data-and-connections]: <api/node/data-and-connections.md>
[doc:sdk.node.debug-input-admission]: <api/node/registry-and-inspection.md#doc-sdk-node-debug-input-admission>
[doc:sdk.node.declaration]: <api/node/declaration.md>
[doc:sdk.node.graph-edges]: <api/node/data-and-connections.md#doc-sdk-node-graph-edges>
[doc:sdk.node.namespaces]: <api/node/declaration.md#doc-sdk-node-namespaces>
[doc:sdk.node.node-profile-in-the-saved-graph]: <#node-profile-in-the-saved-graph>
[doc:sdk.node.registry-and-inspection]: <api/node/registry-and-inspection.md>
[doc:sdk.node.saved-instances]: <api/node/saved-instances.md>
[doc:sdk.node.saved-node-instance]: <api/node/saved-instances.md#doc-sdk-node-saved-node-instance>
[doc:sdk.node.settings-and-selectors]: <api/node/declaration.md#doc-sdk-node-settings-and-selectors>
[doc:sdk.node.type]: <api/node/declaration.md#doc-sdk-node-type>
[doc:sdk.package]: <#packages>
[doc:sdk.package.bindings]: <api/package/bindings.md>
[doc:sdk.package.configuration]: <api/package/configuration.md>
[doc:sdk.package.contributions]: <api/package/contributions.md>
[doc:sdk.package.manifest]: <api/package/manifest.md>
[doc:sdk.package.minimal-native-release-example]: <api/package/native-example.md#doc-sdk-package-minimal-native-release-example>
[doc:sdk.package.native-example]: <api/package/native-example.md>
[doc:sdk.package.package-release-contract]: <api/package/manifest.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.qualification]: <api/package/qualification.md>
[doc:sdk.package.runtime-service-fields]: <api/package/contributions.md#doc-sdk-package-runtime-service-fields>
[doc:sdk.package.scaffolds]: <api/package/scaffolds.md>
[doc:sdk.package.verification]: <api/server/package-admission.md>
[doc:sdk.package.verified-package-admission]: <api/server/package-admission.md#doc-sdk-package-verified-package-admission>
[doc:system.overview]: <architecture.md>
[doc:system.overview.time-trace]: <architecture.md#doc-system-overview-time-trace>
[doc:system.overview.unified-extensions]: <architecture.md#doc-system-overview-unified-extensions>
[doc:types]: <#datatypes>
[doc:types.button-activation]: <api/type/descriptors.md#doc-types-button-activation>
[doc:types.cognition]: <api/type/cognition.md>
[doc:types.descriptors]: <api/type/descriptors.md>
[doc:types.hardware]: <api/type/hardware.md>
[doc:types.scene]: <api/type/scene.md>
[doc:versions.current-version-identities]: <../README.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
