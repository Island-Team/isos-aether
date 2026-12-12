<a id="ei-core"></a>

# Context, inference and mission execution

[中文][doc:design.ei:zh] | [System architecture][doc:system.overview] > Context, inference and mission execution

Embodied Intelligence (EI) turns admitted observations and operator goals into requests for action. Its Cognition layer assembles context and runs inference. Mission schedules and tracks work, Bridge exchanges data with configured Embodied OS (EOS) endpoints, and System supervises the runtime. EI uses the `ei` node namespace, and EOS admits its actuator requests.

The [architecture][doc:system.overview.ei] defines system boundaries, [first use][doc:ei.first-use] owns operating procedures, and the node catalog owns concrete ports and settings.

**Cognition.** The context and model modules prepare inputs and run inference.

- **[Context assembly and ordering][doc:design.ei.cognition.context].** Consumer-specific assembly, source attribution, budgets and ordering.
- **[Model clients and inference lifecycle][doc:design.ei.cognition.model].** Injected model clients and inference lifecycle.

**Mission.** Scheduling, decision and memory modules track work and its outcomes.

- **[Mission scheduling][doc:design.ei.mission.missions].** Admission, priority, documents and lifecycle.
- **[Plan progression and execution][doc:design.ei.mission.decision].** Plans, execution progression and optional coordination.
- **[Memory consolidation and recall][doc:design.ei.mission.memory].** Durable records, consolidation, keyword and optional vector recall.

**Bridge.** The external boundary serves discovery, observation and operation exchange.

- **[External discovery and observation admission][doc:design.ei.runtime.bridge].** External discovery, evidence admission, operation reconciliation and projections.

**System and SDK.** EI reads contributed declarations from the manager’s verified inventory. System selects an in-process C ABI adapter or a direct-child stage worker according to the declaration. The stage worker replies synchronously over its private socket. Asynchronous worker publication and task scheduling require a separate protocol extension.

- **[Mission runtime supervision and recovery][doc:design.ei.runtime.runtime].** Composition, supervision, readiness and recovery.
- **[Python node discovery and local routing][doc:design.ei.runtime.sdk].** Discovery, local routing, node construction and shutdown.
- **[EI node software development kit (SDK)][doc:sdk.ei.authoring].** Node declarations, payloads, settings, and compiled definitions.
- **[EI worker interfaces][doc:sdk.ei.worker].** Package workers, activation nodes, and direct stage calls.
- **[EI libraries][doc:sdk.ei.library].** Reusable services and direct-call node interfaces.

## Target demo fragment

```mermaid
flowchart TB
  Goal[Goal] --> Context[Context]
  Snapshot[EOS snapshot] --> Context
  Context -->|C2 request and bound image| Model[Model]
  Context -->|C3 arm| Bridge[Command bridge]
  Context -->|Current snapshot| Bridge
  Model -->|C3 decision text| Bridge
  Model -->|C2 result and terminal status| Context
  Bridge -->|C3 feedback| Context
  Context -->|Qualified target| Execute[Executor]
  Execute -->|C4 internal step| Bridge
  Bridge -->|C4 robot_command| EOS[EOS]
  EOS -->|C4 receipt| Context
  EOS -->|C4 receipt| Bridge
```

**Planned.** For the first benchmark milestone (M1), System 2 uses the general model to choose the next action. System 1 carries out the selected action through the existing bounded executor. Context owns the session and may change its semantic content internally. New arm/result bindings remain target work until implemented and admitted. The diagram uses four contract labels: hardware capability and availability (C1), model request and result (C2), arm, decision and feedback (C3), and command, receipt and Stop (C4).

`context.robot` holds one session and combines the operator goal with the C1 snapshot and selected image. `model.llama` performs System 2 reasoning. `bridge.command.dispatch` validates the decision and forwards the command to EOS ingress and the Dispatcher. EOS returns the same actual receipt to both context and the command bridge.

The executor is a context-owned implementation helper, not an additional graph node. Direct-command mode skips that helper. The bridge accepts internal steps only from the declared context path; model text cannot impersonate it. Return edges use the admitted stateful context boundary.

<!-- doc-links:start -->
[doc:design.ei.cognition.context]: <ei/context.md>
[doc:design.ei.cognition.model]: <ei/inference.md>
[doc:design.ei.mission.decision]: <ei/decision.md>
[doc:design.ei.mission.memory]: <ei/memory.md>
[doc:design.ei.mission.missions]: <ei/mission-queue.md>
[doc:design.ei.runtime.bridge]: <ei/bridge.md>
[doc:design.ei.runtime.runtime]: <ei/supervision.md>
[doc:design.ei.runtime.sdk]: <ei/node-host.md>
[doc:design.ei:zh]: <../../../docs_cn/specs/core/ei_cn.md>
[doc:ei.first-use]: <../../start/ei.md>
[doc:sdk.ei.authoring]: <ei/node-sdk.md>
[doc:sdk.ei.library]: <ei/library.md>
[doc:sdk.ei.worker]: <ei/worker.md>
[doc:system.overview]: <../../architecture.md>
[doc:system.overview.ei]: <../../architecture.md#doc-system-overview-ei>
<!-- doc-links:end -->
