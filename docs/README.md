<a id="documentation"></a>

# Documentation map

Start at the [repository README][doc:project] for the project introduction and first run. This supporting map helps you choose an owning guide by task, then locate its source.

[Repository][doc:project] · [中文][doc:docs:zh]

## Read by task

Choose the guide for your task. Each feature has one owning explanation; other pages link to it.

**Understand responsibilities and cross-core data flow.** Start with the [system architecture][doc:system.overview].

**Install, configure and run.** Start with [first deployment][doc:isos.first-use] and use the [GUI][doc:start.gui], [CLI][doc:isos.commands] or [TUI][doc:start.tui]. For installing and updating packages, see [package operations][doc:packages].

**Write an extension or integrate a client.** Use the [API map][doc:interfaces] to find node, package, data type, and server contracts.

**Understand algorithms, concurrency and storage.** See the [EI, EOS and IsOS implementation specs][doc:design].

**Change source or documentation:** [Contributing][doc:contributing]

**Publish the product:** [Release][doc:release]

**Find versions and migrations:** [Changelog][doc:versions.current-version-identities]

**Locate authored schemas and generated consumers:** [Contract source map][doc:contracts]

**Ownership:** Architecture explains the system. The API guides define public interfaces and built-in nodes, the specs explain implementation, and the start guides give operating procedures. [Contributing][doc:contributing.documentation-ownership] defines editing and consolidation rules.

**Names:** Graph paths, node types, package identities, ports and source modules have different scopes. See the [naming contract][doc:sdk.node.namespaces].

**Navigation:** The [repository README][doc:project] is the project entry point; this page is its supporting documentation map. Folder navigation is generated, and both languages follow the same reading paths. Asset locations are preserved.

## Repository layout

The directories below separate deployment management, cognition, hardware execution, user interfaces and shared contracts. Each entry explains what belongs there and links to its detailed guide.

**`crates/isos/`:** The Rust deployment manager and local API server. It loads saved graphs, verifies selected packages, applies deployments and supervises owner processes. Start here for deployment lifecycle or server changes; see [Graph deployment and process supervision][doc:design.isos].

**`crates/isos-node/`:** IsOS built-in node declarations and their concrete behavior, including UI input and monitoring nodes. A node's ports and settings belong with its declaration; common authoring mechanisms come from the [IsOS SDK][doc:sdk.isos].

**`crates/isos-node-sdk/`:** The authoring and external-worker SDK for IsOS nodes. It connects shared node declarations to IsOS-owned worker hosting so package authors can use the same interfaces as built-ins; see [IsOS SDK][doc:sdk.isos].

**`crates/node-sdk/`:** Shared Rust node infrastructure used through the IsOS and EOS SDKs. It provides declarations, datatype registration and validation, and local lifecycle/delivery mechanisms. Reusable payload definitions come from `contract/`; the [node contract][doc:sdk.node] defines their public rules.

**`ei/`:** The Python cognition and execution-bookkeeping component. `ei/node/` contains concrete nodes, `ei/lib/node/` supplies their SDK, and `ei/core/` contains reusable Cognition, Mission, Bridge and lifecycle services. Node-specific behavior stays with its node; shared algorithms and owner services belong in [Context, inference and mission execution][doc:design.ei].

**`eos/`:** The Rust hardware and execution component, including device adapters and Dispatcher admission for actuator commands. `eos/node/` contains concrete nodes, `eos/lib/node/` supplies the EOS SDK facade, and `eos/core/` owns reusable runtime, validation and resource services; see [Hardware resources and command admission][doc:design.eos].

**`ui/`:** The React browser workbench and Ink terminal interface, together with their shared client services. These clients inspect and operate deployments through server APIs; deployment and actuator admission remain with their owners. See [Workbench design][doc:design.isos.ui.webui].

**`contract/`:** Shared machine-readable interfaces: payload schemas, protocols, native headers, conformance fixtures and generated bindings. Repository-owned reusable public datatypes are defined here and exposed through SDKs; external packages supply their own namespaced descriptors through the same registry. Types private to one node or Core module stay beside their owner. The [contract source map][doc:contracts] identifies authored sources and generated consumers.

**`config/`:** Shipped configuration defaults and graph templates, including the demo graph and its UI composition. Use these as the supported starting points for configuration; the [first-use guide][doc:isos.first-use] explains how configuration reaches a deployment.

**`examples/`:** Focused examples for graph composition and node/package authoring. Each example explains its setup and supported scope, and links to the interfaces it demonstrates; see [Examples][doc:examples].

**`scripts/`, `tests/`:** Repository-wide generators, formatting/check tools and cross-component tests or fixtures. Component-specific tests also live beside their owning Rust crates or Python package. Use the [development checks][doc:contributing.verify-the-changed-boundary] to choose validation for the boundary you change.

**`docs/`, `docs_cn/`:** English documentation and its Chinese mirror. API pages define public contracts and built-ins, specs explain implementation, and start guides cover operation; the [documentation ownership rules][doc:contributing.documentation-ownership] explain where to make a change.

**`docs/assets/`:** Images and other assets shared by documentation pages. Both languages reference these resources; preserve their paths when reorganizing prose.

**`data/`:** Ignored local working data such as runtime state, user content, caches and verification logs. It holds machine/run-specific output rather than checked-in source; development evidence is saved under `data/test/<run-id>/`.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project]

**Read next:**

- [Contributors][doc:contributors]
- [API reading map][doc:interfaces]
- [Repository changelog][doc:versions]
- [Shared contracts and source resources][doc:contracts]
- [Runtime specifications][doc:design]
- [Unified IsOS release][doc:release]
- [Examples][doc:examples]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: docs</summary>

Browse documents and subfolders here.

- [Repository](../README.md)
- Documents in this folder:
  - [API reading map](api.md)
  - [System architecture](architecture.md)
  - [Repository changelog](changelog.md)
  - [Shared contracts and source resources](contract.md)
  - [Contributing](contributing.md)
  - [Coding and Documentation Conventions](conventions.v2.0.2.md)
  - [Unified IsOS release](release.md)
  - [Runtime specifications](specs.md)
  - [IsOS first use](start.md)
  - [Test and benchmark results](testing.md)
- Subfolders:
  - [api/](api/)
  - [specs/](specs/)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contracts]: <contract.md>
[doc:contributing]: <contributing.md>
[doc:contributing.documentation-ownership]: <contributing.md#doc-contributing-documentation-ownership>
[doc:contributing.verify-the-changed-boundary]: <contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:contributors]: <../CONTRIBUTORS.md>
[doc:design]: <specs.md>
[doc:design.ei]: <specs/core/ei.md>
[doc:design.eos]: <specs/core/eos.md>
[doc:design.isos]: <specs/core/isos.md>
[doc:design.isos.ui.webui]: <specs/core/isos/workbench.md>
[doc:docs:zh]: <../docs_cn/README_cn.md>
[doc:examples]: <../examples/README.md>
[doc:interfaces]: <api.md>
[doc:isos.commands]: <start/cli.md>
[doc:isos.first-use]: <start.md>
[doc:packages]: <start/cli/packages.md>
[doc:project]: <../README.md>
[doc:release]: <release.md>
[doc:sdk.isos]: <specs/core/isos/node-sdk.md>
[doc:sdk.node]: <api/node.md>
[doc:sdk.node.namespaces]: <api/node/declaration.md#doc-sdk-node-namespaces>
[doc:start.gui]: <start/gui.md>
[doc:start.tui]: <start/tui.md>
[doc:system.overview]: <architecture.md>
[doc:versions]: <changelog.md>
[doc:versions.current-version-identities]: <changelog.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
