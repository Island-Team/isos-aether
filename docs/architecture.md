<a id="system-boundaries-and-execution-path"></a><a id="shared-runtime-infrastructure"></a><a id="reading-current-implementation-and-targets"></a>

# System architecture

IsOS uses a saved graph to coordinate deployment, cognition, and guarded hardware execution.

<a id="system-responsibilities"></a>

The manager prepares and supervises a run. EI and EOS each own their runtime and direct workers. EOS supplies observations to EI and admits command requests before they reach devices.

**IsOS manager.** The [deployment manager][doc:design.isos] owns saved graphs, verified packages, Apply, deployment identity, and the local operator API.

**EI.** The [cognition and execution owner][doc:design.ei] admits observations and manages context, Mission work, and execution records.

**EOS.** The [hardware owner][doc:design.eos] manages devices, health, and observation resources. Its Dispatcher admits actuator commands.

[中文][doc:system.overview:zh]

## Deployment and data flow

CLI commands and owner contracts use IsOS for the manager. The platform bundle also includes EI, EOS, and the clients.

Graphs can run without package dependencies. A graph that uses an external contribution selects its independently installed release, and IsOS binds that release to its declared owner during deployment.

**Shared foundation:** `isos-foundation` provides common time, diagnostics, bounded I/O and CPU transport mechanisms for IsOS, EI and EOS. It is a library loaded by each owner, not another owner or a central service required for local logging. The [foundation contract][doc:sdk.foundation] defines the Rust/Python boundary. Owner admission, resource budgets, lifecycle policy and Stop proof stay with their owners. `isos-infra` is reserved for ML infrastructure; that reservation does not advertise an implemented ML provider.

The diagram shows the supported owner paths, including EOS admission before actuation.

```mermaid
flowchart LR
  Operator[Operator: Web / TUI / CLI] --> IsOS[IsOS: saved graph and admitted run]
  IsOS -->|Read-only applied projection| EI[EI: context and execution bookkeeping]
  IsOS -->|Read-only applied projection| EOS[EOS: resources and Dispatcher]
  EOS -->|Observations and receipts| EI
  EI -->|Command requests| EOS
  EOS -->|Dispatcher admission| Hardware[Hardware or simulator]
  Hardware -->|Samples| EOS
  IsOS -->|Selected service lifecycle| Services[Verified package services]
```

Guided and advanced workflows share the owner interfaces. The Web package editor and CLI can validate the same configuration through IsOS. The workbench can guide an operator through graph admission and startup, while an integrator can control each step with explicit revisions and inspect its result. Package authors can scaffold a supported node or write against the same SDK declarations and lifecycle contracts. [Package operations][doc:packages] · [Node authoring][doc:sdk.node] · [Server interfaces][doc:interfaces.servers]

**Lifecycle and authority:** IsOS publishes saved graphs and immutable applied projections. Each process supervises its direct workers; IsOS also supervises selected package services. Graphs select capabilities and connections, but owners admit each generation and supported route. A model answer, declaration or compatible payload grants no actuator route; Dispatcher retains final command authority.

**Current paths:** Managed owner execution, compatible local publication and selected cross-owner routes are available. See [simulator composition][doc:design.isos.robot] and [setup][doc:isos.first-use.vision-model-robot-graph]. Direct library calls and process-local composition do not qualify additional graph routes.

**Shared contracts:** Owners share contracts and selected transports, retaining separate state and authority. The [datatype guide][doc:types.descriptors] maps shared payloads to their sources. The [SDK][doc:sdk] and [servers][doc:interfaces.servers] define the interfaces and their versioning.

## Extension interfaces

**Current foundation.** Built-in catalogs and verified package releases share [node declarations][doc:sdk.node], [datatype descriptors][doc:types], and the [package contribution contract][doc:sdk.package]. Owners still use different implementation adapters, and some graph routes depend on specific built-in node IDs or contribution origins.

