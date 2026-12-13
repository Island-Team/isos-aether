<a id="ei-mission-nodes"></a>

# Select pending missions by priority

[中文][doc:nodes.ei.mission:zh] | [System architecture][doc:system.overview] > Select pending missions by priority

Mission records model results for the current Run. A local priority queue chooses the next pending task. Planning requires verified model-package wiring before the planner can be selected in a graph.

The Core `MissionSession` working-session model is currently internal. The implemented queue below continues to provide priority selection only, and the planner below remains unavailable. This change does not add a graph node, route, or port for Mission lifecycle, goal generations, Plan history, or Turn history; those values remain owned by Core and are not yet connected to this node boundary.

The Working Todo, Attention, and session Working Memory additions are also Core-only. Recalling or remembering a `memory_reference@v0.2` through the SDK direct-memory nodes is separate from `MissionSession.working_memory`, and no new graph route connects Todo or Attention to the planner or Bridge.

See Core for [Mission scheduling and lifecycle][doc:design.ei.mission.missions], [decision design][doc:design.ei.mission.decision], and [memory design][doc:design.ei.mission.memory]. The [EI SDK documents direct calls to the memory nodes][doc:sdk.ei.library.direct-call-memory].

## Detailed references

**[Mission queue nodes][doc:node.ei-mission.queue].** Select pending tasks by priority.

**[Mission decision nodes][doc:node.ei-mission.decision].** Record completed replies and inspect recent history and proposed commands.

**[Direct-call memory][doc:node.ei-mission.memory]**.

<!-- doc-links:start -->
[doc:design.ei.mission.decision]: <../../core/ei/decision.md>
[doc:design.ei.mission.memory]: <../../core/ei/memory.md>
[doc:design.ei.mission.missions]: <../../core/ei/mission-queue.md>
[doc:node.ei-mission.decision]: <mission/decision.md>
[doc:node.ei-mission.memory]: <mission/memory.md>
[doc:node.ei-mission.queue]: <mission/queue.md>
[doc:nodes.ei.mission:zh]: <../../../../docs_cn/specs/node/ei/mission_cn.md>
[doc:sdk.ei.library.direct-call-memory]: <mission/memory.md#doc-sdk-ei-library-direct-call-memory>
[doc:system.overview]: <../../../architecture.md>
<!-- doc-links:end -->
