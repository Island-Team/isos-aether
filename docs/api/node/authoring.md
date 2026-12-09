# Author nodes and package extensions

<a id="package-and-extension-sdk"></a>

[中文][doc:sdk:zh] · [Documentation][doc:docs] · [Server integration][doc:interfaces.servers] · [Package operations][doc:packages]

An IsOS package supplies versioned declarations and implementations. An author can develop a supported package outside this repository. The manager verifies the exact release selected in a saved graph, and the execution owner hosts the implementation.

<a id="doc-sdk-choose-an-implementation"></a>

## Choose an implementation

Choose the behavior your node supplies. Start with the corresponding example or interface, then [declare the registered type and its ports][doc:sdk.node.node-declaration-rules]. For the difference between a type ID, a saved instance path, a port name and a package pin, see [node names and scope][doc:sdk.node.namespaces].

| What you are building | Start here |
| --- | --- |
| A workbench input or readout | [Run a single-file Rust worker][doc:sdk.isos.run-the-single-file-example]. The IsOS external UI host accepts explicit input and read calls. Generic graph edges to contributed UI nodes remain unavailable. |
| A Python node for cognition or task processing | [Declare, inspect and run an EI node locally][doc:sdk.ei.authoring]. For deployment, select a supported [native or external worker host][doc:sdk.ei.worker]. The synchronous external protocol has no background publication. |
| A software processing node or skill for EOS | [Run a single-file Rust node][doc:sdk.eos.start-with-one-file]. Read the [execution interfaces][doc:sdk.eos] for hosting limits and the [pool dependency contract][doc:sdk.eos.pools] for admitted resource access. |
| A hardware adapter | [Declare a hardware adapter contribution][doc:sdk.eos.hardware]. The package service implements the device, EOS owns its lifecycle, and Dispatcher admits each actuator command. |
| A direct library call | Use the [Cognition and Mission library interfaces][doc:sdk.ei.library] or [EOS software library interfaces][doc:sdk.eos.library] for the selected capability. |

The host calls the implementation lifecycle. Graph ports describe data the node can exchange on an admitted route. A [native plugin][doc:sdk.native] exports a C ABI table and receives bounded host callbacks. Package verification and route admission remain separate checks.

Follow [external package authoring][doc:sdk.package.authoring] to build, select, and qualify an implementation.

<a id="doc-sdk-compatibility"></a><a id="compatibility"></a>

**Version compatibility.** Package, graph, payload and wire [version identities][doc:versions.current-version-identities] evolve independently. Check [reader preflight][doc:sdk.package.reader-and-feature-preflight] and [saved graph or package migration][doc:sdk.node.migrate-a-saved-profile-or-package-implementation] when updating a pinned release. Qualification preserves the selected pin.

<a id="detailed-interfaces"></a>

## Five SDK parts

Two shared interfaces support the three execution owners. These five parts describe source interfaces. A package can contribute to multiple supported owners through a common release manifest, with each implementation checked against its hosting contract.

| Part | Author interface |
| --- | --- |
| Node | [Declarations, payload descriptors, settings, ports and local lifecycle][doc:sdk.node]. Rust owner facades re-export `node-sdk` from `crates/node-sdk/`; EI implements the shared declarations in Python. |
| IsOS foundation | [Clocks, identities, diagnostics and native bindings][doc:sdk.foundation] in Rust `isos-foundation` and Python `isos_foundation`, plus the [bounded CPU bridge][doc:sdk.infra]. `isos-infra` is reserved for ML infrastructure. |
| IsOS | [External UI worker authoring and hosting][doc:sdk.isos] through Rust `isos-node-sdk` in `crates/isos-node-sdk/`. |
| EI | [Python node authoring][doc:sdk.ei.authoring] through `ei.lib.node`, with Cognition and Mission libraries and worker hosting. |
| EOS | [Software nodes, skills and native adapters][doc:sdk.eos] through Rust `eos-node-sdk` in `eos/lib/node/`. |

Import the selected owner SDK. The shared Rust SDK has no dependency on an owner facade. [Shared payload definitions][doc:types] live in the root `contract/` tree, and the [datatype registry][doc:sdk.node.unified-datatype-registration] enforces exact descriptor identity and collision rules. Core services require a declared, versioned dependency. Using a Foundation transport still requires owner route admission, and EOS controls resource grants and actuator admission.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Node authoring overview][doc:sdk.node]

**Read next:**

- [Shared IsOS foundation][doc:sdk.foundation]
- [Shared CPU bridge infrastructure][doc:sdk.infra]
- [Native plugin C ABI][doc:sdk.native]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/node</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Node port connections](data-and-connections.md)
  - [Node declarations](declaration.md)
  - [Shared IsOS foundation](foundation.md)
  - [Shared CPU bridge infrastructure](infra.md)
  - [Native plugin C ABI](native.md)
  - [Protobuf package datatypes](protobuf.md)
  - [Node registry and inspection](registry-and-inspection.md)
  - [Saved node instances](saved-instances.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:docs]: <../../README.md>
[doc:interfaces.servers]: <../server.md>
[doc:packages]: <../../start/cli/packages.md>
[doc:project]: <../../../README.md>
[doc:sdk.ei.authoring]: <../../specs/core/ei/node-sdk.md>
[doc:sdk.ei.library]: <../../specs/core/ei/library.md>
[doc:sdk.ei.worker]: <../../specs/core/ei/worker.md>
[doc:sdk.eos]: <../../specs/core/eos/node-sdk.md>
[doc:sdk.eos.hardware]: <../../specs/core/eos/adapters.md>
[doc:sdk.eos.library]: <../../specs/core/eos/library.md>
[doc:sdk.eos.pools]: <../../specs/core/eos/pool-sdk.md>
[doc:sdk.eos.start-with-one-file]: <../../specs/core/eos/node-sdk.md#doc-sdk-eos-start-with-one-file>
[doc:sdk.foundation]: <foundation.md>
[doc:sdk.infra]: <infra.md>
[doc:sdk.isos]: <../../specs/core/isos/node-sdk.md>
[doc:sdk.isos.run-the-single-file-example]: <../../specs/core/isos/node-sdk.md#doc-sdk-isos-run-the-single-file-example>
[doc:sdk.native]: <native.md>
[doc:sdk.node]: <../node.md>
[doc:sdk.node.migrate-a-saved-profile-or-package-implementation]: <saved-instances.md#doc-sdk-node-migrate-a-saved-profile-or-package-implementation>
[doc:sdk.node.namespaces]: <declaration.md#doc-sdk-node-namespaces>
[doc:sdk.node.node-declaration-rules]: <declaration.md#doc-sdk-node-node-declaration-rules>
[doc:sdk.node.unified-datatype-registration]: <../type/descriptors.md#doc-sdk-node-unified-datatype-registration>
[doc:sdk.package.authoring]: <../package/authoring.md>
[doc:sdk.package.reader-and-feature-preflight]: <../server/package-admission.md#doc-sdk-package-reader-and-feature-preflight>
[doc:sdk:zh]: <../../../docs_cn/api/node/authoring_cn.md>
[doc:types]: <../type.md>
[doc:versions.current-version-identities]: <../../changelog.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