**Current boundary gaps.** The manager’s [node event route][doc:interfaces.server.isos.node-events] checks a concrete chain of demo node types. Contributed IsOS UI workers accept Workbench requests, and graph admission rejects edges to or from them. The EI owner rejects package route claims that would replace built-in delivery. These are current execution limits. The [shared datatype registry][doc:sdk.node.unified-datatype-registration] already applies one descriptor identity and collision contract.

<a id="doc-system-overview-unified-extensions"></a><a id="isos"></a><a id="whole-core-purpose-and-current-foundation"></a><a id="intended-system-structure"></a><a id="target-architecture-not-implemented"></a><a id="one-typed-plan-from-graph-to-execution"></a><a id="portability-and-the-open-package-economy"></a><a id="traceability-experiments-and-simulation-to-real-transfer"></a><a id="ui-priorities"></a><a id="cross-owner-contracts"></a><a id="doc-system-overview-isos"></a>

## IsOS

IsOS manages the deployment lifecycle and exposes its state to operator clients.

**Deployment:** validate selected graphs and package content, create applied generations, coordinate Run and Stop. Installation, graph admission and execution are separate operations.

**Clients:** edit drafts and render owner projections; the manager owns saved bytes, revision checks and run identity.

**Evidence:** status, logs and samples have distinct meanings; none replaces an owner’s terminal command or Stop result.

**Mechanisms:** [runtime][doc:design.isos.runtime], [package admission][doc:design.isos.pkg], [logging][doc:design.isos.logger], [node hosting][doc:design.isos.sdk], [UI][doc:design.isos.ui.webui]. **Operations:** [packages][doc:packages], [first use][doc:isos.first-use].

<a id="initialization-to-runtime-handoff"></a>

### Deployment handoff

**Partial.** Apply validates and publishes an immutable configuration. Run rechecks the recorded inputs and starts the selected owners and services. Check provides early diagnostics. The target adds build-bound inventory and unified setup through IsOS.

```mermaid
flowchart LR
  subgraph Init["Initialization"]
    B["Target build: generate artifacts and registry inventory"]
    C["Saved graph and deployment settings"]
    A["Apply: validate and generate immutable configuration"]
    B --> A
    C --> A
  end
  A --> P["Applied deployment"]
  P --> R["Run: recheck identity and launch owners and services"]
  R --> T["Runtime: existing EI and EOS execution paths"]
```

Build outputs a registry inventory bound to the product or package build, including node and datatype descriptors and capability declarations. Apply takes verified inventories, exact package selections, and saved settings, invokes owner validation, and generates immutable deployment configuration. Run rechecks the recorded revision and inputs, starts services and owners in dependency order, and waits for their readiness reports.

<a id="ei"></a><a id="whole-core-structure"></a><a id="implemented-execution-paths"></a><a id="algorithms-limits-and-failure-containment"></a><a id="target-architecture-and-delivery-order"></a><a id="doc-system-overview-ei"></a>

## EI

EI owns cognition and execution bookkeeping for admitted work.

**Domains:** Cognition owns models and model context; Mission owns scheduling, plans, memory and execution state; Bridge owns external I/O and observation admission. System composes lifecycle. Reusable domains depend on supported interfaces; nodes and System own concrete graph composition.

**Current execution:** EI admits source-attributed observations, builds bounded context and records outcomes. It connects to configured external EOS endpoints. Context/inference/translation and the qualified robot session can run; Mission orchestration and direct library composition retain separate availability boundaries. See [algorithms][doc:design.ei] and [graph availability][doc:nodes.ei].

<a id="eos"></a><a id="whole-core-composition"></a><a id="implemented-foundation"></a><a id="future-focus"></a><a id="robot-control-graph"></a><a id="doc-system-overview-eos"></a>

## EOS

EOS owns device access, observation resources, and command admission.

**Runtime:** validate the selected instance, construct hardware/software nodes, manage bounded observations and admitted exchanges.

**Dispatcher:** check authority and hardware conditions before release, retain outcome identity and fence uncertain execution.

