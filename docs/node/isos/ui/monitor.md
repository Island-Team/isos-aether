# IsOS monitors and camera control

<a id="isos-monitor-camera"></a>

## IsOS Monitor camera

`isos.ui.monitor.camera@v0.2` is an IsOS-owned camera monitor at `isos/ui/monitor/<id>`. Its required `frame` input has type `image_frame@v0.2` and connects through `eos.interface.egress.camera_flow@v0.2` to a compatible EOS camera. The camera owns source selection; the EOS interface node transfers the frame. Apply and Run reject an incomplete or unrouted path.

The [camera node interface][doc:types.hardware.imageframev02] owns the `image_frame@v0.2` schema and example.

The [Monitor design][doc:design.isos.ui.webui] describes the camera canvas and floating data panels. For an owner-confirmed virtual free camera, the existing admitted binding also selects the bounded [camera control service][doc:interfaces.server.isos.post-apiisosv1visioncontrol]. Fixed cameras remain read-only; this service adds no actuator grant.

A subscription is bound to one active monitor path, run ID, saved revision, transfer path, and source path. Stop or any changed binding invalidates the stream. The [Vision server contract][doc:interfaces.server.isos] defines the text subscription and binary JPEG frame envelope.

<a id="vision"></a><a id="vision--vision-group-interface"></a><a id="camera-monitor-interface"></a><a id="ports-brief-schema-and-defaults"></a>
**Ports, brief schema and defaults:**

| Direction / port | Data type | Carrier / delivery | Cardinality | Timing / default |
| --- | --- | --- | --- | --- |
| Input `frame` | `image_frame@v0.2` | `unix_socket` / `stream` | `one`, required | No declared official rate; follows the selected camera and authored downstream rate caps. |

The brief payload is an image-frame envelope containing source identity, sample timing/sequence, dimensions, encoding and the selected frame representation; the [camera schema][doc:types.hardware.imageframev02] defines exact fields and byte constraints. There are no output ports or node settings; the default settings object is empty. Protocol `eos/camera-flow-to-isos/1` has data class `image`. An omitted input rate request adds no cap. Where present, the lower downstream `desired_rate_hz.max` limits delivery; it does not schedule capture. The [node source](../../../../crates/isos-node/ui/monitor/camera.rs) declares the port.

The workbench lifecycle is internal (`isos.ui.node.v1`, adapter `isos-workbench`). This image consumer cannot authorize an actuator command. Binary JPEG transport framing and subscription deadlines belong to the [server contract][doc:interfaces.server.isos].

<a id="camera-control-source"></a><a id="doc-nodes-isos-ui-monitor-camera-control-source"></a>

## Camera control source

`isos.ui.control.camera@v0.2` is the Monitor free-camera intent publisher. Its single optional `control` output carries `camera_control@v0.1` JSON events over `unix_socket`, using the IsOS-owned version `0.1` contract. The canonical payload schema defines acquire, absolute pose and release events. There are no settings.

Connect `control` to `eos.interface.ingress.camera_control@v0.2.control`, then connect that carrier's `control` output to the package free camera's optional `control` input. Monitor enables control only when this chain targets the displayed camera and EOS confirms virtual-camera support. The demo includes both nodes. Camera frames continue through their separate camera-flow egress and Monitor input.

Control events are bounded to 25 Hz. Stop, run replacement and lost focus release the session; reconnect requires another acquisition. See [client behavior][doc:design.isos.ui.webui] for interaction. This source provides no actuator authority.

<a id="isos-model-monitor"></a>

## IsOS model monitor

`isos.ui.model.monitor@v0.2` is an IsOS-owned read-only monitor at `isos/ui/model/<id>`. Its two required inputs, `result` and `info`, both carry `model_result@v0.2` over Unix socket event delivery. Both must connect to the matching outputs of one `ei.bridge.output.model_monitor@v0.2` transfer; that transfer must consume the matching outputs of one `ei.cognition.model.infer@v0.2` or `ei.cognition.model.llama@v0.2` instance. The monitor grants no inference request or actuator authority.

The result contains the inference snapshot and generated text. Info contains the same request/run identity and available status, model, finish reason, token usage, elapsed milliseconds, error code and HTTP status, without generated text. Missing metrics remain absent; elapsed time uses EI's monotonic clock. Correlate the two inputs by request ID, run ID and revision.

The [IsOS server contract][doc:interfaces.server.isos] owns the active-run projection and read admission. Stop fences subsequent reads and publications.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [IsOS built-in nodes][doc:nodes.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: node/isos/ui</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [IsOS operator input](input.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos.ui.webui]: <../../../core/isos/ui/webui.md>
[doc:interfaces.server.isos]: <../../../api/server/isos.md>
[doc:interfaces.server.isos.post-apiisosv1visioncontrol]: <../../../api/server/isos.md#doc-interfaces-server-isos-post-apiisosv1visioncontrol>
[doc:nodes.isos]: <../README.md>
[doc:project]: <../../../../README.md>
[doc:types.hardware.imageframev02]: <../../../api/type/hardware.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
