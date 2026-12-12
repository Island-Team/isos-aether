<a id="api-reading-map"></a>

# API

[中文][doc:interfaces:zh] | [System architecture][doc:system.overview] > API

The IsOS API follows the two phases of the [deployment lifecycle][doc:project.deployment-lifecycle]. During initialization, Build produces versioned package contributions, Apply resolves a saved graph against those declarations, and Launch starts its execution owners. At runtime, the owners exchange typed data and their interfaces expose the active run for inspection and control.

<a id="interface-modules"></a>

## How the interfaces fit together

```mermaid
flowchart LR
    BuiltIns["Built-ins"] -->|discovered by the core| Catalog["Catalog"]
    Package["Package"] -->|exact pin| Catalog
    Catalog -->|provides| NodeType["Node type"]
    Graph["Saved graph"] -->|contains| Node["Node instance"]
    Node -->|selects| NodeType
    NodeType -->|declares| Port["Port"]
    Port -->|references| DataType["Datatype descriptor"]
    NodeType -->|declares its execution core| Core["Execution core"]
```

A saved graph contains node instances. Each instance selects a node type, which declares its execution core and its input and output ports. Each port references the exact datatype of the payload it accepts or emits.

Built-in types and external package types enter the same selected catalog through different paths. An instance selects a built-in type by its type ID. An external type also requires the exact package pin. The IsOS manager verifies package selections and applies the saved graph. Each execution core hosts its admitted nodes. A matching datatype is one requirement for connecting ports. The owners also check the delivery contract and route.

