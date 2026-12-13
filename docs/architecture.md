<a id="system-boundaries-and-execution-path"></a><a id="shared-runtime-infrastructure"></a><a id="reading-current-implementation-and-targets"></a>

# System architecture

[中文][doc:system.overview:zh] | [IsOS][doc:project] > System architecture

One saved graph connects both phases of the [deployment lifecycle][doc:project.deployment-lifecycle]. During initialization, Build supplies the executable inputs, Apply binds the graph revision to configuration, and Launch starts the selected owners and services. Readiness hands the deployment over to runtime. Then Embodied Intelligence (EI) proposes actions from goals and observations, Embodied OS (EOS) observes devices and admits actuator commands, and the IsOS manager supervises the run.

<a id="system-responsibilities"></a><a id="deployment-and-data-flow"></a>

## Initialization

The output of each initialization step is the input to the next. Build supplies artifacts, Apply prepares owner configuration against the saved graph, and Launch uses that configuration to establish a ready deployment.

```mermaid
flowchart LR
    Source["IsOS and package source"] --> Build["Build artifacts"]
    Release["Verified release"] --> Artifacts["Available artifacts"]
    Build --> Artifacts
    Artifacts --> Apply["Apply saved graph"]
    Graph["Saved graph revision"] --> Apply
    Apply --> Launch["Launch owners and services"]
    Launch --> Ready["Ready deployment"]
```

<a id="builder-applier-and-launcher"></a><a id="doc-system-overview-builder"></a>

**Build (Builder).** Prepare the IsOS programs, UI, and runtime dependencies from source, or use a verified release bundle. For an external package, the Builder reads `isos-package.toml` and produces the release manifest and archive for verification. [Package build and registration][doc:design.isos.pkg.build-registration]

<a id="doc-system-overview-applier"></a>

**Apply (Applier).** After Check, the IsOS manager resolves the exact saved graph revision against verified packages, configuration, and owner capabilities. Apply records the admitted deployment and prepares read-only owner inputs. [Graph admission][doc:interfaces.server.isos]

<a id="doc-system-overview-launcher"></a>

**Launch (Launcher).** The manager rechecks the applied binding and revision, starts the selected owners and managed services, and waits for readiness before admitting the run. Workbench labels this action **Run**. Each owner admits its routes and supervises its direct workers. [Runtime configuration and startup][doc:design.isos.runtime.config-layout]

## Runtime

```mermaid
flowchart LR
    Client["Operator client"] -->|Inspect and Stop| Manager["IsOS manager"]
    Manager -->|Supervision| EI["EI"]
    Manager -->|Supervision| EOS["EOS"]
    Device["Device or simulator"] -->|Samples| EOS
    EOS -->|Observations and receipts| EI
    EI -->|Command requests| EOS
    EOS -->|Dispatcher admission| Device
```

Once the deployment is ready, EOS supplies observations and receipts to EI. EI sends command requests to EOS, where Dispatcher admission controls what reaches the device or simulator. Clients can read supported EOS image and status outputs for monitoring.

Each core supervises its direct workers. The IsOS manager supervises the selected owners and the package services bound by selected EOS hardware nodes, tracks run identity, and coordinates Stop.

<a id="extension-interfaces"></a><a id="doc-system-overview-unified-extensions"></a>

## Graph and shared interfaces

The graph describes what runs and how data moves between instances. The selected catalog supplies the declarations used to interpret it.

**Nodes and node types.** A type declares its execution core, ports, settings, and implementation. A graph node is an instance of that type with its own path and configuration.

**Ports and datatypes.** Input and output ports reference versioned datatypes that define payload shape and meaning. A graph edge connects a source output to a receiving input. Owners admit the wiring against the delivery contract and supported route.

**Packages.** External packages supply additional node types, datatypes, or implementations as exact releases. Verified contributions join built-ins in the selected catalog. A graph selects a built-in by type ID. For an external type, it also supplies a package pin that IsOS resolves to an exact verified release.

