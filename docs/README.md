<a id="documentation"></a>

# Documentation map

Start at the [repository README][doc:project] for the project introduction and first run. This supporting map helps you choose an owning guide by task, then locate its source.

[Repository][doc:project] · [中文][doc:docs:zh]

## Read by task

Choose the guide for your task. Each feature has one owning explanation; other pages link to it.

**Understand responsibilities and cross-core dataflow:** [Architecture][doc:system.overview]

**Install, configure, run and recover:** [IsOS][doc:isos.first-use], [EI][doc:ei.first-use], [EOS][doc:eos.first-use]

**Install or manage packages:** [Package manager][doc:packages]

**Write a node, library or package:** [SDK][doc:sdk]

**Integrate an HTTP, WebSocket, RPC or owner client:** [Servers][doc:interfaces.servers]

**Look up reusable payload fields:** [Shared types][doc:types]

**Configure repository-supplied nodes:** [Built-in references][doc:nodes]

**Understand algorithms, concurrency and storage:** [Core design][doc:design]

**Change source or documentation:** [Contributing][doc:contributing]

**Find versions and migrations:** [Changelog][doc:versions.current-version-identities]

**Locate authored schemas and generated consumers:** [Contract source map][doc:contracts]

**Ownership:** Architecture explains the system; SDK/server/type references define public interfaces; node references define concrete built-ins; Core explains implementation; first use gives operating procedures. [Contributing][doc:contributing.documentation-ownership] defines editing and consolidation rules.

**Names:** Graph paths, node types, package identities, ports and source modules have different scopes. See the [naming contract][doc:sdk.node.namespaces].

**Navigation:** The [repository README][doc:project] is the project entry point; this page is its supporting documentation map. Folder navigation is generated, and both languages follow the same reading paths. Asset locations are preserved.

## Repository layout

The directories below separate deployment management, cognition, hardware execution, user interfaces and shared contracts. Each entry explains what belongs there and links to its detailed guide.

**`crates/isos/`:** The Rust deployment manager and local API server. It loads saved graphs, verifies selected packages, applies deployments and supervises owner processes. Start here for deployment lifecycle or server changes; see [IsOS Core][doc:design.isos].

**`crates/isos-node/`:** IsOS built-in node declarations and their concrete behavior, including UI input and monitoring nodes. A node's ports and settings belong with its declaration; common authoring mechanisms come from the [IsOS SDK][doc:sdk.isos].

**`crates/isos-node-sdk/`:** The authoring and external-worker SDK for IsOS nodes. It connects shared node declarations to IsOS-owned worker hosting so package authors can use the same interfaces as built-ins; see [IsOS SDK][doc:sdk.isos].

**`crates/node-sdk/`:** Shared Rust node infrastructure used through the IsOS and EOS SDKs. It provides declarations, datatype registration and validation, and local lifecycle/delivery mechanisms. Reusable payload definitions come from `contract/`; the [node contract][doc:sdk.node] defines their public rules.

**`ei/`:** The Python cognition and execution-bookkeeping component. `ei/node/` contains concrete nodes, `ei/lib/node/` supplies their SDK, and `ei/core/` contains reusable Cognition, Mission, Bridge and lifecycle services. Node-specific behavior stays with its node; shared algorithms and owner services belong in [EI Core][doc:design.ei].

**`eos/`:** The Rust hardware and execution component, including device adapters and Dispatcher admission for actuator commands. `eos/node/` contains concrete nodes, `eos/lib/node/` supplies the EOS SDK facade, and `eos/core/` owns reusable runtime, validation and resource services; see [EOS Core][doc:design.eos].

**`ui/`:** The React browser workbench and Ink terminal interface, together with their shared client services. These clients inspect and operate deployments through server APIs; deployment and actuator admission remain with their owners. See [Workbench design][doc:design.isos.ui.webui].

