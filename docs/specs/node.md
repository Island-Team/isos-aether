# Built-in nodes

A built-in node is a graph component supplied with IsOS. Choose a capability below, then check the node’s availability, inputs and outputs, settings and Stop behavior before connecting it. Each catalog names the component that hosts its nodes.

- [Workbench controls and monitors][doc:nodes.isos] cover operator activation, text goals, camera views and model results.
- [Cognition and task execution][doc:nodes.ei] cover context assembly, model inference, task selection and translating results into command proposals.
- [Hardware, observations and command dispatch][doc:nodes.eos] cover mock hardware, resource pools, sensor processing and actuator admission.

To place a node in a graph, read how a [saved instance selects its type and inputs][doc:sdk.node.saved-node-instance]. The [shared payload reference][doc:types] defines the data carried by ports. Check the supported route in the node reference before you [validate and run the graph][doc:isos.first-use]. To contribute a new implementation, start with [package and node authoring][doc:sdk].

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Runtime specifications][doc:design]

**Read next:**

- [Cognition and task execution][doc:nodes.ei]
- [Hardware, observations and command dispatch][doc:nodes.eos]
- [Workbench controls and monitors][doc:nodes.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [Core modules](core.md)
- Subfolders:
  - [core/](core/)
  - [node/](node/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design]: <../specs.md>
[doc:isos.first-use]: <../start.md>
[doc:nodes.ei]: <node/ei.md>
[doc:nodes.eos]: <node/eos.md>
[doc:nodes.isos]: <node/isos.md>
[doc:project]: <../../README.md>
[doc:sdk]: <../api/node/authoring.md>
[doc:sdk.node.saved-node-instance]: <../api/node/saved-instances.md#doc-sdk-node-saved-node-instance>
[doc:types]: <../api/type.md>
<!-- doc-links:end -->
