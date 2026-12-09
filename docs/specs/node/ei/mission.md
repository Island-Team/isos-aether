<a id="ei-mission-nodes"></a>

# Select pending missions by priority

Mission separates choosing the next pending task from proposing how to carry it out. The priority queue runs locally. The planner requires verified model-package wiring before it can be selected in a graph.

The Core `MissionSession` working-session model is currently internal. The implemented queue below continues to provide priority selection only, and the planner below remains unavailable. This change does not add a graph node, route, or port for Mission lifecycle, goal generations, Plan history, or Turn history; those values remain owned by Core and are not yet connected to this node boundary.

The Working Todo, Attention, and session Working Memory additions are also Core-only. Recalling or remembering a `memory_reference@v0.2` through the SDK direct-memory nodes is separate from `MissionSession.working_memory`, and no new graph route connects Todo or Attention to the planner or Bridge.

See Core for [Mission scheduling and lifecycle][doc:design.ei.mission.missions], [decision design][doc:design.ei.mission.decision], and [memory design][doc:design.ei.mission.memory]. The [EI SDK documents direct calls to the memory nodes][doc:sdk.ei.library.direct-call-memory].

## Detailed references

- [Mission queue nodes][doc:node.ei-mission.queue]
- [Mission decision nodes][doc:node.ei-mission.decision]

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Cognition and task execution][doc:nodes.ei]

**Read next:**

- [Mission queue nodes][doc:node.ei-mission.queue]
- [Mission decision nodes][doc:node.ei-mission.decision]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node/ei</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Receive and forward EI observations and events](bridge.md)
  - [EI cognition nodes](cognition.md)
- Subfolders:
  - [bridge/](bridge/)
  - [cognition/](cognition/)
  - [mission/](mission/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.ei.mission.decision]: <../../core/ei/decision.md>
[doc:design.ei.mission.memory]: <../../core/ei/memory.md>
[doc:design.ei.mission.missions]: <../../core/ei/mission-queue.md>
[doc:node.ei-mission.decision]: <mission/decision.md>
[doc:node.ei-mission.queue]: <mission/queue.md>
[doc:nodes.ei]: <../ei.md>
[doc:project]: <../../../../README.md>
[doc:sdk.ei.library.direct-call-memory]: <../../core/ei/library.md#doc-sdk-ei-library-direct-call-memory>
<!-- doc-links:end -->
