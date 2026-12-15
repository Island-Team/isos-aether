<a id="isos-monitors-and-camera-control"></a>

# Monitor cameras and model results in IsOS

[中文][doc:nodes.isos.ui.monitor:zh] | [IsOS UI nodes][doc:node.isos-ui] > Monitor cameras and model results in IsOS

**Node declarations** [`camera`](../../../../../crates/isos-builtin-nodes/ui/monitor/camera.rs)

Use camera and model monitors to display outputs from an applied graph. The camera monitor also publishes view changes when its control output connects to an admitted virtual-camera controller.

For text alone, use [text monitor mode][doc:node.isos-ui.text].

<a id="isos-monitor-camera"></a>

## IsOS Monitor camera

`isos.ui.monitor.camera@v0.2` is an IsOS-owned camera monitor at `isos/ui/monitor/<id>`. Its optional `frame` input connects to a typed EOS Vision Pool export, or to a compatible camera that supplies frames only. Its optional `control` output connects directly to a separate MuJoCo Camera Control node. When both ports are connected, they must select the same camera through the same EOS instance and simulator service. Apply rejects an invalid connected route. Either port can stay unwired.

<a id="vision"></a><a id="vision--vision-group-interface"></a><a id="camera-monitor-interface"></a><a id="ports-brief-schema-and-defaults"></a>
**Ports, brief schema and defaults:**

| Direction / port | Data type | Carrier / delivery | Cardinality | Timing / default |
| --- | --- | --- | --- | --- |
| Input `frame` | `image_frame@v0.2` | `unix_socket` / `stream` | `one`, optional | Follows the selected camera stream. |
| Output `control` | `camera_control@v0.1` | `unix_socket` / `event` | `one`, optional | Emits admitted session and pose requests. |

The brief payload is an image-frame envelope containing source identity, sample timing/sequence, dimensions, encoding and the selected frame representation; the [camera schema][doc:types.hardware.imageframev02] defines exact fields and byte constraints. The `encoding` setting defaults to `any`, accepting JPEG or packed RGB8 bytes. Set it to `jpeg` or `rgb8` to require that encoding. Apply rejects a conflicting explicit camera setting. A mismatched frame ends the subscription. Protocol `eos/camera-flow-to-isos/1` has data class `image`. The [node source](../../../../../crates/isos-builtin-nodes/ui/monitor/camera.rs) declares the port.

The camera node interface owns the `image_frame@v0.2` schema and example.

The [Monitor design][doc:design.isos.ui.webui] describes the camera canvas and floating data panels.

<a id="doc-nodes-isos-ui-monitor-camera-control-source"></a>

The control output uses the bounded [camera control service][doc:interfaces.server.isos.post-apiisosv1visioncontrol]. Fixed cameras remain read-only; this service adds no actuator grant.

The workbench lifecycle is internal (`isos.ui.node.v1`, adapter `isos-workbench`). This node controls the virtual view only. Binary transport framing and subscription deadlines belong to the [server contract][doc:interfaces.server.isos].

A subscription is bound to one active monitor path, run ID, saved revision, transfer path, and source path. Stop or any changed binding invalidates the stream. The Vision server contract defines the text subscription and binary frame envelope.

## Detailed references

- [Model monitor node][doc:node.isos-ui.model]

<!-- doc-links:start -->
[doc:design.isos.ui.webui]: <../../../core/isos/workbench.md>
[doc:interfaces.server.isos]: <../../../../api/server/isos.md>
[doc:interfaces.server.isos.post-apiisosv1visioncontrol]: <../../../../api/server/isos.md#doc-interfaces-server-isos-post-apiisosv1visioncontrol>
[doc:node.isos-ui]: <../ui.md>
[doc:node.isos-ui.model]: <model.md>
[doc:node.isos-ui.text]: <text.md>
[doc:nodes.isos.ui.monitor:zh]: <../../../../../docs_cn/specs/node/isos/ui/monitor_cn.md>
[doc:types.hardware.imageframev02]: <../../../../api/type/hardware/camera.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
