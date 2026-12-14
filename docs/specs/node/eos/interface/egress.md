# EOS egress nodes

[中文][doc:node.eos-interface.egress:zh] | [Receive commands and export EOS observations][doc:nodes.eos.interface] > EOS egress nodes

**Node declarations** [`standard_vision_flow`](../../../../../crates/eos-builtin-nodes/interface/egress/standard_vision_flow.rs), [`status_snapshot`](../../../../../crates/eos-builtin-nodes/interface/egress/status_snapshot.rs), [`image_snapshot`](../../../../../crates/eos-builtin-nodes/interface/egress/image_snapshot.rs)

Egress nodes deliver the selected graph’s observations to declared consumers. Vision flow streams frames; the status and image snapshot nodes read retained samples from pools.

<a id="interface_egress"></a><a id="interface_egress--interfaceegress-group"></a><a id="interfaceegress-group"></a><a id="interface_egress--vision"></a><a id="vision"></a><a id="interface_egress--eos-v2-vision-interface"></a><a id="eos-v2-vision-interface"></a><a id="interface_egress--graph-vision-transfer-graph-021"></a><a id="graph-camera-transfer-graph-031"></a><a id="interface_egress--camera-flow"></a><a id="camera-flow"></a><a id="interface_egress--eosinterfaceegressvisionflowv02"></a><a id="eosinterfaceegresscamera_flowv02"></a><a id="interface_egress--node-behavior-1"></a><a id="interface_egress--owner-and-lifecycle-1"></a><a id="doc-nodes-eos-interface-eosinterfaceegresscameraflowv02"></a>

## eos.interface.egress.standard_vision_flow@v0.2

Use this type for new Vision flow nodes. In a saved graph that uses `eos.interface.egress.camera_flow@v0.2`, update the egress node type and keep its node path and `frame` wiring.

| Direction / port | Type | Carrier / delivery | Required |
| --- | --- | --- | --- |
| Input frame | image_frame@v0.2 | in_process / event | Yes |
| Output frame | image_frame@v0.2 | unix_socket / stream | No |

The camera owns service and device selection. Apply and Run require its explicit connection to this transfer and an admitted IsOS Monitor route. Only frames from that declared source and active run are forwarded. Stop closes the stream. The pushed lane accepts JPEG; other encodings in the [image type][doc:types.hardware.imageframev02] do not gain a binary subscription route.

**Timing:** This transfer has no settings or independent default capture rate. Configure capture on the producer and delivery caps on the receiving port. The [EOS subscription contract][doc:interfaces.server.eos.camera-frame-subscription] owns private framing, admission and bounds; [IsOS][doc:interfaces.server.isos.vision-bindings-and-websocket-frames] owns browser delivery.

<a id="status_snapshot--combined-robot-status"></a><a id="doc-nodes-eos-interface-statussnapshot-combined-robot-status"></a>

## status_snapshot — combined robot status

`eos.interface.egress.status_snapshot@v0.2` has no graph inputs and one `snapshot` output (`robot_snapshot@v0.1`, Unix-socket event observation). Bind 1–16 named `resources` to registered status pools. Resource names become stable member IDs. Core pool storage combines the latest admitted values; the interface performs no capture, stepping, inference or actuation. Existing `pool.ingest.writer` remains compatible; a pool bound directly to a hardware output already ingests that output without an extra graph hop.

**Defaults.** `capabilities` and `warmup` default to empty objects. `capability_bindings` is optional.

`settings.capabilities` is a bounded object describing the admitted robot controls, physical units, frames, positive directions and their dispatcher bindings. It is descriptive context; command admission remains in EOS Dispatcher. Populate it from the selected verified hardware/controller contract. Never infer a direction from a field name. `settings.min_members` is a nonnegative integer, default 1, at most the resource count. Missing, unavailable or stale members are omitted with a per-member diagnostic, preserving available members. Zero permits a diagnostics-only snapshot. Each member retains its complete typed source payload and source clock, cursor, source identity and measured receive age; receive age is not measurement age.

**Generated capability bindings:** Instead of authoring `settings.capabilities`, set `settings.capability_bindings` to a map of logical control IDs (1–128 UTF-8 bytes, at most 32 entries). Omission retains the existing capability object. Each map value has required `dispatcher` and `part_port` strings selecting an existing same-owner Dispatcher part, plus optional `prerequisites` (default empty, at most 16 distinct resource names). Unknown keys reject. Do not supply `node`, `schema`, endpoints or permissions: EOS resolves the exact target and registered [Proto command descriptor][doc:sdk.eos.hardware.protobuf-commands]. A nonempty authored `capabilities` object cannot be combined with these bindings. The resolved capability description has a 16384-byte limit, within the complete snapshot limit below.

