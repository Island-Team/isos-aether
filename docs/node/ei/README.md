# EI built-in nodes

<a id="readme--bridge"></a><a id="readme--cognition"></a><a id="readme--mission"></a>

EI Cognition prepares context and runs inference, Mission manages tasks and plans, and Bridge handles observations, external exchange and deterministic command translation. IsOS admits the whole graph; EOS Dispatcher admits actuator commands.

| Feature | Reference |
| --- | --- |
| Activation, observations and output transfers | [Bridge][doc:nodes.ei.bridge] |
| Semantic-action translation | [Command][doc:nodes.ei.bridge.command] |
| Part context and compilation | [Context][doc:nodes.ei.cognition.context] |
| Bounded model inference | [Model][doc:nodes.ei.cognition.model] |
| Priority queue and planner declaration | [Mission][doc:nodes.ei.mission] |

**Composition and availability:** See [context][doc:nodes.ei.cognition.context], [model inference][doc:nodes.ei.cognition.model] and [Mission][doc:nodes.ei.mission] for graph behavior and availability. Direct-call capabilities belong to the [SDK][doc:sdk.ei.library].

**Migration:** Removed node IDs have no aliases. See the [changelog][doc:versions] for replacement types and graph migration records.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Built-in nodes][doc:nodes]

**Read next:**

- [EI Bridge nodes][doc:nodes.ei.bridge]
- [Bridge command translation][doc:nodes.ei.bridge.command]
- [Cognition / context][doc:nodes.ei.cognition.context]
- [Cognition model][doc:nodes.ei.cognition.model]
- [EI Mission nodes][doc:nodes.ei.mission]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: node/ei</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [EI Bridge nodes](bridge.md)
  - [EI Mission nodes](mission.md)
- Subfolders:
  - [bridge/](bridge/)
  - [cognition/](cognition/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes]: <../README.md>
[doc:nodes.ei.bridge]: <bridge.md>
[doc:nodes.ei.bridge.command]: <bridge/command.md>
[doc:nodes.ei.cognition.context]: <cognition/context.md>
[doc:nodes.ei.cognition.model]: <cognition/model.md>
[doc:nodes.ei.mission]: <mission.md>
[doc:project]: <../../../README.md>
[doc:sdk.ei.library]: <../../api/sdk/ei/library.md>
[doc:versions]: <../../changelog.md>
<!-- doc-links:end -->
