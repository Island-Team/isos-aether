# Camera control node

<a id="camera-control-source"></a><a id="doc-nodes-isos-ui-monitor-camera-control-source"></a>

`isos.ui.control.camera@v0.2` is the Monitor free-camera intent publisher. Its single optional `control` output carries `camera_control@v0.1` JSON events over `unix_socket`, using the IsOS-owned version `0.1` contract. The canonical payload schema defines acquire, absolute pose and release events. There are no settings.

Connect `control` to `eos.interface.ingress.camera_control@v0.2.control`, then connect that carrier's `control` output to the package free camera's optional `control` input. Monitor enables control only when this chain targets the displayed camera and EOS confirms virtual-camera support. The demo includes both nodes. Camera frames continue through their separate camera-flow egress and Monitor input.

Control events are bounded to 25 Hz. Stop, run replacement and lost focus release the session; reconnect requires another acquisition. See [client behavior][doc:design.isos.ui.webui] for interaction. This source provides no actuator authority.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [IsOS UI nodes][doc:node.isos-ui]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node/isos/ui</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Submit operator activations and text goals](button.md)
  - [Model monitor node](model.md)
  - [Monitor cameras and model results in IsOS](monitor.md)
  - [Text input node](text.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos.ui.webui]: <../../../core/isos/workbench.md>
[doc:node.isos-ui]: <../ui.md>
[doc:project]: <../../../../../README.md>
<!-- doc-links:end -->
