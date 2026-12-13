# Camera control node

[中文][doc:node.isos-ui.control:zh] | [IsOS UI nodes][doc:node.isos-ui] > Camera control node

**Node declarations** [`camera`](../../../../../crates/isos-builtin-nodes/ui/control/camera.rs)

<a id="camera-control-source"></a><a id="doc-nodes-isos-ui-monitor-camera-control-source"></a>

The Workbench Monitor publishes free-camera intent through `isos.ui.control.camera@v0.2`. The node has no settings. Its single optional `control` output uses the IsOS-owned version `0.1` contract to send `camera_control@v0.1` JSON events over `unix_socket`. The canonical schema defines acquire, absolute pose, and release events.

Connect `control` to `eos.interface.ingress.camera_control@v0.2.control`, then connect that carrier's `control` output to the package free camera's optional `control` input. Monitor enables control only when this chain targets the displayed camera and EOS confirms virtual-camera support. The demo includes both nodes. Camera frames continue through their separate camera-flow egress and Monitor input.

Control events are bounded to 25 Hz. Stop, run replacement and lost focus release the session; reconnect requires another acquisition. See [client behavior][doc:design.isos.ui.webui] for interaction. This source provides no actuator authority.

<!-- doc-links:start -->
[doc:design.isos.ui.webui]: <../../../core/isos/workbench.md>
[doc:node.isos-ui]: <../ui.md>
[doc:node.isos-ui.control:zh]: <../../../../../docs_cn/specs/node/isos/ui/control_cn.md>
<!-- doc-links:end -->
