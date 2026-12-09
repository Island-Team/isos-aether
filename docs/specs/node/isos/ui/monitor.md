<a id="isos-monitors-and-camera-control"></a>

# Monitor cameras and model results in IsOS

Camera and model monitors display outputs from the applied graph. The camera control source has a separate role: it publishes view changes only for an admitted virtual camera.

<a id="isos-monitor-camera"></a>

## IsOS Monitor camera

`isos.ui.monitor.camera@v0.2` is an IsOS-owned camera monitor at `isos/ui/monitor/<id>`. Its required `frame` input has type `image_frame@v0.2` and connects through `eos.interface.egress.camera_flow@v0.2` to a compatible EOS camera. The camera owns source selection; the EOS interface node transfers the frame. Apply and Run reject an incomplete or unrouted path.

<a id="vision"></a><a id="vision--vision-group-interface"></a><a id="camera-monitor-interface"></a><a id="ports-brief-schema-and-defaults"></a>
**Ports, brief schema and defaults:**

| Direction / port | Data type | Carrier / delivery | Cardinality | Timing / default |
| --- | --- | --- | --- | --- |
| Input `frame` | `image_frame@v0.2` | `unix_socket` / `stream` | `one`, required | No declared official rate; follows the selected camera and authored downstream rate caps. |

The brief payload is an image-frame envelope containing source identity, sample timing/sequence, dimensions, encoding and the selected frame representation; the [camera schema][doc:types.hardware.imageframev02] defines exact fields and byte constraints. There are no output ports or node settings; the default settings object is empty. Protocol `eos/camera-flow-to-isos/1` has data class `image`. An omitted input rate request adds no cap. Where present, the lower downstream `desired_rate_hz.max` limits delivery; it does not schedule capture. The [node source](../../../../../crates/isos-node/ui/monitor/camera.rs) declares the port.

The [camera node interface][doc:types.hardware.imageframev02] owns the `image_frame@v0.2` schema and example.

The [Monitor design][doc:design.isos.ui.webui] describes the camera canvas and floating data panels. For an owner-confirmed virtual free camera, the existing admitted binding also selects the bounded [camera control service][doc:interfaces.server.isos.post-apiisosv1visioncontrol]. Fixed cameras remain read-only; this service adds no actuator grant.

The workbench lifecycle is internal (`isos.ui.node.v1`, adapter `isos-workbench`). This image consumer cannot authorize an actuator command. Binary JPEG transport framing and subscription deadlines belong to the [server contract][doc:interfaces.server.isos].

A subscription is bound to one active monitor path, run ID, saved revision, transfer path, and source path. Stop or any changed binding invalidates the stream. The [Vision server contract][doc:interfaces.server.isos] defines the text subscription and binary JPEG frame envelope.

## Detailed references

- [Camera control node][doc:node.isos-ui.control]
- [Model monitor node][doc:node.isos-ui.model]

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
  - [Camera control node](control.md)
  - [Model monitor node](model.md)
  - [Text input node](text.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos.ui.webui]: <../../../core/isos/workbench.md>
[doc:interfaces.server.isos]: <../../../../api/server/isos.md>
[doc:interfaces.server.isos.post-apiisosv1visioncontrol]: <../../../../api/server/isos.md#doc-interfaces-server-isos-post-apiisosv1visioncontrol>
[doc:node.isos-ui]: <../ui.md>
[doc:node.isos-ui.control]: <control.md>
[doc:node.isos-ui.model]: <model.md>
[doc:project]: <../../../../../README.md>
[doc:types.hardware.imageframev02]: <../../../../api/type/hardware/camera.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
