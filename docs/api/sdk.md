# Package and extension SDK

[中文][doc:sdk:zh] · [Documentation][doc:docs] · [Server integration][doc:interfaces.servers] · [Package manager and CLI][doc:packages]

This is the entry point for writing an IsOS package. A package supplies versioned declarations and verified implementations; IsOS admits its exact release into a saved graph, and the selected owner runs it. You do not need to modify the IsOS repository to contribute a supported package. For changes inside this repository, also follow [contributing][doc:contributing].

See the [documentation entry point][doc:sdk.node.namespaces] for names, scope, and basic node design. This page begins the package author journey with implementation selection.

## Five SDK parts

The SDK has two shared parts and three execution-owner parts. Choose one owner facade for a node, then use the shared contracts it implements. These are interface boundaries in the current source tree, not five separately published distributions or five execution owners.

| Part | Responsibility | External author entry |
| --- | --- | --- |
| Node | Owner-neutral declarations, payload descriptors, settings, ports, validation, local lifecycle and inspection | [Node contract][doc:sdk.node]; Rust `node-sdk` at `crates/node-sdk/`, exposed through owner facades; Python equivalents through `ei.lib.node` |
| IsOS foundation | Common clocks, identities, diagnostics and bounded transport mechanisms | [Foundation][doc:sdk.foundation]; Rust `isos-foundation` and Python `isos_foundation`; [CPU bridge][doc:sdk.infra] for transport |
| IsOS | IsOS node authoring and external UI worker hosting | [IsOS SDK][doc:sdk.isos]; Rust `isos-node-sdk` at `crates/isos-node-sdk/` |
| EOS | EOS software nodes, native adapters, skills and declared pool dependencies | [EOS SDK][doc:sdk.eos]; Rust `eos-node-sdk` at `eos/lib/node/`, with focused [hardware][doc:sdk.eos.hardware], [library][doc:sdk.eos.library] and [pool][doc:sdk.eos.pools] interfaces |
| EI | Python node authoring, Cognition/Mission libraries and package worker hosting | [EI authoring][doc:sdk.ei.authoring]; Python `ei.lib.node`, [libraries][doc:sdk.ei.library] and [worker contract][doc:sdk.ei.worker] |

**Dependency direction:** The IsOS and EOS Rust facades re-export `node-sdk`; the shared Rust SDK does not depend on either owner. EI implements the shared declaration contract in Python rather than importing a Rust facade. Foundation provides reusable mechanisms independently of node declarations. Using a foundation transport does not make that transport an admitted graph route. `isos-infra` is reserved for ML infrastructure; it is not a sixth general-purpose SDK part.

**Public boundary:** Import the selected SDK facade rather than manager or owner implementation modules. Shared payload meaning is owned by [API types][doc:types] and root `contract/`; exact descriptor identity and collision checks follow the node contract. Owner Core services are usable only through their explicitly versioned dependency interfaces. The manager owns package verification, Apply and run identity; EOS owns resource grants and Dispatcher admission. Neither the Node SDK nor Foundation grants those capabilities.

**Packaging across all five parts:** The [package contract][doc:sdk.package] is the common distribution envelope, and the [native ABI][doc:sdk.native] is a hosting option. They are supporting contracts rather than additional execution owners. One package may contain contributions for multiple supported owners, each checked against its own implementation interface. This organization does not change package, graph, payload or wire versions.

## Develop an external package

1. Choose the owner and supported host from the table below. Start with its complete runnable example: [IsOS single-file worker][doc:sdk.isos.run-the-single-file-example], [EOS single-file node][doc:sdk.eos.start-with-one-file], or [EI Python node][doc:sdk.ei.authoring]. Keep settings, payloads, ports and behavior together; inspection must not start devices or model services.
2. Declare exact payload identities, byte bounds, settings defaults and validation, lifecycle and Stop behavior through that SDK. Inspect and export the declaration, and exercise it locally. Exported inventory is review input, not a release manifest or proof of owner admission.
3. Assemble a release using the [minimal native release example][doc:sdk.package.minimal-native-release-example] and the selected owner's hosting contract. Declare implementation entrypoints, host assets and digests, resources, dependencies, required capabilities and supported route claims in the [package manifest][doc:sdk.package]. Use real release provenance before publication.
4. Install or link the package through [package operations][doc:packages]. Select its exact pin in a saved graph, refresh graph requirements, validate and Apply the saved revision, then Run through [first use][doc:isos.first-use]. Port compatibility alone does not qualify a new route.
5. Verify a typed successful call, invalid settings and payload rejection, dependency or callback failure, stale run/revision rejection and Stop at the actual owner boundary. Inspect readiness and failure evidence before qualifying or publishing the release. A local example passing does not qualify a deployed package.

**Current hosting limits:** IsOS contributed UI workers use explicit input/read calls; generic graph edges remain unavailable. EI local Python authoring is not an automatic Python package loader: deployed contributions use the documented native or external worker interfaces, whose synchronous request/reply protocol does not support background publication. EOS pool access and actuator commands require explicit owner admission. Consult the selected owner contract before promising a deployment capability.

<a id="doc-sdk-choose-an-implementation"></a>

## Choose an implementation

A node has two interfaces: the owner calls its implementation lifecycle, while declared graph ports describe the data it can exchange. A native plugin exports a C ABI table and receives limited host callbacks. Port compatibility, package registration, and route admission are additional checks; loading a `.so` does not connect it to every compatible node or grant access to arbitrary core internals.