**Adapters and gateways:** provide device behavior and transport through the existing actuator admission path.

**References:** [runtime mechanisms][doc:design.eos], [built-in ports/settings][doc:nodes.eos], [hardware extension contract][doc:sdk.eos.hardware].

> **Tip:** If a graph does not run, use [first use][doc:isos.first-use] to check its selected packages and deployment. Confirm concrete node availability in the [EI][doc:nodes.ei] and [EOS][doc:nodes.eos] references; compatible ports alone do not establish a supported route.

<a id="doc-system-overview-time-trace"></a>

## Time-oriented deployment and data trace

| Reference | Scope and meaning |
| --- | --- |
| Deployment | A manager-issued timestamped ID identifies one deployment attempt. The deployment record binds it to the graph format version, exact graph digest and package pins. |
| Node | Registered node type and persistent instance index within the graph. Removing a node leaves other indices intact. A running node is identified by its deployment and node reference. |
| Port | Node, direction, exact datatype and a stable slot. Keep the declared name for operator lookup. |
| Edge | Ordered pair of output and input port references. The deployed graph defines its transport and delivery policy. |
| Publication | Deployment, output port, producer epoch and sequence. The edge identifies delivery to a particular input. Fan-out retains the publication reference. |

A publication records its source time and clock domain. A producer epoch distinguishes sequence resets. Compare source times only when their clock identities and epochs allow it. Use local monotonic time for scheduling, latency and deadlines, and UTC for operator lookup. At a traced processing boundary, record the input publications actually used to produce an output. A periodic output can have no input references, and a joined output can reference several inputs of different ages.

The deployment and node are the two allocated platform identities in this target. Ports, edges and publications are scoped references. Node-local bookkeeping remains local unless a published record needs to expose a relationship. Existing graph paths, owner fences and request and command contracts remain valid during migration. Dispatcher continues to own durable admission, retry and Stop decisions.

Current rollout uses timestamped manager deployment IDs, authored node paths and declared port names in validated edge references, and retained publication origins on EOS pool reads. Persistent numeric graph indices, cross-owner publication references, and lineage for transformed outputs remain target work.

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
[doc:design.ei]: <specs/core/ei.md>
[doc:design.eos]: <specs/core/eos.md>
[doc:design.isos]: <specs/core/isos.md>
[doc:design.isos.logger]: <specs/core/isos/logs.md>
[doc:design.isos.pkg]: <specs/core/isos/packages.md>
[doc:design.isos.robot]: <specs/core/isos/robot.md>
[doc:design.isos.runtime]: <specs/core/isos/deployment.md>
[doc:design.isos.sdk]: <specs/core/isos/node-host.md>
[doc:design.isos.ui.webui]: <specs/core/isos/workbench.md>
[doc:interfaces.server.isos.node-events]: <api/server/isos.md#doc-interfaces-server-isos-node-events>
[doc:interfaces.servers]: <api.md#doc-api-servers>
[doc:isos.first-use]: <start.md>
[doc:isos.first-use.vision-model-robot-graph]: <start/cli/mujoco.md#doc-isos-first-use-vision-model-robot-graph>
[doc:nodes.ei]: <specs.md#doc-specs-nodes-ei>
[doc:nodes.eos]: <specs.md#doc-specs-nodes-eos>
[doc:packages]: <start/cli/packages.md>
[doc:sdk]: <api/node/authoring.md>
[doc:sdk.eos.hardware]: <specs/core/eos/adapters.md>
[doc:sdk.foundation]: <api/node/foundation.md>
[doc:sdk.node]: <api.md#doc-api-nodes>
[doc:sdk.node.unified-datatype-registration]: <api/type/descriptors.md#doc-sdk-node-unified-datatype-registration>
[doc:sdk.package]: <api.md#doc-api-packages>
[doc:system.overview:zh]: <../docs_cn/architecture_cn.md>
[doc:types]: <api.md#doc-api-datatypes>
[doc:types.descriptors]: <api/type/descriptors.md>
<!-- doc-links:end -->