```json
{
  "capability_bindings": {
    "posture": {
      "dispatcher": "eos/dispatcher/parts/control",
      "part_port": "body",
      "prerequisites": ["posture"]
    }
  }
}
```

The generated view has `format:"protobuf_capabilities/1"`, fixed `controls` and live `availability`. Every availability row has `control_id`, `state` (`eligible` or `unavailable`), `reason_code` (null or `observation_unavailable`) and `missing_members`. Eligibility means the selected prerequisite observations were admitted by the pool; it does not grant Dispatcher admission or claim a confirmed Stop. A missing or stale prerequisite keeps the control description visible with an unavailable reason. Availability participates in snapshot identity; descriptor and binding identities remain fixed until Apply.

`settings.warmup` optionally selects `required_members` (an array of admitted resource IDs) and `timeout_ms` (0–60000, default 0). Before that deadline, missing required members suppress the partial snapshot with `pool_snapshot_warming_up`; the owner never blocks its control lane waiting for a sensor. After the deadline it exports available members subject to `min_members`. Resource `max_age_ms` selects freshness independently. The fast profile uses zero warm-up and latest cached reads; a synchronized application should require its relevant members during warm-up and validate their source clocks and step identities. A snapshot is a bounded latest-value vector, not proof of an atomic simulator step.

The complete JSON output is limited to 32768 bytes, including capabilities and diagnostics. Each resource uses latest selection and copy access, and must bind a status pool with a sample bound at most 32768 bytes. Reserve at least 262144 copy bytes per binding for the combined JSON workspace and a short source read; normal default grants also work. Oversize snapshots reject with `pool_snapshot_size_exceeded`. Immutable media stays in a separate image pool; use `eos.interface.egress.image_snapshot@v0.2` for a separately admitted binary image to EI. Stop fences reads and publications, including diagnostics-only reads. No status output can grant actuator authority.

**System 2.** Bind the same `snapshot` output to the `snapshot` inputs of `ei.cognition.context.observations@v0.2` and `ei.bridge.command.execute@v0.2`. Observations forwards the snapshot to Environment. Execute checks the same source for fresh evidence. The pool publishes and caches the first admitted snapshot as soon as its resources are ready. New evidence, changed availability or changed diagnostics produce a new snapshot. Repeated reads of the same evidence do not trigger another publication. Delivery uses the latest generation, so a slow consumer can miss intermediate states.

**Inspection.** An owner-private `POST /v1/observe` with the admitted interface node returns its `outputs[].output.payload`; `latest_output` can read an already published `snapshot`. Both require the active run/revision and preserve existing owner admission. Warm-up reads never cause hardware capture.

<a id="image_snapshot--cached-image-bridge"></a>

## image_snapshot — cached image bridge

`eos.interface.egress.image_snapshot@v0.2` exposes one `frame` output (`image_frame@v0.2`, Unix-socket event, image class), has no graph inputs or settings, and requires a `data` resource bound to a vision pool. The generic pool host reads cached latest/newer data and preserves the exact image payload; observing this interface never captures or advances hardware. For System 2, bind `frame` to the optional `image` input on Observations. Connect its `image` output to Environment. Existing `eos.pool.vision.export@v0.2.data` retains its local in-process contract. A cross-EI image binding uses latest/newer selection and the separately admitted binary media lane; oversized frames reject instead of being silently dropped. Stop and freshness follow the pool contract.

Model camera media uses the same bounded binary `vision_subscribe` framing as the UI media lane. For `image_snapshot`, both ticket paths are the interface node itself and the source port is `frame`; EOS validates the active run and admitted interface. The native worker reads the bound vision pool with the resource's freshness and copy grant, then releases the immutable resource before sending JPEG bytes. EI reads one frame and closes the subscription before inference. Camera resolution and JPEG quality are preserved. The 32768-byte semantic/status export bound does not apply to this binary image path; pool sample bounds, source output bounds, and the model node's image/request limits all remain enforced. Image bindings do not continuously push base64 JSON into EI.

<!-- doc-links:start -->
[doc:interfaces.server.eos.camera-frame-subscription]: <../../../../api/server/eos.md#doc-interfaces-server-eos-camera-frame-subscription>
[doc:interfaces.server.isos.vision-bindings-and-websocket-frames]: <../../../../api/server/isos.md#doc-interfaces-server-isos-vision-bindings-and-websocket-frames>
[doc:node.eos-interface.egress:zh]: <../../../../../docs_cn/specs/node/eos/interface/egress_cn.md>
[doc:nodes.eos.interface]: <../interface.md>
[doc:sdk.eos.hardware.protobuf-commands]: <../../../core/eos/adapters.md#doc-sdk-eos-hardware-protobuf-commands>
[doc:types.hardware.imageframev02]: <../../../../api/type/hardware/camera.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
