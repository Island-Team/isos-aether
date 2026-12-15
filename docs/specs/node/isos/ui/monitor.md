<a id="isos-monitors-and-camera-control"></a>

# Monitor

[中文][doc:nodes.isos.ui.monitor:zh] | [IsOS UI nodes][doc:node.isos-ui] | [Camera implementation](../../../../../crates/isos-builtin-nodes/ui/monitor/camera.rs)

<a id="isos-monitor-camera"></a>

The Workbench node `isos.ui.monitor.camera@v0.2` at `isos/ui/monitor/<id>` displays frames from a compatible EOS camera or typed Vision Pool export. It can send view requests to the separate MuJoCo Camera Control node.

<a id="vision"></a><a id="vision--vision-group-interface"></a><a id="camera-monitor-interface"></a><a id="ports-brief-schema-and-defaults"></a>

## Ports

Either direction can work independently. If both ports are wired, they must select the same camera through the same EOS instance and simulator service. Apply rejects invalid routes. Both ports use `unix_socket`.

**`frame`**, input, optional connection, `image_frame@v0.2`\
Receives a stream on `eos/camera-flow-to-isos/1` from the selected image source.

**`control`**, output, optional connection, `camera_control@v0.1`\
Sends admitted virtual camera session and pose requests as events. Fixed cameras are read-only.

## Types

The registered datatypes define JSON encoding. The examples use illustrative protobuf text notation. Binary Vision framing belongs to the server contract.

**`frame`**, EOS `image_frame@v0.2`. The source stamp retains the original clock domain. RGB8 bytes are packed and the JSON field is base64 text. [Camera payload contract][doc:types.hardware.imageframev02]

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 7
  frame_id: "camera_optical"
}
width_px: 2
height_px: 2
encoding: "rgb8"
data: "AAAAAAAAAAAAAAAA"
```

**`control`**, IsOS `camera_control@v0.1`. Pose requests include three world coordinates in metres, yaw and pitch in degrees. [Control schema](../../../../../contract/foundation/schemas/node/camera_control.v0.1.schema.json)

```textproto
operation: "pose"
session_id: "view-1"
sequence: 1
position: [0.4, 0, 0.5]
yaw_deg: 0
pitch_deg: -15
```

## Limits and safety

Each subscription binds the active run, applied revision, monitor, transfer and source paths. Stop or a changed binding invalidates the stream.

**`frame`**. The source sets the stream cadence. A frame whose encoding conflicts with the monitor setting ends the subscription. Frame representation and byte checks follow the exact camera payload and transport contracts.

<a id="doc-nodes-isos-ui-monitor-camera-control-source"></a>

**`control`**. The service checks the selected virtual camera session and grants only view control. EOS rejects new pose requests above the 30 Hz admission ceiling with `camera_rate_limited`; release bypasses that ceiling. Incompatible or unadmitted bindings cannot control a camera. [Camera control service][doc:interfaces.server.isos.post-apiisosv1visioncontrol]

The `encoding` setting defaults to `any` and accepts JPEG or packed RGB8. Set `jpeg` or `rgb8` to require that encoding. Apply rejects a conflicting explicit camera setting. The node uses the internal `isos.ui.node.v1` Workbench lifecycle.

## Links and verification

Check binary framing, subscription deadlines and run fences against the Vision routes. [IsOS server contract][doc:interfaces.server.isos]

See Workbench rendering and the other monitor groups. [Workbench design][doc:design.isos.ui.webui], [Model][doc:node.isos-ui.model], [Text][doc:node.isos-ui.text]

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