| Owner | Author entry point |
| --- | --- |
| IsOS | [IsOS authoring and worker interfaces][doc:sdk.isos] |
| EI | [EI authoring][doc:sdk.ei.authoring] and [worker interfaces][doc:sdk.ei.worker] |
| EOS | [EOS authoring and execution interfaces][doc:sdk.eos] |
| Direct libraries | [EI libraries][doc:sdk.ei.library] and [EOS libraries][doc:sdk.eos.library] |

For physical hardware, start with the EOS [adapter contribution contract][doc:sdk.eos]. The package service provides the hardware implementation, the owner owns its lifecycle, and Dispatcher admits every actuator command. Neither a library call nor a declared port bypasses that admission.

<a id="build-one-package"></a>
**Package example:** Follow the [minimal native release][doc:sdk.package.minimal-native-release-example] for one complete build, manifest and graph-selection example.

<a id="add-communication-and-configuration"></a>
**Communication and settings:** The [node contract][doc:sdk.node] owns declarations, ports, settings, rates and route compatibility. The [package contract][doc:sdk.package] owns service configuration and resources; [shared types][doc:types] own reusable payloads.

<a id="verify-run-evolve"></a>
**Delivery:** Build and qualify the selected implementation through the [package contract][doc:sdk.package.verified-package-admission]. Use [package operations][doc:packages] to install or publish, [first use][doc:isos.first-use] to run, and [contributing][doc:contributing.verify-the-changed-boundary] for source checks.

<a id="doc-sdk-compatibility"></a><a id="compatibility"></a>
**Compatibility:** [Version identities][doc:versions.current-version-identities] are independent. The [reader preflight][doc:sdk.package.reader-and-feature-preflight] and [graph migration][doc:sdk.node.migrate-a-saved-profile-or-package-implementation] define admission and conversion. Qualification does not silently change selected pins.

## Detailed interfaces

| Task | Owner |
| --- | --- |
| Release manifests, resources and source builds | [Package][doc:sdk.package] |
| Graphs, declarations and registration | [Nodes][doc:sdk.node] |
| C ABI and memory ownership | [Native ABI][doc:sdk.native] |
| IsOS authoring and external UI workers | [IsOS][doc:sdk.isos] |
| EI authoring, direct libraries and workers | [Authoring][doc:sdk.ei.authoring], [libraries][doc:sdk.ei.library], [workers][doc:sdk.ei.worker] |
| EOS authoring, hardware, libraries and pools | [EOS][doc:sdk.eos], [hardware][doc:sdk.eos.hardware], [libraries][doc:sdk.eos.library], [pools][doc:sdk.eos.pools] |
| Shared clocks, diagnostics and native Python binding | [Foundation][doc:sdk.foundation] |
| CPU transport protocol | [CPU bridge][doc:sdk.infra] |

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project]

**Read next:**

- [EI node authoring and discovery][doc:sdk.ei.authoring]
- [EI library interfaces][doc:sdk.ei.library]
- [EI worker and hosting interfaces][doc:sdk.ei.worker]
- [EOS node and skill SDK][doc:sdk.eos]
- [Shared IsOS foundation][doc:sdk.foundation]
- [Shared CPU bridge infrastructure][doc:sdk.infra]
- [IsOS node SDK and external workers][doc:sdk.isos]
- [Native plugin C ABI][doc:sdk.native]
- [Node authoring, graph profiles, and registration][doc:sdk.node]
- [Package authoring and registry contracts][doc:sdk.package]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [API reading map](README.md)
  - [Server interfaces](server.md)
  - [Shared data types](type.md)
- Subfolders:
  - [sdk/](sdk/)
  - [server/](server/)
  - [type/](type/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing]: <../contributing.md>
[doc:contributing.verify-the-changed-boundary]: <../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:docs]: <../README.md>
[doc:interfaces.servers]: <server.md>
[doc:isos.first-use]: <../start/isos.md>
[doc:packages]: <../package.md>
[doc:project]: <../../README.md>
[doc:sdk.ei.authoring]: <sdk/ei/authoring.md>
[doc:sdk.ei.library]: <sdk/ei/library.md>
[doc:sdk.ei.worker]: <sdk/ei/worker.md>
[doc:sdk.eos]: <sdk/eos.md>
[doc:sdk.eos.hardware]: <sdk/eos/hardware.md>
[doc:sdk.eos.library]: <sdk/eos/library.md>
[doc:sdk.eos.pools]: <sdk/eos/pools.md>
[doc:sdk.eos.start-with-one-file]: <sdk/eos.md#doc-sdk-eos-start-with-one-file>
[doc:sdk.foundation]: <sdk/foundation.md>
[doc:sdk.infra]: <sdk/infra.md>
[doc:sdk.isos]: <sdk/isos.md>
[doc:sdk.isos.run-the-single-file-example]: <sdk/isos.md#doc-sdk-isos-run-the-single-file-example>
[doc:sdk.native]: <sdk/native.md>
[doc:sdk.node]: <sdk/node.md>
[doc:sdk.node.migrate-a-saved-profile-or-package-implementation]: <sdk/node.md#doc-sdk-node-migrate-a-saved-profile-or-package-implementation>
[doc:sdk.node.namespaces]: <sdk/node.md#doc-sdk-node-namespaces>
[doc:sdk.package]: <sdk/package.md>
[doc:sdk.package.minimal-native-release-example]: <sdk/package.md#doc-sdk-package-minimal-native-release-example>
[doc:sdk.package.reader-and-feature-preflight]: <sdk/package.md#doc-sdk-package-reader-and-feature-preflight>
[doc:sdk.package.verified-package-admission]: <sdk/package.md#doc-sdk-package-verified-package-admission>
[doc:sdk:zh]: <../../docs_cn/api/sdk_cn.md>
[doc:types]: <type.md>
[doc:versions.current-version-identities]: <../changelog.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
