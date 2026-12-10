<a id="documentation"></a>

# Documentation map

Start at the [repository README][doc:project] for the project introduction and first run. This supporting map helps you choose an owning guide by task, then locate its source.

[中文][doc:docs:zh]

<a id="read-by-task"></a><a id="documentation-tree"></a>

The major branches below follow the reader’s path from the repository introduction to operating instructions, contracts, and implementation details.

- **[Project README][doc:project].** Start with the platform overview and the shipped demo.
  - **[Architecture][doc:system.overview].** Follow owner boundaries, data flow, and implementation status.
  - **[First use][doc:isos.first-use].** Install, configure, run, and stop a deployment.
    - [GUI][doc:start.gui], [CLI][doc:isos.commands], and [TUI][doc:start.tui] cover the three operator clients. [Package operations][doc:packages] covers installation and updates.
  - **[API][doc:interfaces].** Read the public contracts.
    - [Nodes][doc:sdk.node] covers declarations, instances, connections, and inspection.
    - [Packages][doc:sdk.package] covers manifests, contributions, verification, and qualification.
    - [Datatypes][doc:types] covers descriptors, payload meanings, registration, and the shared contract sources.
    - [Servers][doc:interfaces.servers] covers the IsOS, EI, and EOS service interfaces.
  - **[Runtime specifications][doc:design].** Look up implementation details by owner.
    - [Core modules][doc:design.core] covers IsOS deployment, EI cognition and execution, and EOS hardware and admission.
    - [Built-in nodes][doc:nodes] covers shipped behavior by core, layer, and group.
  - **Project development.** Find change and verification steps in [contributing][doc:contributing]. The [examples][doc:examples] show composition and authoring.
  - **Delivery.** The root `roadmap.md` tracks milestones and acceptance criteria. The [release guide][doc:release] covers publication and the [changelog][doc:versions.current-version-identities] records versions and completed changes.

**Ownership:** Architecture explains system design and implementation status. API guides define public interfaces. Node specs document built-ins, Core specs explain runtime mechanisms, and start guides give operating procedures. [Contributing][doc:contributing.documentation-ownership] defines editing and consolidation rules.

**Names:** Graph paths, node types, package identities, ports and source modules have different scopes. See the [naming contract][doc:sdk.node.namespaces].

**Navigation:** The [repository README][doc:project] is the project entry point; this page is its supporting documentation map. Folder navigation is generated, and both languages follow the same reading paths. Asset locations are preserved.

## Repository layout

The directories below separate deployment management, cognition, hardware execution, user interfaces and shared contracts. Each entry explains what belongs there and links to its detailed guide.

**`crates/isos/`:** The Rust deployment manager and local API server. It loads saved graphs, verifies selected packages, applies deployments and supervises owner processes. Start here for deployment lifecycle or server changes; see [Graph deployment and process supervision][doc:design.isos].

**`crates/isos-node/`:** IsOS built-in node declarations and their concrete behavior, including UI input and monitoring nodes. A node's ports and settings belong with its declaration; common authoring mechanisms come from the [IsOS SDK][doc:sdk.isos].

**`crates/isos-node-sdk/`:** The authoring and external-worker SDK for IsOS nodes. It connects shared node declarations to IsOS-owned worker hosting so package authors can use the same interfaces as built-ins; see [IsOS SDK][doc:sdk.isos].

**`crates/node-sdk/`:** Shared Rust node infrastructure used through the IsOS and EOS SDKs. It provides declarations, datatype registration and validation, and local lifecycle/delivery mechanisms. Reusable payload definitions come from `contract/`; the [node contract][doc:sdk.node] defines their public rules.

**`ei/`:** The Python cognition and execution-bookkeeping component. `ei/node/` contains concrete nodes, `ei/lib/node/` supplies their SDK, and `ei/core/` contains reusable Cognition, Mission, Bridge and lifecycle services. Node-specific behavior stays with its node; shared algorithms and owner services belong in [Context, inference and mission execution][doc:design.ei].

