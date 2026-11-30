<a id="system-boundaries-and-execution-path"></a><a id="shared-runtime-infrastructure"></a><a id="reading-current-implementation-and-targets"></a>

# System architecture

Continue from the [repository introduction][doc:project]. For setup use [first use][doc:isos.first-use]; for extension contracts use the [SDK][doc:sdk].

[Documentation][doc:docs] · [中文][doc:system.overview:zh]

**Names:** CLI commands and owner contracts use IsOS for the manager; the project introduction defines the platform name.

## System responsibilities

| Owner | Responsibility | Detailed implementation |
| --- | --- | --- |
| IsOS manager | Saved graphs, verified packages, Apply, deployment identity and local operator API | [IsOS Core][doc:design.isos] |
| EI | Cognition, Mission workflow, observation admission and execution bookkeeping | [EI Core][doc:design.ei] |
| EOS | Hardware, observation resources, health and final actuator admission | [EOS Core][doc:design.eos] |

**Shared foundation:** `isos-foundation` provides common time, diagnostics, bounded I/O and CPU transport mechanisms for IsOS, EI and EOS. It is a library loaded by each owner, not another owner or a central service required for local logging. The [foundation contract][doc:sdk.foundation] defines the Rust/Python boundary. Owner admission, resource budgets, lifecycle policy and Stop proof stay with their owners. `isos-infra` is reserved for ML infrastructure; that reservation does not advertise an implemented ML provider.

```mermaid
flowchart LR
  Operator[Operator: Web / TUI / CLI] --> IsOS[IsOS: saved graph and admitted run]
  IsOS -->|Read-only applied projection| EI[EI: context and execution bookkeeping]
  IsOS -->|Read-only applied projection| EOS[EOS: resources and Dispatcher]
  EOS -->|Observations and receipts| EI
  EI -->|Admitted commands| EOS
  EOS -->|Dispatcher admission| Hardware[Hardware or simulator]
  Hardware -->|Samples| EOS
  IsOS -->|Selected service lifecycle| Services[Verified package services]
```

**Lifecycle and authority:** IsOS publishes saved graphs and immutable applied projections. Each process supervises its direct workers; IsOS also supervises selected package services. Graphs select capabilities and connections, but owners admit each generation and supported route. A model answer, declaration or compatible payload grants no actuator route; Dispatcher retains final command authority.

**Current paths:** Managed owner execution, compatible local publication and selected cross-owner routes are available. See [simulator composition][doc:design.isos.robot] and [setup][doc:isos.first-use.vision-model-robot-graph]. Direct library calls and process-local composition do not qualify additional graph routes.

**Shared contracts:** Owners share contracts and selected transports, retaining separate state and authority. [Schemas/generators][doc:contracts], [SDK][doc:sdk], [servers][doc:interfaces.servers] and [types][doc:types] define interfaces, names and independent versions; source folders do not.

<a id="isos"></a><a id="whole-core-purpose-and-current-foundation"></a><a id="intended-system-structure"></a><a id="target-architecture-not-implemented"></a><a id="one-typed-plan-from-graph-to-execution"></a><a id="portability-and-the-open-package-economy"></a><a id="traceability-experiments-and-simulation-to-real-transfer"></a><a id="ui-priorities"></a><a id="cross-owner-contracts"></a><a id="doc-system-overview-isos"></a>

## IsOS

**Deployment:** validate selected graphs and package content, create applied generations, coordinate Run and Stop. Installation, graph admission and execution are separate operations.

**Clients:** edit drafts and render owner projections; the manager owns saved bytes, revision checks and run identity.

**Evidence:** status, logs and samples have distinct meanings; none replaces an owner’s terminal command or Stop result.

**Mechanisms:** [runtime][doc:design.isos.runtime], [package admission][doc:design.isos.pkg], [logging][doc:design.isos.logger], [node hosting][doc:design.isos.sdk], [UI][doc:design.isos.ui.webui]. **Operations:** [packages][doc:packages], [first use][doc:isos.first-use].

<a id="ei"></a><a id="whole-core-structure"></a><a id="implemented-execution-paths"></a><a id="algorithms-limits-and-failure-containment"></a><a id="target-architecture-and-delivery-order"></a><a id="doc-system-overview-ei"></a>

## EI

**Domains:** Cognition owns models and model context; Mission owns scheduling, plans, memory and execution state; Bridge owns external I/O and observation admission. System composes lifecycle. Reusable domains depend on supported interfaces; nodes and System own concrete graph composition.

**Current execution:** EI admits source-attributed observations, builds bounded context and records outcomes. It connects to configured external EOS endpoints. Context/inference/translation and the qualified robot session can run; Mission orchestration and direct library composition retain separate availability boundaries. See [algorithms][doc:design.ei] and [graph availability][doc:nodes.ei].

<a id="eos"></a><a id="whole-core-composition"></a><a id="implemented-foundation"></a><a id="future-focus"></a><a id="robot-control-graph"></a><a id="doc-system-overview-eos"></a>

## EOS

**Runtime:** validate the selected instance, construct hardware/software nodes, manage bounded observations and admitted exchanges.

**Dispatcher:** check authority and hardware conditions before release, retain outcome identity and fence uncertain execution.

**Adapters and gateways:** provide device behavior and transport through the existing actuator admission path.

**References:** [runtime mechanisms][doc:design.eos], [built-in ports/settings][doc:nodes.eos], [hardware extension contract][doc:sdk.eos.hardware].

> **Tip:** If a graph does not run, use [first use][doc:isos.first-use] to check its selected packages and deployment. Confirm concrete node availability in the [EI][doc:nodes.ei] and [EOS][doc:nodes.eos] references; compatible ports alone do not establish a supported route.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: docs</summary>

Browse documents and subfolders here.

- [Repository](../README.md)
- Documents in this folder:
  - [Documentation map](README.md)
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
[doc:design.ei]: <core/ei/README.md>
[doc:design.eos]: <core/eos/README.md>
[doc:design.isos]: <core/isos/README.md>
[doc:design.isos.logger]: <core/isos/logger.md>
[doc:design.isos.pkg]: <core/isos/pkg.md>
[doc:design.isos.robot]: <core/isos/robot.md>
[doc:design.isos.runtime]: <core/isos/runtime.md>
[doc:design.isos.sdk]: <core/isos/sdk.md>
[doc:design.isos.ui.webui]: <core/isos/ui/webui.md>
[doc:docs]: <README.md>
[doc:interfaces.servers]: <api/server.md>
[doc:isos.first-use]: <start/isos.md>
[doc:isos.first-use.vision-model-robot-graph]: <start/isos.md#doc-isos-first-use-vision-model-robot-graph>
[doc:nodes.ei]: <node/ei/README.md>
[doc:nodes.eos]: <node/eos/README.md>
[doc:packages]: <package.md>
[doc:project]: <../README.md>
[doc:sdk]: <api/sdk.md>
[doc:sdk.eos.hardware]: <api/sdk/eos/hardware.md>
[doc:sdk.foundation]: <api/sdk/foundation.md>
[doc:system.overview:zh]: <../docs_cn/architecture_cn.md>
[doc:types]: <api/type.md>
<!-- doc-links:end -->
