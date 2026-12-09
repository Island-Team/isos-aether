<a id="ei-core"></a>

# Context, inference and mission execution

Embodied Intelligence (EI, the `ei` node namespace) turns observations and operator goals into context, plans, and requests for action. Cognition assembles context and runs inference, Mission schedules and tracks work, Bridge exchanges data with configured Embodied OS (EOS) endpoints, and System supervises the runtime. EOS admits actuator commands.

The [architecture][doc:system.overview.ei] defines system boundaries, [first use][doc:ei.first-use] owns operating procedures, and the [node catalog][doc:nodes.ei] owns concrete ports and settings.

- **[Context assembly and ordering][doc:design.ei.cognition.context]** Consumer-specific assembly, source attribution, budgets and ordering.
- **[Model clients and inference lifecycle][doc:design.ei.cognition.model]** Injected model clients and inference lifecycle.
- **[Mission scheduling][doc:design.ei.mission.missions]** Admission, priority, documents and lifecycle.
- **[Plan progression and execution][doc:design.ei.mission.decision]** Plans, execution progression and optional coordination.
- **[Memory consolidation and recall][doc:design.ei.mission.memory]** Durable records, consolidation, keyword and optional vector recall.
- **[External discovery and observation admission][doc:design.ei.runtime.bridge]** External discovery, evidence admission, operation reconciliation and projections.
- **[Mission runtime supervision and recovery][doc:design.ei.runtime.runtime]** Composition, supervision, readiness and recovery.
- **[Python node discovery and local routing][doc:design.ei.runtime.sdk]** Discovery, local routing, node construction and shutdown.
- **[EI node software development kit (SDK)][doc:sdk.ei.authoring]** Node declarations, payloads, settings, and compiled definitions.
- **[EI worker interfaces][doc:sdk.ei.worker]** Package workers, activation nodes, and direct stage calls.
- **[EI libraries][doc:sdk.ei.library]** Reusable services and direct-call node interfaces.

## Target demo fragment

**Planned first benchmark milestone (M1):** System 2 uses the general model to choose the next action. System 1 carries out the selected action through the existing bounded executor. Context owns the session and may change its semantic content internally. New arm/result bindings remain target work until implemented and admitted. The diagram uses four contract labels: hardware capability and availability (C1), model request and result (C2), arm, decision and feedback (C3), and command, receipt and Stop (C4).

```mermaid
flowchart TB
  Goal[Operator goal] --> Context[context.robot: one session]
  Snapshot[EOS C1 snapshot and selected image] --> Context
  Context -->|C2 request and bound image| Model[model.llama: System 2 reasoning]
  Context -->|C3 arm| Bridge[bridge.command.dispatch: validate decision]
  Context -->|Current snapshot| Bridge
  Model -->|C3 decision text| Bridge
  Model -->|C2 result and terminal status| Context
  Bridge -->|C3 feedback| Context
  Context -->|Qualified target| Execute[Existing bounded executor: System 1]
  Execute -->|C4 internal step| Bridge
  Bridge -->|C4 robot_command| EOS[EOS ingress and Dispatcher]
  EOS -->|C4 actual receipt| Context
  EOS -->|C4 same actual receipt| Bridge
```

The executor is a context-owned implementation helper, not an additional graph node. Direct-command mode skips that helper. The bridge accepts internal steps only from the declared context path; model text cannot impersonate it. Return edges use the admitted stateful context boundary.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Core modules][doc:design.core]

**Read next:**

- [EI node authoring and discovery][doc:sdk.ei.authoring]
- [EI library interfaces][doc:sdk.ei.library]
- [EI worker and hosting interfaces][doc:sdk.ei.worker]
- [Context and prompt assembly][doc:design.ei.cognition.context]
- [Model clients and inference lifecycle][doc:design.ei.cognition.model]
- [Decision: from Mission meaning to primitive execution][doc:design.ei.mission.decision]
- [Memory and recall][doc:design.ei.mission.memory]
- [Mission scheduling and lifecycle][doc:design.ei.mission.missions]
- [External discovery and observation admission][doc:design.ei.runtime.bridge]
- [Mission runtime supervision and recovery][doc:design.ei.runtime.runtime]
- [Python node discovery and local routing][doc:design.ei.runtime.sdk]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/core</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Hardware resources and command admission](eos.md)
  - [Graph deployment and process supervision](isos.md)
- Subfolders:
  - [ei/](ei/)
  - [eos/](eos/)
  - [isos/](isos/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.core]: <../core.md>
[doc:design.ei.cognition.context]: <ei/context.md>
[doc:design.ei.cognition.model]: <ei/inference.md>
[doc:design.ei.mission.decision]: <ei/decision.md>
[doc:design.ei.mission.memory]: <ei/memory.md>
[doc:design.ei.mission.missions]: <ei/mission-queue.md>
[doc:design.ei.runtime.bridge]: <ei/bridge.md>
[doc:design.ei.runtime.runtime]: <ei/supervision.md>
[doc:design.ei.runtime.sdk]: <ei/node-host.md>
[doc:ei.first-use]: <../../start/cli/ei.md>
[doc:nodes.ei]: <../node/ei.md>
[doc:project]: <../../../README.md>
[doc:sdk.ei.authoring]: <ei/node-sdk.md>
[doc:sdk.ei.library]: <ei/library.md>
[doc:sdk.ei.worker]: <ei/worker.md>
[doc:system.overview.ei]: <../../architecture.md#doc-system-overview-ei>
<!-- doc-links:end -->