**[`eos/`][doc:eos].** The Rust hardware and execution component, including device adapters and Dispatcher admission for actuator commands. `eos/node/` contains concrete nodes, `eos/lib/node/` supplies the EOS SDK facade, and `eos/core/` owns reusable runtime, validation and resource services; see [Hardware resources and command admission][doc:design.eos].

**`ui/`:** The React browser workbench and Ink terminal interface, together with their shared client services. These clients inspect and operate deployments through server APIs; deployment and actuator admission remain with their owners. See [Workbench design][doc:design.isos.ui.webui].

**`contract/`:** Shared machine-readable interfaces: payload schemas, protocols, native headers, conformance fixtures and generated bindings. Repository-owned reusable public datatypes are defined here and exposed through SDKs; external packages supply their own namespaced descriptors through the same registry. Types private to one node or Core module stay beside their owner. The [contract source map][doc:contracts] identifies authored sources and generated consumers.

**`config/`:** Shipped configuration defaults and graph templates, including the demo graph and its UI composition. Use these as the supported starting points for configuration; the [first-use guide][doc:isos.first-use] explains how configuration reaches a deployment.

**`examples/`:** Focused examples for graph composition and node/package authoring. Each example explains its setup and supported scope, and links to the interfaces it demonstrates; see [Examples][doc:examples].

**`scripts/`, `tests/`:** Repository-wide generators, formatting/check tools and cross-component tests or fixtures. Component-specific tests also live beside their owning Rust crates or Python package. Use the [development checks][doc:contributing.verify-the-changed-boundary] to choose validation for the boundary you change.

**`docs/`, `docs_cn/`:** English documentation and its Chinese mirror. API pages define public contracts, node specs document built-ins, Core specs explain implementation, and start guides cover operation; the [documentation ownership rules][doc:contributing.documentation-ownership] explain where to make a change.

**`docs/assets/`:** Images and other assets shared by documentation pages. Both languages reference these resources; preserve their paths when reorganizing prose.

**`data/`:** Ignored local working data such as runtime state, user content, caches and verification logs. It holds machine/run-specific output rather than checked-in source; development evidence is saved under `data/test/<run-id>/`.

<!-- doc-navigation:start -->
<details>
<summary>Folder: docs</summary>

Browse documents and subfolders here.

- [Repository](../README.md)
- Documents in this folder:
  - [API](api.md)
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
[doc:contracts]: <api/type/descriptors.md#doc-contract-sources>
[doc:contributing]: <contributing.md>
[doc:contributing.documentation-ownership]: <contributing.md#doc-contributing-documentation-ownership>
[doc:contributing.verify-the-changed-boundary]: <contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design]: <specs.md>
[doc:design.core]: <specs.md#doc-specs-core>
[doc:design.ei]: <specs/core/ei.md>
[doc:design.eos]: <specs/core/eos.md>
[doc:design.isos]: <specs/core/isos.md>
[doc:design.isos.ui.webui]: <specs/core/isos/workbench.md>
[doc:docs:zh]: <../docs_cn/README_cn.md>
[doc:eos]: <../eos/README.md>
[doc:examples]: <../examples/README.md>
[doc:interfaces]: <api.md>
[doc:interfaces.servers]: <api.md#doc-api-servers>
[doc:isos.commands]: <start.md#doc-start-cli>
[doc:isos.first-use]: <start.md>
[doc:nodes]: <specs.md#doc-specs-nodes>
[doc:packages]: <start/cli/packages.md>
[doc:project]: <../README.md>
[doc:release]: <release.md>
[doc:sdk.isos]: <specs/core/isos/node-sdk.md>
[doc:sdk.node]: <api.md#doc-api-nodes>
[doc:sdk.node.namespaces]: <api/node/declaration.md#doc-sdk-node-namespaces>
[doc:sdk.package]: <api.md#doc-api-packages>
[doc:start.gui]: <start.md#doc-start-gui>
[doc:start.tui]: <start.md#doc-start-tui>
[doc:system.overview]: <architecture.md>
[doc:types]: <api.md#doc-api-datatypes>
[doc:versions.current-version-identities]: <../README.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
