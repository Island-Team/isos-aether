# Cognition and task execution

<a id="ei-built-in-nodes"></a><a id="readme--bridge"></a><a id="readme--cognition"></a><a id="readme--mission"></a>

EI hosts the nodes that receive observations and goals, prepare model context, and process tasks. The feature references use the registered layer names Bridge, Cognition and Mission.

- [Receive activations and arm status, monitor health, or forward results][doc:nodes.ei.bridge] through Bridge inputs, monitors and outputs.
- [Assemble observations and goals into model context][doc:nodes.ei.cognition.context] using the Cognition context nodes.
- [Run model inference and inspect provider availability][doc:nodes.ei.cognition.model], including the llama and OpenAI-compatible nodes.
- [Select pending work by priority and check planner availability][doc:nodes.ei.mission] in Mission.
- [Translate model results into command proposals][doc:nodes.ei.bridge.command] in Bridge. EOS Dispatcher admits actuator commands.

For calls made directly from code, use the [Cognition and Mission library interfaces][doc:sdk.ei.library]. When updating an older graph, check [node replacements and migration history][doc:versions]; removed IDs have no aliases.

## Node layers

- [Bridge][doc:nodes.ei.bridge]
- [Cognition][doc:node.ei-cognition]
- [Mission][doc:nodes.ei.mission]

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Built-in nodes][doc:nodes]

**Read next:**

- [Receive and forward EI observations and events][doc:nodes.ei.bridge]
- [Select pending missions by priority][doc:nodes.ei.mission]
- [EI cognition nodes][doc:node.ei-cognition]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Hardware, observations and command dispatch](eos.md)
  - [Workbench controls and monitors](isos.md)
- Subfolders:
  - [ei/](ei/)
  - [eos/](eos/)
  - [isos/](isos/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:node.ei-cognition]: <ei/cognition.md>
[doc:nodes]: <../node.md>
[doc:nodes.ei.bridge]: <ei/bridge.md>
[doc:nodes.ei.bridge.command]: <ei/bridge/command.md>
[doc:nodes.ei.cognition.context]: <ei/cognition/context.md>
[doc:nodes.ei.cognition.model]: <ei/cognition/model.md>
[doc:nodes.ei.mission]: <ei/mission.md>
[doc:project]: <../../../README.md>
[doc:sdk.ei.library]: <../core/ei/library.md>
[doc:versions]: <../../changelog.md>
<!-- doc-links:end -->
