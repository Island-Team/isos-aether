# EI core

EI mechanisms are organized by the owner of state or computation. The [architecture][doc:system.overview.ei] defines system boundaries, [first use][doc:ei.first-use] owns operating procedures, and the [node catalog][doc:nodes.ei] owns concrete ports and settings.

| Owner | Mechanism |
| --- | --- |
| [Cognition context][doc:design.ei.cognition.context] | Consumer-specific assembly, source attribution, budgets and ordering. |
| [Cognition model][doc:design.ei.cognition.model] | Injected model clients and inference lifecycle. |
| [Mission scheduling][doc:design.ei.mission.missions] | Admission, priority, documents and lifecycle. |
| [Decision][doc:design.ei.mission.decision] | Plans, execution progression and optional coordination. |
| [Memory][doc:design.ei.mission.memory] | Durable records, consolidation, keyword and optional vector recall. |
| [Bridge][doc:design.ei.runtime.bridge] | External discovery, evidence admission, operation reconciliation and projections. |
| [System runtime][doc:design.ei.runtime.runtime] | Composition, supervision, readiness and recovery. |
| [Node runtime][doc:design.ei.runtime.sdk] | Discovery, local routing, node construction and shutdown. |

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Core runtime mechanisms][doc:design]

**Read next:**

- [Context and prompt assembly][doc:design.ei.cognition.context]
- [EI model inference runtime][doc:design.ei.cognition.model]
- [Decision: from Mission meaning to primitive execution][doc:design.ei.mission.decision]
- [Memory and recall][doc:design.ei.mission.memory]
- [Mission scheduling and lifecycle][doc:design.ei.mission.missions]
- [EI Bridge design][doc:design.ei.runtime.bridge]
- [EI runtime design][doc:design.ei.runtime.runtime]
- [EI single-file SDK runtime][doc:design.ei.runtime.sdk]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: core/ei</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Subfolders:
  - [cognition/](cognition/)
  - [mission/](mission/)
  - [runtime/](runtime/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design]: <../README.md>
[doc:design.ei.cognition.context]: <cognition/context.md>
[doc:design.ei.cognition.model]: <cognition/model.md>
[doc:design.ei.mission.decision]: <mission/decision.md>
[doc:design.ei.mission.memory]: <mission/memory.md>
[doc:design.ei.mission.missions]: <mission/missions.md>
[doc:design.ei.runtime.bridge]: <runtime/bridge.md>
[doc:design.ei.runtime.runtime]: <runtime/runtime.md>
[doc:design.ei.runtime.sdk]: <runtime/sdk.md>
[doc:ei.first-use]: <../../start/ei.md>
[doc:nodes.ei]: <../../node/ei/README.md>
[doc:project]: <../../../README.md>
[doc:system.overview.ei]: <../../architecture.md#doc-system-overview-ei>
<!-- doc-links:end -->