**`contract/`:** Shared machine-readable interfaces: payload schemas, protocols, native headers, conformance fixtures and generated bindings. Repository-owned reusable public datatypes are defined here and exposed through SDKs; external packages supply their own namespaced descriptors through the same registry. Types private to one node or Core module stay beside their owner. The [contract source map][doc:contracts] identifies authored sources and generated consumers.

**`config/`:** Shipped configuration defaults and graph templates, including the demo graph and its UI composition. Use these as the supported starting points for configuration; the [first-use guide][doc:isos.first-use] explains how configuration reaches a deployment.

**`examples/`:** Focused examples for graph composition and node/package authoring. Each example explains its setup and supported scope, and links to the interfaces it demonstrates; see [Examples][doc:examples].

**`scripts/`, `tests/`:** Repository-wide generators, formatting/check tools and cross-component tests or fixtures. Component-specific tests also live beside their owning Rust crates or Python package. Use the [development checks][doc:contributing.verify-the-changed-boundary] to choose validation for the boundary you change.

**`docs/`, `docs_cn/`:** English documentation and its Chinese mirror. API pages define public contracts, node references describe built-ins, Core pages explain implementation, and first-use guides cover operation; the [documentation ownership rules][doc:contributing.documentation-ownership] explain where to make a change.

**`docs/assets/`:** Images and other assets shared by documentation pages. Both languages reference these resources; preserve their paths when reorganizing prose.

**`data/`:** Ignored local working data such as runtime state, user content, caches and verification logs. It holds machine/run-specific output rather than checked-in source; development evidence is saved under `data/test/<run-id>/`.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project]

**Read next:**

- [Contributors][doc:contributors]
- [API reading map][doc:interfaces]
- [Shared data types][doc:types]
- [Repository changelog][doc:versions]
- [Shared contracts and source resources][doc:contracts]
- [Core runtime mechanisms][doc:design]
- [Built-in nodes][doc:nodes]
- [IsOS package manager][doc:packages]
- [Examples][doc:examples]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: docs</summary>

Browse documents and subfolders here.

- [Repository](../README.md)
- Documents in this folder:
  - [System architecture](architecture.md)
  - [Repository changelog](changelog.md)
  - [Shared contracts and source resources](contract.md)
  - [Contributing](contributing.md)
  - [Coding and Documentation Conventions](conventions.v2.0.1.md)
  - [IsOS package manager](package.md)
  - [Test and benchmark results](testing.md)
- Subfolders:
  - [api/](api/README.md)
  - [core/](core/README.md)
  - [node/](node/README.md)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contracts]: <contract.md>
[doc:contributing]: <contributing.md>
[doc:contributing.documentation-ownership]: <contributing.md#doc-contributing-documentation-ownership>
[doc:contributing.verify-the-changed-boundary]: <contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:contributors]: <../CONTRIBUTORS.md>
[doc:design]: <core/README.md>
[doc:design.ei]: <core/ei/README.md>
[doc:design.eos]: <core/eos/README.md>
[doc:design.isos]: <core/isos/README.md>
[doc:design.isos.ui.webui]: <core/isos/ui/webui.md>
[doc:docs:zh]: <../docs_cn/README_cn.md>
[doc:ei.first-use]: <start/ei.md>
[doc:eos.first-use]: <start/eos.md>
[doc:examples]: <../examples/README.md>
[doc:interfaces]: <api/README.md>
[doc:interfaces.servers]: <api/server.md>
[doc:isos.first-use]: <start/isos.md>
[doc:nodes]: <node/README.md>
[doc:packages]: <package.md>
[doc:project]: <../README.md>
[doc:sdk]: <api/sdk.md>
[doc:sdk.isos]: <api/sdk/isos.md>
[doc:sdk.node]: <api/sdk/node.md>
[doc:sdk.node.namespaces]: <api/sdk/node.md#doc-sdk-node-namespaces>
[doc:system.overview]: <architecture.md>
[doc:types]: <api/type.md>
[doc:versions]: <changelog.md>
[doc:versions.current-version-identities]: <changelog.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
