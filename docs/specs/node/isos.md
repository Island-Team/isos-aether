# Workbench controls and monitors

<a id="isos-built-in-nodes"></a>

The IsOS manager hosts the graph nodes that connect an operator’s workbench to a deployment. Choose a reference by what the operator needs to send or see.

- [Send an activation or retain a text goal][doc:nodes.isos.ui.input] describes the button and text input nodes and the values they publish.
- [Display camera streams and model results, or control a virtual camera][doc:nodes.isos.ui.monitor] describes the monitor inputs and the camera-control output.

Commands to physical actuators pass through [EOS Dispatcher admission][doc:nodes.eos.dispatcher].

## Node layers

- [UI][doc:node.isos-ui]

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Built-in nodes][doc:nodes]

**Read next:**

- [IsOS UI nodes][doc:node.isos-ui]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Cognition and task execution](ei.md)
  - [Hardware, observations and command dispatch](eos.md)
- Subfolders:
  - [ei/](ei/)
  - [eos/](eos/)
  - [isos/](isos/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:node.isos-ui]: <isos/ui.md>
[doc:nodes]: <../node.md>
[doc:nodes.eos.dispatcher]: <eos/dispatcher.md>
[doc:nodes.isos.ui.input]: <isos/ui/button.md>
[doc:nodes.isos.ui.monitor]: <isos/ui/monitor.md>
[doc:project]: <../../../README.md>
<!-- doc-links:end -->
