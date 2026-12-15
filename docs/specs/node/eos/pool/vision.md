# Vision

[中文][doc:node.eos-pool.vision-group:zh] | [EOS pools][doc:nodes.eos.pool] | [`export`](../../../../../crates/eos-builtin-nodes/pool/vision/export.rs), [`image_snapshot`](../../../../../crates/eos-builtin-nodes/pool/vision/image_snapshot.rs)

`eos.pool.vision.export@v0.2` runs in the built-in EOS pool host and exports camera frames from matching pools for read-only use. `eos.pool.vision.image_snapshot@v0.2` exports retained camera frames over Unix sockets.

## Ports

Both nodes read from admitted resources in the same EOS instance. The `data` output delivers in-process events and `frame` serves cached media over a Unix socket. Neither port schedules capture. The host preserves run identity, source identity and producer epoch.

**`data`** on `export`, output, optional connection, `image_frame@v0.2`\
Publishes an immutable pool sample of the declared type.

**`frame`**, output, optional connection, `image_frame@v0.2`\
Exports the latest image from the vision pool bound to resource `data`. Connect it to Workbench camera `frame` or EI Observations `image`. Workbench also supports admitted direct camera routes and vision pool exports.

## Types

The registered EOS datatypes define JSON encoding. The examples illustrate fields in protobuf text notation, with JSON-style arrays and nulls.

**`data`** on `export`, EOS `image_frame@v0.2`. [Camera payload contract][doc:types.hardware.imageframev02]

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 7
  frame_id: "camera_optical"
}
width_px: 1
height_px: 1
encoding: "rgb8"
data: "AAAA"
```

**`frame`** on `image_snapshot`, EOS `image_frame@v0.2`. This RGB8 example is suitable for Workbench. [Camera payload contract][doc:types.hardware.imageframev02]

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 7
  frame_id: "camera_optical"
}
width_px: 1
height_px: 1
encoding: "rgb8"
data: "AAAA"
```

## Limits and safety

Confirmed Stop cancels waits, seals publication and rejects late results. Apply rejects missing resources, mismatched types and insufficient budgets.

**`data`**. Stale, invalid, cancelled, timed-out or source-changed reads produce no output. Cross-core delivery requires separate route admission.

**`frame`**. Workbench streams preserve source JPEG or RGB8 encoding. EI Observations requires JPEG and closes its subscription after one frame. The image route uses bounded binary `vision_subscribe` framing. For `image_snapshot` both ticket paths name the interface node and the source port is `frame`. The worker reads with the resource freshness and copy grant and releases the sample before sending. Resolution and JPEG quality are preserved. Oversize frames are rejected. Pool sample, source output and model image/request limits continue to apply. The status snapshot's 32,768-byte limit does not apply to media streams. The local `eos.pool.vision.export@v0.2.data` contract stays in process.

The nodes have no editable settings. The pool read contract owns sample selection and any configured export rate cap.

## Links and verification

Compare the declared output type with the pool contract for admission, selection, budgets and cross-core delivery. [Pool SDK][doc:sdk.eos.pools]

Verify owner and browser framing against the transport contracts. [EOS subscription][doc:interfaces.server.eos.camera-frame-subscription], [IsOS browser delivery][doc:interfaces.server.isos.vision-bindings-and-websocket-frames]

<!-- doc-links:start -->
[doc:interfaces.server.eos.camera-frame-subscription]: <../../../../api/server/eos.md#doc-interfaces-server-eos-camera-frame-subscription>
[doc:interfaces.server.isos.vision-bindings-and-websocket-frames]: <../../../../api/server/isos.md#doc-interfaces-server-isos-vision-bindings-and-websocket-frames>
[doc:node.eos-pool.vision-group:zh]: <../../../../../docs_cn/specs/node/eos/pool/vision_cn.md>
[doc:nodes.eos.pool]: <../pool.md>
[doc:sdk.eos.pools]: <../../../core/eos/pool-sdk.md>
[doc:types.hardware.imageframev02]: <../../../../api/type/hardware/camera.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
