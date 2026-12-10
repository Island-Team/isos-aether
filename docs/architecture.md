<a id="system-boundaries-and-execution-path"></a><a id="shared-runtime-infrastructure"></a><a id="reading-current-implementation-and-targets"></a>

# System architecture

The IsOS platform coordinates deployment, cognition, and hardware execution through a saved graph. The Island OS (IsOS) manager prepares and supervises a deployment. Embodied Intelligence (EI) proposes actions from goals and observations. Embodied OS (EOS) observes devices and admits actuator commands.

<a id="system-responsibilities"></a>

[中文][doc:system.overview:zh]

## Deployment and data flow

An operator selects a graph through the CLI, TUI, or Workbench. The IsOS manager verifies packages, applies the saved revision, and prepares read-only configuration for EI and EOS. During a run, EOS supplies observations and receipts to EI. EI sends command requests to EOS, where Dispatcher admission controls what reaches the device.

```mermaid
flowchart TD
    Operator["Operator"] --> Manager["IsOS manager"]
    Manager -->|Applied configuration| EI["EI"]
    Manager -->|Applied configuration| EOS["EOS"]
    EOS -->|Observations and receipts| EI
    EI -->|Command requests| EOS
    EOS -->|Dispatcher admission| Device["Device or simulator"]
    Device -->|Samples| EOS
```

The manager coordinates Run and Stop. Each core supervises its direct workers, and the IsOS manager also supervises package services bound by selected EOS hardware nodes. Clients can read supported EOS image and status outputs for monitoring.

<a id="extension-interfaces"></a><a id="doc-system-overview-unified-extensions"></a>

## Graph and shared interfaces

**Nodes and node types**. A type declares its execution core, ports, settings, and implementation. A graph node is an instance of that type with its own path and configuration.

**Ports and datatypes**. Input and output ports reference versioned datatypes that define payload shape and meaning. A graph edge connects a source output to a receiving input. Owners admit the wiring against the delivery contract and supported route.

**Packages**. External packages supply additional node types, datatypes, or implementations as exact releases. Verified contributions join built-ins in the selected catalog. A graph selects a built-in by type ID. For an external type, it also supplies a package pin that IsOS resolves to an exact verified release.

The [API overview][doc:interfaces] defines the public node, port, datatype, and package contracts.

<a id="isos"></a><a id="whole-core-purpose-and-current-foundation"></a><a id="intended-system-structure"></a><a id="target-architecture-not-implemented"></a><a id="one-typed-plan-from-graph-to-execution"></a><a id="portability-and-the-open-package-economy"></a><a id="traceability-experiments-and-simulation-to-real-transfer"></a><a id="ui-priorities"></a><a id="cross-owner-contracts"></a><a id="doc-system-overview-isos"></a>

## IsOS

The IsOS manager owns saved graphs, package verification, and deployment identity. Its graph nodes live in the **UI layer**, which receives operator input and displays deployment state. The manager’s application, domain, and runtime modules handle client requests, graph and package admission, and process supervision. [IsOS design specs][doc:design.isos]

<a id="initialization-to-runtime-handoff"></a><a id="deployment-handoff"></a>

Apply binds the saved graph to verified inputs and generates owner configuration. Run rechecks that binding before starting the selected components. [Deployment design][doc:design.isos.runtime]

<a id="ei"></a><a id="whole-core-structure"></a><a id="implemented-execution-paths"></a><a id="algorithms-limits-and-failure-containment"></a><a id="target-architecture-and-delivery-order"></a><a id="doc-system-overview-ei"></a>

## EI

EI owns cognition and execution bookkeeping. **Bridge** admits observations and handles external exchange. **Cognition** assembles context and calls models. **Mission** owns tasks, plans, memory, and execution state. **System** composes and supervises the runtime that supports these layers. [EI design specs][doc:design.ei]

<a id="eos"></a><a id="whole-core-composition"></a><a id="implemented-foundation"></a><a id="future-focus"></a><a id="robot-control-graph"></a><a id="doc-system-overview-eos"></a>

## EOS

EOS owns device access, observation resources, and actuator admission. **Hardware** connects devices or simulators, **Pool** retains typed samples, and **Interface** exposes observations and request entrypoints. **Inference** processes supported sensor inputs, **Skill** prepares control targets, and **Dispatcher** decides which actuator commands may be released. [EOS design specs][doc:design.eos]

<a id="doc-system-overview-time-trace"></a><a id="time-oriented-deployment-and-data-trace"></a>

The [runtime design specs][doc:design.core] explain how the cores implement these boundaries, including [deployment and data trace][doc:system.overview.time-trace].

<!-- doc-navigation:start -->
<details>
<summary>Folder: docs</summary>

Browse documents and subfolders here.

- [Repository](../README.md)
- Documents in this folder:
  - [Documentation map](README.md)
  - [API](api.md)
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
[doc:design.core]: <specs.md#doc-specs-core>
[doc:design.ei]: <specs/core/ei.md>
[doc:design.eos]: <specs/core/eos.md>
[doc:design.isos]: <specs/core/isos.md>
[doc:design.isos.runtime]: <specs/core/isos/deployment.md>
[doc:interfaces]: <api.md>
[doc:system.overview.time-trace]: <specs/core/isos/deployment.md#doc-system-overview-time-trace>
[doc:system.overview:zh]: <../docs_cn/architecture_cn.md>
<!-- doc-links:end -->