The [API overview][doc:interfaces] defines the public node, port, datatype, and package contracts.

<a id="doc-system-overview-package-execution"></a>

### Package registration and execution

**Implemented.** A source-built IsOS manager and the manager in a compatible installed bundle use the same `isos pkg` workflow. `pkg add-path` authorizes a package checkout build and verifies its resulting archive. `pkg install` acquires a release or accepts a supplied manifest and archive. Both feed the verified store, where receipts preserve package identity and origin. A graph selects an exact store slot. Check and Apply resolve the selected declarations and owner capabilities. Run rechecks the applied binding before the owner loads or starts an implementation. See [build, registration, and host selection][doc:design.isos.pkg.build-registration] for the resolution and handoff.

A package can contribute several implementation types under one release manifest. Its declared owner and versioned interface determine how each contribution runs.

| Owner | Implemented package interface | Where it runs |
| --- | --- | --- |
| [EI](#doc-system-overview-ei) | Linux C ABI (`isos_node_v1`) or external stage worker (`ei.owner.stage.v1`) | EI loads a verified library in its owner process, or launches an executable or Python stage as a child with synchronous Unix-socket calls. |
| [EOS](#doc-system-overview-eos) | Linux native plugin or owner-managed process | The EOS runtime calls a verified C ABI library for software, hardware or media on its admitted route. The EOS owner starts supported package processes with their declared lifecycle adapters. |
| EOS hardware backed by a package service | Verified native adapter plus a declared `runtime_services` entry | IsOS supervises the service process. EOS uses the private endpoint through the selected adapter and retains Dispatcher and device Stop authority. |

IsOS and EOS use the shared Rust node SDK. EI passes datatype registration through the shared Rust validator and hosts Python nodes in its own runtime. Foundation provides shared primitives. See [registration and runtime hosting][doc:design.isos.pkg.shared-registration].

**Planned.** Extend source and installed-release qualification to every supported package execution interface. The release gate already replays the packaged EI worker, while package Check has additional owner replay lanes. Full parity requires each interface to have a reproducible candidate archive and a replay through the same package and graph commands in both product forms. Until that evidence exists, treat support by a runtime or source builder and qualification on a particular release bundle as separate claims.

<a id="isos"></a><a id="whole-core-purpose-and-current-foundation"></a><a id="intended-system-structure"></a><a id="target-architecture-not-implemented"></a><a id="one-typed-plan-from-graph-to-execution"></a><a id="portability-and-the-open-package-economy"></a><a id="traceability-experiments-and-simulation-to-real-transfer"></a><a id="ui-priorities"></a><a id="cross-owner-contracts"></a><a id="doc-system-overview-isos"></a>

## IsOS

The IsOS manager is the configuration hub for the whole deployment. It presents the shared node catalog, owns saved graphs and deployment identity, and combines verified packages and graph settings into the inputs each core runs. Its **UI layer** receives operator input and displays deployment state. [IsOS design specs][doc:design.isos]

<a id="initialization-to-runtime-handoff"></a><a id="deployment-handoff"></a>

Apply binds the saved graph to verified inputs and generates owner configuration. Run rechecks that binding before starting the selected components. [Configuration file layout][doc:design.isos.runtime.config-layout]

<a id="ei"></a><a id="whole-core-structure"></a><a id="implemented-execution-paths"></a><a id="algorithms-limits-and-failure-containment"></a><a id="target-architecture-and-delivery-order"></a><a id="doc-system-overview-ei"></a>

## EI

EI focuses on a common harness for decision systems and a framework for model inference. The harness connects **Bridge** observation and external I/O, **Cognition** context and model calls, and **Mission** tasks, plans, memory, and execution state. **System** composes and supervises these layers. [EI design specs][doc:design.ei]

**Inference framework target.** Within EI’s inference graph, a node represents model weights and the computation that uses them. An edge carries tensors between those nodes. This graph sits inside EI’s inference implementation. The deployment graph declares the inference capability and its public ports. The target uses Rust for shared infrastructure across the decision harness and inference framework, with reusable model execution in `crates/island-infra/`. Today, the implemented inference node calls an external HTTP model service that owns the weights. [Current inference runtime][doc:design.ei.cognition.model]

<a id="eos"></a><a id="whole-core-composition"></a><a id="implemented-foundation"></a><a id="future-focus"></a><a id="robot-control-graph"></a><a id="doc-system-overview-eos"></a>

## EOS

EOS owns hardware drivers, safety, and low-level reflexes where a deployment uses them. **Hardware** connects devices or simulators, **Pool** retains typed samples, and **Interface** exposes the gateway’s defined observation and request routes. Gateway routing and admission are implemented in EOS code. **Inference** processes supported sensor inputs, **Skill** prepares bounded control targets, and **Dispatcher** decides which actuator commands may be released. [EOS design specs][doc:design.eos]

<a id="doc-system-overview-time-trace"></a><a id="time-oriented-deployment-and-data-trace"></a>

The [runtime design specs](#doc-specs-core) explain how the cores implement these boundaries, including [deployment and data trace][doc:system.overview.time-trace].

<a id="doc-documentation-map"></a><a id="documentation"></a>

## Documentation map

The [repository README][doc:project] introduces IsOS and leads to the first deployment. Use this map to find the guide that owns your task, from installing a release and running a graph to implementing an interface or verifying a change.

<a id="read-by-task"></a><a id="documentation-tree"></a>

The major branches below follow the reader’s path from the repository introduction to operating instructions, contracts, and implementation details.

- **[First use][doc:isos.first-use].** Install, configure, run, and stop a deployment.
- **[API][doc:interfaces].** Read the public contracts.
- **[Runtime specifications](#doc-runtime-specifications).** Look up implementation details by owner.
- **Project development.** Find change and verification steps in [contributing][doc:contributing]. The [examples][doc:examples] show composition and authoring.
- **Delivery.** The root `roadmap.md` tracks milestones and acceptance criteria. The [release guide][doc:release] covers publication and the changelog records versions and completed changes.

**Ownership:** Architecture explains system design and implementation status. API guides define public interfaces. Node specs document built-ins, Core specs explain runtime mechanisms, and start guides give operating procedures. [Contributing][doc:contributing.documentation-ownership] defines editing and consolidation rules.

**Names:** Graph paths, node types, package identities, ports and source modules have different scopes. See the [naming contract][doc:sdk.node.namespaces].

### Repository layout

The Rust workspace lives in `crates/`. Crate names begin with `island-` for shared platform code, `isos-` for the manager and its interfaces and `eos-` for the hardware owner.

**`crates/isos-server/`.** Builds the `isos` command for the Rust deployment manager and local API server. It loads saved graphs, verifies selected packages, applies deployments and supervises owner processes. See [graph deployment and process supervision][doc:design.isos].

**CLI source.** `crates/isos-server/src/app/cli/package/` owns package arguments, authoring, acquisition, and configuration commands. The CLI and Web API use the same Core package and graph operations.

**`crates/isos-builtin-nodes/`.** IsOS built-in node declarations and their behavior, including UI input and monitoring. A node’s ports and settings belong with its declaration.

**`crates/isos-node-interface/`.** The IsOS Rust authoring SDK compiles typed node declarations. The IsOS server owns the selected node instances. See the [IsOS SDK][doc:sdk.isos].

**Shared Rust crates.** `crates/island-node-sdk/` supplies declarations, datatype registration, validation and local lifecycle and delivery for the IsOS and EOS SDKs. `crates/island-foundation/` supplies shared clock, identity, diagnostic and transport primitives. `crates/island-infra/` is reserved for ML infrastructure.

**`ei/`:** The Python cognition and execution-bookkeeping component. `ei/node/` contains concrete nodes, `ei/lib/node/` supplies their SDK, and `ei/core/` contains reusable Cognition, Mission, Bridge and lifecycle services. Node-specific behavior stays with its node; shared algorithms and owner services belong in Context, inference and mission execution.

**EOS.** `crates/eos-builtin-nodes/` contains concrete nodes, `crates/eos-node-interface/` supplies the EOS SDK, and `crates/eos-profile/` verifies graphs and selected packages. `crates/eos-owner/` owns supervision, runtime mechanisms and Dispatcher admission. `crates/eos-runtime/` provides the installed runtime entrypoints. See the [EOS source map][doc:eos] for the remaining crates.

**`ui/`.** The `isos-ui` package contains the React browser workbench, the Ink terminal interface and their shared client services. These clients inspect and operate deployments through server APIs; deployment and actuator admission remain with their owners. See [Workbench design][doc:design.isos.ui.webui].

**`contract/`:** Shared machine-readable interfaces: payload schemas, protocols, native headers, conformance fixtures and generated bindings. Repository-owned reusable public datatypes are defined here and exposed through SDKs; external packages supply their own namespaced descriptors through the same registry. Types private to one node or Core module stay beside their owner. The [contract source map][doc:contracts] identifies authored sources and generated consumers.

**`config/`:** Shipped configuration defaults and graph templates, including the demo graph and its UI composition. Use these as the supported starting points for configuration.

**`examples/`:** Focused examples for graph composition and node/package authoring. Each example explains its setup and supported scope and links to the interfaces it demonstrates.

**`scripts/`, `tests/`:** Repository-wide generators, formatting/check tools and cross-component tests or fixtures. Component-specific tests also live beside their owning Rust crates or Python package. Use the development checks to choose validation for the boundary you change.

**`docs/`, `docs_cn/`:** English documentation and its Chinese mirror. API pages define public contracts, node specs document built-ins, Core specs explain implementation, and start guides cover operation.

**`docs/assets/`:** Images and other assets shared by documentation pages. Both languages reference these resources; preserve their paths when reorganizing prose.

**`data/`:** Ignored local working data such as runtime state, user content, caches and verification logs. It holds machine/run-specific output rather than checked-in source; development evidence is saved under `data/test/<run-id>/`.

<a id="doc-runtime-specifications"></a><a id="core-runtime-mechanisms"></a>

## Runtime specifications

The runtime specifications trace a graph from deployment preparation through cognition, device execution, and Stop. Use the core guides to understand the mechanisms each owner runs, and the node guides to find behavior a graph can select.

<a id="specification-modules"></a>

Each core owns reusable runtime mechanisms. Its built-in nodes expose concrete behavior that a graph can select and connect.

**Core modules.** Use the [owner guides](#doc-specs-core) to trace deployment, cognition and task execution, or hardware and command admission through the runtime.

**Shared types and package nodes.** Follow package node setup from payload registration and package selection through native or worker startup.

**Built-in nodes.** Use the [node catalog](#doc-specs-nodes) to find shipped components by core, layer, and group. Each node reference covers ports, settings, availability, and Stop behavior.

<a id="doc-specs-core"></a><a id="core-modules"></a>

### Core modules

The first part of a node type ID is its core namespace, which identifies the execution owner. Each owner guide maps its runtime mechanisms and authoring interfaces to the module pages.

**Island OS (IsOS) manager.** The `isos` core verifies packages and turns saved graphs into supervised deployments.

**Embodied Intelligence (EI).** The `ei` core turns observations and operator goals into context, plans, and action requests.

**Embodied OS (EOS).** The `eos` core connects graphs to devices and simulators, retains observations, and admits actuator commands.

<a id="doc-specs-nodes"></a><a id="built-in-nodes"></a>

### Built-in nodes

A built-in node is a graph component supplied with IsOS. Choose a capability below, then check the node’s availability, inputs and outputs, settings and Stop behavior before connecting it. Each catalog names the component that hosts its nodes.

- [Workbench controls and monitors](#doc-specs-nodes-isos) cover operator activation, text goals, camera views and model results.
- [Cognition and task execution](#doc-specs-nodes-ei) cover context assembly, model inference, task selection and translating results into command proposals.
- [Hardware, observations and command dispatch](#doc-specs-nodes-eos) cover mock hardware, resource pools, sensor processing and actuator admission.

To place a node in a graph, read how a [saved instance selects its type and inputs][doc:sdk.node.saved-node-instance]. The shared payload reference defines the data carried by ports. Check the supported route in the node reference before you [validate and run the graph][doc:isos.first-use]. To contribute a new implementation, start with [package and node authoring][doc:sdk].

<a id="doc-specs-nodes-isos"></a><a id="workbench-controls-and-monitors"></a>

#### IsOS nodes

<a id="isos-built-in-nodes"></a>

The IsOS manager hosts the graph nodes that connect an operator’s workbench to a deployment. Choose a reference by what the operator needs to send or see.

<a id="node-layers"></a>

**[UI][doc:node.isos-ui].** [Operator inputs][doc:nodes.isos.ui.input] send activations and retain text goals. [Monitors and camera control][doc:nodes.isos.ui.monitor] display camera streams and model results and control a virtual camera.

Commands to physical actuators pass through [EOS Dispatcher admission][doc:nodes.eos.dispatcher].

<a id="doc-specs-nodes-ei"></a><a id="cognition-and-task-execution"></a>

#### EI nodes

<a id="ei-built-in-nodes"></a><a id="readme--bridge"></a><a id="readme--cognition"></a><a id="readme--mission"></a>

EI hosts the nodes that receive observations and goals, prepare model context, and process tasks. The feature references use the registered layer names Bridge, Cognition and Mission.

<a id="node-layers-1"></a>

**[Bridge][doc:nodes.ei.bridge].** Receives activations and arm status, monitors health, and forwards results. Its [translator][doc:nodes.ei.bridge.command] turns model results into command proposals. EOS Dispatcher admits actuator commands.

**[Cognition][doc:node.ei-cognition].** Assembles observations and goals in [context nodes][doc:nodes.ei.cognition.context]. [Model nodes][doc:nodes.ei.cognition.model] run inference and report provider availability, including the llama and OpenAI-compatible interfaces.

**[Mission][doc:nodes.ei.mission].** Selects pending work by priority and reports planner availability.

For calls made directly from code, use the [Cognition and Mission library interfaces][doc:sdk.ei.library]. When updating an older graph, check [node replacements and migration history][doc:versions]. Removed IDs have no aliases.

<a id="doc-specs-nodes-eos"></a><a id="hardware-observations-and-command-dispatch"></a>

#### EOS nodes

<a id="eos-built-in-nodes"></a>

EOS hosts the nodes that observe hardware and admit actuator commands. On the command path, an interface receives input, an optional skill prepares a target, and Dispatcher decides whether to pass a command to hardware.

<a id="node-layers-2"></a>

**[Interface][doc:nodes.eos.interface].** Receives commands and exports read-only camera and status data.

**[Skill][doc:nodes.eos.skill].** Prepares joint-position targets with the demo skill.

**[Dispatcher][doc:nodes.eos.dispatcher].** Checks actuator commands and dispatches admitted work through the parts and control nodes.

**[Hardware][doc:nodes.eos.hardware].** Observes the built-in mock arm and exposes its latest status.

**[Pool][doc:nodes.eos.pool].** Ingests samples and exports read-only resources.

**[Inference][doc:nodes.eos.inference].** Processes vision and audio requests with a configured provider.

**[EOS perception][doc:nodes.eos.perception].** Derive physical events from caller-supplied joint samples.

**[EOS device safety][doc:nodes.eos.safety].** Check measured joint state and delegate Stop to an injected service.

**[EOS evidence][doc:nodes.eos.evidence].** Record bounded run metadata in an owner-supplied local store.

**[EOS datasets][doc:nodes.eos.dataset].** Build manifests from authorized episode references.

For package-supplied cameras, bases, manipulators, grippers, torsos and gimbals, see [hardware adapter contributions][doc:sdk.eos.hardware].

Continue with [Contributors][doc:contributors].

<!-- doc-links:start -->
[doc:contracts]: <api/type/descriptors.md#doc-contract-sources>
[doc:contributing]: <contributing.md>
[doc:contributing.documentation-ownership]: <contributing.md#doc-contributing-documentation-ownership>
[doc:contributors]: <../CONTRIBUTORS.md>
[doc:design.ei]: <specs/core/ei.md>
[doc:design.ei.cognition.model]: <specs/core/ei/inference.md>
[doc:design.eos]: <specs/core/eos.md>
[doc:design.isos]: <specs/core/isos.md>
[doc:design.isos.pkg.build-registration]: <specs/core/isos/packages.md#doc-design-isos-pkg-build-registration>
[doc:design.isos.pkg.shared-registration]: <specs/core/isos/packages.md#doc-design-isos-pkg-shared-registration>
[doc:design.isos.runtime.config-layout]: <specs/core/isos/deployment.md#doc-design-isos-runtime-config-layout>
[doc:design.isos.ui.webui]: <specs/core/isos/workbench.md>
[doc:eos]: <../eos/README.md>
[doc:examples]: <../examples/README.md>
[doc:interfaces]: <api.md>
[doc:interfaces.server.isos]: <api/server/isos.md>
[doc:isos.first-use]: <start.md>
[doc:node.ei-cognition]: <specs/node/ei/cognition.md>
[doc:node.isos-ui]: <specs/node/isos/ui.md>
[doc:nodes.ei.bridge]: <specs/node/ei/bridge.md>
[doc:nodes.ei.bridge.command]: <specs/node/ei/bridge/command.md>
[doc:nodes.ei.cognition.context]: <specs/node/ei/cognition/context.md>
[doc:nodes.ei.cognition.model]: <specs/node/ei/cognition/model.md>
[doc:nodes.ei.mission]: <specs/node/ei/mission.md>
[doc:nodes.eos.dataset]: <specs/node/eos/dataset/export.md#doc-nodes-eos-dataset>
[doc:nodes.eos.dispatcher]: <specs/node/eos/dispatcher/parts.md#doc-nodes-eos-dispatcher>
[doc:nodes.eos.evidence]: <specs/node/eos/evidence/episode.md#doc-nodes-eos-evidence>
[doc:nodes.eos.hardware]: <specs/node/eos/hardware.md>
[doc:nodes.eos.inference]: <specs/node/eos/inference.md>
[doc:nodes.eos.interface]: <specs/node/eos/interface.md>
[doc:nodes.eos.perception]: <specs/node/eos/perception/physical.md#doc-nodes-eos-perception>
[doc:nodes.eos.pool]: <specs/node/eos/pool.md>
[doc:nodes.eos.safety]: <specs/node/eos/safety/device.md#doc-nodes-eos-safety>
[doc:nodes.eos.skill]: <specs/node/eos/skill/demo.md#doc-nodes-eos-skill>
[doc:nodes.isos.ui.input]: <specs/node/isos/ui/button.md>
[doc:nodes.isos.ui.monitor]: <specs/node/isos/ui/monitor.md>
[doc:project]: <../README.md>
[doc:project.deployment-lifecycle]: <../README.md#doc-project-deployment-lifecycle>
[doc:release]: <release.md>
[doc:sdk]: <api/node/authoring.md>
[doc:sdk.ei.library]: <specs/core/ei/library.md>
[doc:sdk.eos.hardware]: <specs/core/eos/adapters.md>
[doc:sdk.isos]: <specs/core/isos/node-sdk.md>
[doc:sdk.node.namespaces]: <api/node/declaration.md#doc-sdk-node-namespaces>
[doc:sdk.node.saved-node-instance]: <api/node/saved-instances.md#doc-sdk-node-saved-node-instance>
[doc:system.overview.time-trace]: <specs/core/isos/deployment.md#doc-system-overview-time-trace>
[doc:system.overview:zh]: <../docs_cn/architecture_cn.md>
[doc:versions]: <changelog.md>
<!-- doc-links:end -->