**Packages.** An [external package](#doc-api-packages) supplies versioned declarations and implementations. IsOS verifies the release selected by the graph.

**Nodes.** A [node type](#doc-api-nodes) declares behavior, settings, and ports. The graph selects a type and records each instance’s configuration.

**Datatypes.** A [datatype descriptor](#doc-api-datatypes) defines payload meaning, encoding, schema, and size bounds.

**Servers.** The [server interfaces](#doc-api-servers) expose catalog and deployment operations to clients and define exchanges among IsOS, EI, and EOS.

The [architecture][doc:system.overview.unified-extensions] explains how packages and built-ins share graph interfaces across the three cores. The [configuration file layout][doc:design.isos.runtime.config-layout] shows where shared profiles, verified packages and generated owner inputs belong in a source checkout and in a prebuilt installation. The runtime specifications document current owner bindings and shipped implementations.

<a id="doc-api-packages"></a><a id="package-interfaces"></a><a id="package-authoring-and-registry-contracts"></a>

## Packages

An external package ships an exact release of node declarations, datatypes, runtime services, or resources. This section follows an SDK package from scaffold through deployment, then describes the editable source entry and the release manifest.

<a id="package-features"></a>

### Standard package workflow

```mermaid
flowchart LR
    Scaffold["Scaffold"] --> Declare["Declarations"] --> Configure["Configuration"] --> Launch["Launch plan"]
    Launch --> Build["Build"] --> Check["Qualification"] --> Publish["Publication"] --> Deploy["Deployment"]
```

Start with the SDK scaffold, add the declarations and runtime options the package needs, then deliver a checked release.

<a id="doc-sdk-package-authoring"></a><a id="develop-an-external-package"></a><a id="author-an-external-package"></a><a id="package-source-and-release-schemas"></a>

The package and deployment lifecycle uses the [Builder][doc:system.overview.builder], [Applier][doc:system.overview.applier], and [Launcher][doc:system.overview.launcher] roles.

**Scaffold**. Run `isos pkg new` to create the package directory and `isos-package.toml`. This SDK source entry identifies the package and selects its build inputs. See the [scaffold guide][doc:sdk.package.scaffolds] for the full schema and defaults.

```toml
format_version = 1

[package]
id = "vendor/example"
version = "0.2.0"
uuid = "16ecf74b-ff53-4eb3-a849-1f49b2ead970"

[[nodes]]
interface = "ei.owner.stage.v1"
target = "worker"
```

`package` identifies the release being built. Each item in `nodes` selects a supported SDK `interface`, and `target` names the entrypoint to build or package. The package connects the algorithm to the graph and the owner lifecycle. The algorithm code retains its internal state and execution.

`contributions` can point to an optional `node.json`, a JSON object that adds node, datatype, or node-set declarations. `launch` can point to an optional `launch.json`, a JSON array of managed runtime services. Both filenames are examples and paths are relative to the checkout root. The builder merges their contents into the release manifest’s `node_contributions`, while `files` names files to carry in the archive.

`package_config` selects operator-editable configuration inputs. `compatibility` sets the supported IsOS range and owner capabilities, and `dependencies` pins the package releases needed to build or install consistently.

<a id="contribution-fields"></a><a id="doc-sdk-package-generated-payload-bindings"></a>

**Declarations**. The package ID and version identify a release. A [node](#doc-api-nodes) type ID identifies a registered implementation under its execution core, and a [datatype](#doc-api-datatypes) ID identifies the payload contract shared by ports. Built-ins and external types use the same selected catalog. Source filenames and archive paths identify files within the package.

<a id="release--package-owned-configuration-form"></a><a id="resources"></a><a id="resources--generic-package-resources"></a><a id="doc-sdk-package-generic-package-resources"></a>

**Configuration**. Add an [operator form, TOML template, and optional checker][doc:sdk.package.configuration] where needed. The package can also carry resource files, reusable node sets, and complete graphs for import.

<a id="process"></a><a id="process--generic-process-contribution"></a><a id="doc-sdk-package-generic-process-contribution"></a><a id="process--generic-skill-selection"></a><a id="release--runtime-service-fields-021"></a>

**Launch plan**. Declare package-level service entrypoints, readiness dependencies, and resources in `launch.json`. The manager starts and supervises these services when selected EOS hardware nodes bind them in the graph. An algorithm that needs its own managed process supplies a worker entrypoint to its execution owner. An in-process algorithm supplies a native library and ABI for the owner to load. Runtime hosting uses these declarations from the verified release.

<a id="release"></a><a id="release--package-release-contract"></a><a id="doc-sdk-package-package-release-contract"></a><a id="source-build"></a><a id="minimal-native-release-example"></a><a id="doc-sdk-package-minimal-native-release-example"></a><a id="build-one-package"></a>

**Build**. Run `isos pkg build` to create the archive and `release.json`. The JSON excerpt shows common output fields. For the full rules, see the [release manifest contract][doc:sdk.package.manifest]. For a package using a native library, see the [minimal native release][doc:sdk.package.native-example].

```json
{
  "contract": "isos.package@v1",
  "schema_version": "0.2.4",
  "id": "vendor/example",
  "version": "0.2.0",
  "kind": "component",
  "source_commit": "...",
  "contracts": ["..."],
  "compatibility": {
    "...": "..."
  },
  "node_contributions": {
    "node_types": [{"...": "..."}],
    "data_types": [{"...": "..."}],
    "runtime_services": [{"...": "..."}],
    "...": "..."
  },
  "package_config": {
    "...": "..."
  },
  "adapters": [{"...": "..."}],
  "graphs": [{"...": "..."}],
  "dependencies": [{"id": "vendor/shared", "version": "1.0.0", "uuid": "..."}],
  "assets": [{"os": "linux", "arch": "x86_64", "url": "...", "size_bytes": 12345, "sha256": "...", "...": "..."}],
  "...": "..."
}
```

`contract` and `schema_version` select manifest rules. `id` and `version` pin the release, `kind` classifies it for discovery, and `source_commit` records build provenance. `contracts`, `compatibility`, and `dependencies` record lineage, owner capabilities, version bounds, and dependency pins.

`node_contributions` holds prepared declarations. `package_config` binds configuration files by digest, `adapters` declares hardware adapters, and `graphs` lists drafts for import. `assets` lists host-specific archives and supplies each download URL, byte length, and SHA-256 for verification.

<a id="verification"></a><a id="verification--verified-package-admission"></a><a id="doc-sdk-package-verified-package-admission"></a><a id="verification--reader-and-feature-preflight"></a><a id="doc-sdk-package-reader-and-feature-preflight"></a><a id="verification--reader-identity-fields"></a><a id="verification--diagnostic-fields"></a><a id="verify-run-evolve"></a>

**Qualification**. Run `isos pkg check` to rebuild from a clean checkout and qualify that exact archive against its candidate graphs. Retain the archive and evidence described in the [qualification guide][doc:sdk.package.qualification].

**Publication**. Run `isos pkg release --checked` with the checked candidate. GitHub hosts its archive, and the IsOS Package Center receives its manifest for approval.

<a id="add-communication-and-configuration"></a>

**Deployment**. After Center approval, [install the exact release][doc:packages] and select it in a saved graph. The manager verifies it under the [package admission rules][doc:sdk.package.verification]. Check and Apply the graph, then Run, inspect, and Stop.

<a id="doc-api-nodes"></a><a id="node-authoring-overview"></a>

## Nodes

A node is a thin interface wrapper around an algorithm or capability and a checkpoint in the data graph. Its named inputs and outputs show what data reaches that step and what it produces. For example, you can follow an observation from a device through processing to a decision, then open the corresponding implementation to see how it works. The algorithm lives behind the wrapper in the owning core or package.

A node type declares the wrapper’s interface. A saved node profile selects one instance of that type and records its settings and connections. Use this contract to read a profile, declare a type or check what the selected owner can execute. The built-in node reference describes individual behaviors.

### Built-in node workflow

```mermaid
flowchart LR
    Place["Source layout"] --> Declare["SDK declaration"] --> Discover["Discovery"] --> Verify["Verification"]
```

Built-in nodes ship with the IsOS product. Their declarations and implementations live in the owning core’s source tree and use its SDK. Built-ins and external packages share the node, port, and datatype contracts and use the same selected catalog for graph admission.

**Source layout**. Put the declaration and implementation in the owning node tree, `crates/isos-builtin-nodes/`, `ei/node/`, or `crates/eos-builtin-nodes/`. External packages use their own checkout layout and declare their packaged implementations through the verified release.

<a id="find-the-contract-you-need"></a><a id="namespaces"></a><a id="doc-sdk-node-namespaces"></a><a id="doc-sdk-node-type"></a><a id="type"></a><a id="type--registered-node-type"></a><a id="ports"></a><a id="ports--node-ports"></a><a id="doc-sdk-node-node-ports"></a><a id="selectors"></a><a id="selectors--settings-and-selectors"></a><a id="doc-sdk-node-settings-and-selectors"></a><a id="extensions"></a><a id="doc-sdk-node-versioned-node-extensions"></a><a id="authoring"></a><a id="authoring--node-declaration-rules"></a><a id="doc-sdk-node-node-declaration-rules"></a><a id="data_types"></a><a id="data_types--node-data-types"></a><a id="doc-sdk-node-node-data-types"></a><a id="doc-sdk-node-unified-datatype-registration"></a><a id="data_types--isolated-library-and-scene-descriptor-identities"></a><a id="edges"></a><a id="edges--graph-edges"></a><a id="doc-sdk-node-graph-edges"></a><a id="doc-sdk-node-publication-multiplicity"></a>

**SDK declaration**. Describe the type, ports, settings, and lifecycle through the owning SDK and bind the canonical datatypes. The [node declaration guide][doc:sdk.node.declaration] covers service and action endpoints as well.

<a id="registry"></a><a id="registry--custom-node-registry-v023"></a><a id="doc-sdk-node-custom-node-registry-v023"></a><a id="registry--package-and-core-registry-boundary"></a><a id="registry--implementation-forms"></a><a id="registry--data-and-carrier"></a><a id="doc-sdk-node-inspection"></a><a id="doc-sdk-node-debug-input-admission"></a>

**Discovery**. IsOS and EOS generate built-in registries and bindings at build time. EI discovers its shipped Python declarations at runtime. A saved graph selects a built-in by its type ID. The [registry and inspection guide][doc:sdk.node.registry-and-inspection] explains catalog provenance and inspection results.

**Verification**. Check admission, node behavior, and Stop through the selected catalog and owning runtime. See the [change verification guide][doc:contributing.verify-the-changed-boundary].

<a id="instance"></a><a id="instance--saved-node-instance"></a><a id="doc-sdk-node-saved-node-instance"></a><a id="requirements"></a><a id="doc-sdk-node-requirements"></a><a id="robot-bound-graph"></a><a id="doc-sdk-node-robot-bound-graph-031"></a><a id="profile"></a><a id="profile--node-profile-in-the-saved-graph"></a><a id="doc-sdk-node-node-profile-in-the-saved-graph"></a>

### Node profile in the saved graph

**Node profile**. The saved graph keys `nodes` by full instance path, such as `isos/ui/button/trigger`. An instance selects a registered type whose [namespace][doc:sdk.node.namespaces] identifies its core, layer, group, and interface version. The JSON excerpt uses `"..."` for omitted fields and values. See [saved node instances][doc:sdk.node.saved-instances] for the full rules.

```json
{
  "nodes": {
    "eos/primary/hardware/camera/example": {
      "node_type": "eos.hardware.camera.example@v0.2",
      "label": "Example camera",
      "description": "Illustrative node profile",
      "settings": {
        "...": "..."
      },
      "inputs": {
        "control": {
          "node": "...",
          "output": "..."
        },
        "...": "..."
      },
      "package": {
        "id": "vendor/example",
        "version": "0.2.0"
      },
      "resources": {
        "...": "..."
      },
      "service_bindings": {
        "...": "..."
      },
      "debug_inputs": ["..."],
      "debug_endpoints": ["..."],
      "hardware_id": "camera-0",
      "adapter": {
        "...": "..."
      },
      "...": "..."
    }
  }
}
```

`node_type` selects the registered type. `label` and `description` provide display text, `settings` supplies declared setting values, and `inputs` maps each receiving input to a source node and output port. See [port connections][doc:sdk.node.data-and-connections] for other binding forms.

External types select their exact release in `package`. `resources` and `service_bindings` select owner-supported resources and services. `hardware_id` and `adapter` select robot-local hardware and its [adapter][doc:sdk.eos.hardware]. `debug_inputs` and `debug_endpoints` allow selected inputs and calls under the [debug admission rules][doc:sdk.node.debug-input-admission].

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

Read the destination first. The `inputs.activation` entry on `ei/bridge/input/trigger` names the source instance and its output. The [button declaration](../crates/isos-builtin-nodes/ui/button/trigger.rs) and [EI input declaration](../ei/node/bridge/input/trigger/__init__.py) both bind `button_activation@v0.2` to the `unix_socket` carrier and protocol `{owner:"isos", id:"button-activation", version:"1"}`. The EI declaration also names the button type and output as its ingress. During Run, the button publishes an [activation value][doc:types.button-activation] over that admitted connection. The [button reference][doc:nodes.isos.ui.input.button-group-interface] covers event handling and Stop.

<a id="doc-api-datatypes"></a><a id="datatype-interfaces"></a>

## Datatypes

A datatype is a payload contract shared by built-in nodes and external packages. Its descriptor defines the exact versioned ID, meaning, encoding, shape, and byte bound. Ports reference the descriptor by ID.

<a id="find-a-datatype"></a>

Use the [datatype contracts guide][doc:types.descriptors] for registration rules, the built-in descriptor catalog, and the authored schemas and generated resources behind them. Read the [cognition][doc:types.cognition], [hardware][doc:types.hardware], or [scene][doc:types.scene] reference for payload fields and units. To ship a new descriptor with a package, follow the [contribution manifest][doc:sdk.package.contributions] and [binding workflow][doc:sdk.package.bindings].

### Use a datatype between node ports

1. **Choose or define a type.** Reuse a descriptor with the right semantics, or register a new exact, versioned ID. External packages declare their descriptors in `node_contributions.data_types`.
2. **Declare the ports.** Set `data_type` to the same exact ID on the output and the receiving input. Each port also declares its transport and delivery contract.
3. **Connect and check.** In the saved graph, point the receiving input at the source node and output port. IsOS checks port compatibility and route availability using the [connection rules][doc:sdk.node.graph-edges]. At runtime, the receiving owner checks the payload against the descriptor and its admission rules.

For example, the IsOS button publishes `button_activation@v0.2` on its `activation` output. The demo graph connects it to the EI trigger’s `activation` input. The shared ID defines what both ports mean by the payload. Delivery also depends on the supported transport and owner admission for that route. See the [saved graph example](#doc-sdk-node-node-profile-in-the-saved-graph).

<a id="doc-api-servers"></a><a id="server-interfaces"></a>

## Servers

During initialization, package authoring interfaces define Build inputs and outputs. The IsOS manager exposes Apply and Launch to operator clients and coordinates startup through the EI and EOS owner interfaces. During runtime, the manager serves status, logs, monitoring, and Stop. EI and EOS expose the owner interfaces for node data and lifecycle coordination.

| Server | Clients and transport | Contract |
| --- | --- | --- |
| [IsOS][doc:interfaces.server.isos] | Web/TUI/CLI over local HTTP/WebSocket; private manager IPC | Graphs, catalogs, packages, deployment control, owner handoffs, status, logs and monitoring |
| [EI][doc:interfaces.server.ei] | Private owner Unix HTTP; northbound WebSockets | Setup, lifecycle, node delivery, operator input, missions and snapshots |
| [EOS][doc:interfaces.server.eos] | Private owner HTTP, resource/service exchange and compatibility transports | Setup, command admission, results, observations and Stop |

<a id="identity-admission-and-failure"></a>
**Identity and admission:** Follow the receiving server's public or owner-local path form and transport checks. Graph naming defines identities; architecture defines collaboration. A shared payload does not establish an executable route.

<a id="doc-interfaces-servers-versions-and-compatibility"></a><a id="versions-and-compatibility"></a>
**Compatibility:** Each interface states its accepted protocol and capability requirements. [Version identities][doc:versions.current-version-identities] are independent; product upgrades do not select new package pins or silently migrate saved graphs.

The [shared owner contract][doc:interfaces.server.isos.owner-session] covers session fencing, setup identity, and launch inventory. The owner debugging contract covers run-bound reads and software input. The [deployment and data trace][doc:system.overview.time-trace] explains how run and publication identities relate.

## Authoring and verification guides

- [P01 frozen verification cases][doc:crates.isos.tests.fixtures.package-verification]
- [Reader feature cases][doc:crates.isos.tests.fixtures.reader-features]
- [Author nodes and package extensions][doc:sdk]

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:crates.isos.tests.fixtures.package-verification]: <../tests/rust/isos/fixtures/package_verification/README.md>
[doc:crates.isos.tests.fixtures.reader-features]: <../tests/rust/isos/fixtures/reader_features/README.md>
[doc:design.isos.runtime.config-layout]: <specs/core/isos/deployment.md#doc-design-isos-runtime-config-layout>
[doc:interfaces.server.ei]: <api/server/ei.md>
[doc:interfaces.server.eos]: <api/server/eos.md>
[doc:interfaces.server.isos]: <api/server/isos.md>
[doc:interfaces.server.isos.owner-session]: <api/server/isos.md#doc-interfaces-server-isos-owner-session>
[doc:interfaces:zh]: <../docs_cn/api_cn.md>
[doc:nodes.isos.ui.input.button-group-interface]: <specs/node/isos/ui/button.md#doc-nodes-isos-ui-input-button-group-interface>
[doc:packages]: <start/packages.md>
[doc:project.deployment-lifecycle]: <../README.md#doc-project-deployment-lifecycle>
[doc:sdk]: <api/node/authoring.md>
[doc:sdk.eos.hardware]: <specs/core/eos/adapters.md>
[doc:sdk.node.data-and-connections]: <api/node/data-and-connections.md>
[doc:sdk.node.debug-input-admission]: <api/node/registry-and-inspection.md#doc-sdk-node-debug-input-admission>
[doc:sdk.node.declaration]: <api/node/declaration.md>
[doc:sdk.node.graph-edges]: <api/node/data-and-connections.md#doc-sdk-node-graph-edges>
[doc:sdk.node.namespaces]: <api/node/declaration.md#doc-sdk-node-namespaces>
[doc:sdk.node.registry-and-inspection]: <api/node/registry-and-inspection.md>
[doc:sdk.node.saved-instances]: <api/node/saved-instances.md>
[doc:sdk.package.bindings]: <api/package/bindings.md>
[doc:sdk.package.configuration]: <api/package/configuration.md>
[doc:sdk.package.contributions]: <api/package/contributions.md>
[doc:sdk.package.manifest]: <api/package/manifest.md>
[doc:sdk.package.native-example]: <api/package/native-example.md>
[doc:sdk.package.qualification]: <api/package/qualification.md>
[doc:sdk.package.scaffolds]: <api/package/scaffolds.md>
[doc:sdk.package.verification]: <api/server/package-admission.md>
[doc:system.overview]: <architecture.md>
[doc:system.overview.applier]: <architecture.md#doc-system-overview-applier>
[doc:system.overview.builder]: <architecture.md#doc-system-overview-builder>
[doc:system.overview.launcher]: <architecture.md#doc-system-overview-launcher>
[doc:system.overview.time-trace]: <specs/core/isos/deployment.md#doc-system-overview-time-trace>
[doc:system.overview.unified-extensions]: <architecture.md#doc-system-overview-unified-extensions>
[doc:types.button-activation]: <api/type/descriptors.md#doc-types-button-activation>
[doc:types.cognition]: <api/type/cognition.md>
[doc:types.descriptors]: <api/type/descriptors.md>
[doc:types.hardware]: <api/type/hardware.md>
[doc:types.scene]: <api/type/scene.md>
[doc:versions.current-version-identities]: <../README.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
