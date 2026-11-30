# EOS interface nodes

<a id="interface_ingress"></a><a id="interface_ingress--interfaceingress-group"></a><a id="interfaceingress-group"></a>

## interface/ingress group

<a id="interface_ingress--trigger"></a><a id="trigger"></a><a id="interface_ingress--eosinterfaceingresstriggerv02"></a><a id="eosinterfaceingresstriggerv02"></a>

### eos.interface.ingress.trigger@v0.2

<a id="interface_ingress--node-behavior"></a><a id="node-behavior"></a>
**Node behavior:** Receives the run-fenced EI activation bridge.

**Input:** `activation`: `button_activation@v0.2`, EI Unix socket.

**Output:** `activation`: `button_activation@v0.2`, in process.

<a id="interface_ingress--owner-and-lifecycle"></a><a id="owner-and-lifecycle"></a>
**Owner and lifecycle:** The EOS owner checks active run identity before forwarding the event into the local demo chain.

See [arm-control][doc:interfaces.server.eos.eos-demo-arm-activation].

<a id="schema-settings-and-timing"></a>

### Schema, settings and timing

`activation` carries the button activation object: required `event_id` (bounded string) and `kind` (exact `activate`); the [button contract][doc:nodes.isos.ui.input] owns shared validation. Run ID, revision and source path are transport admission fields, not extra activation payload fields. Input carrier is `unix_socket`, output carrier is `in_process`, data class is `event`, and payload encoding is registered JSON. This node declares no settings or periodic frequency; it forwards admitted events on arrival. No activation is synthesized for a disconnected input.

<a id="command"></a><a id="eosinterfaceingresscommandv02"></a><a id="doc-nodes-eos-interface-eosinterfaceingresscommandv02"></a>

### eos.interface.ingress.command@v0.2

This executable EOS SDK node receives `command: robot_command@v0.1` from the EI command bridge over the run-fenced Unix carrier, validates the envelope and publishes the same command through its in-process `command` output. Connect that output to the selected Dispatcher’s `request` input. Ingress does not invoke Dispatcher admission or emit receipts. The Dispatcher’s separate `receipt` output returns the actual admission outcome to EI context.

The shared command carries `op`, `command_id` and owner-local `dispatcher`. `op: command` additionally names `node`, `port`, `part_port` and the exact hardware command `payload`. Optional `data_type` must match that hardware port. `op: stop` requests scoped Dispatcher Stop through the same graph path. Shared schemas own exact fields and bounds.

| Setting | Default | Behavior |
| --- | --- | --- |
| `dispatcher` | Required | Expected owner-local Dispatcher target, such as `eos/dispatcher/parts/control`. This must match the command envelope and the connected Dispatcher. |
| `max_command_bytes` | 32768 | Serialized envelope limit, adjustable from 256 through 32768 bytes. |

Delivery is event driven, with one publication per valid input and no automatic retries. The input uses `unix_socket`; the output uses `in_process`; both use the same canonical event payload and contract. Schema, target or byte-limit mismatches reject before publication. A forwarding publication does not mean admission or movement. Owner run/revision fences apply to the cross-core carrier. Run Stop closes this node’s publications; scoped hardware Stop is an explicit `op: stop` command admitted by Dispatcher.

<a id="camera_control"></a><a id="eosinterfaceingresscamera_controlv02"></a>

### eos.interface.ingress.camera_control@v0.2

The EOS owner hosts this virtual camera carrier. Its required `control` input receives `camera_control@v0.1` events over `unix_socket` from an explicitly connected `isos.ui.control.camera@v0.2` node. Its in-process `control` output connects only to a camera's optional software `control` input. Both ports use the canonical `isos` / `camera_control@v0.1` / `0.1` contract. The [shared schema](../../../contract/schemas/node/camera_control.v0.1.schema.json) owns acquire, absolute pose and release fields and bounds; transport run/revision, source and ingress paths remain outside that payload.

This node has no settings or periodic frequency. The owner validates the complete declared control chain and the selected package service capability before executing the carrier and camera input adapter. A read-only camera monitor alone grants no control. Sessions, ordering, the 30 Hz update cap and idle expiry follow the [camera service contract][doc:interfaces.server.isos.post-apiisosv1visioncontrol]. Invalid payloads, foreign routes and stale sessions reject without publication or service effects. Stop closes admission and clears leases; the last acknowledged spectator pose remains. The route never submits actuator commands or changes robot sensor poses.

<a id="interface_egress"></a><a id="interface_egress--interfaceegress-group"></a><a id="interfaceegress-group"></a>

## interface/egress group

<a id="interface_egress--vision"></a><a id="vision"></a><a id="interface_egress--eos-v2-vision-interface"></a><a id="eos-v2-vision-interface"></a><a id="interface_egress--graph-vision-transfer-graph-021"></a><a id="graph-camera-transfer-graph-031"></a><a id="interface_egress--camera-flow"></a><a id="camera-flow"></a><a id="interface_egress--eosinterfaceegressvisionflowv02"></a><a id="eosinterfaceegresscamera_flowv02"></a><a id="interface_egress--node-behavior-1"></a><a id="interface_egress--owner-and-lifecycle-1"></a><a id="doc-nodes-eos-interface-eosinterfaceegresscameraflowv02"></a>

### eos.interface.egress.camera_flow@v0.2

| Direction / port | Type | Carrier / delivery | Required |
| --- | --- | --- | --- |
| Input frame | image_frame@v0.2 | in_process / event | Yes |
| Output frame | image_frame@v0.2 | unix_socket / stream | No |

The camera owns service and device selection. Apply and Run require its explicit connection to this transfer and an admitted IsOS Monitor route. Only frames from that declared source and active run are forwarded. Stop closes the stream. The pushed lane accepts JPEG; other encodings in the [image type][doc:types.hardware.imageframev02] do not gain a binary subscription route.

**Timing:** This transfer has no settings or independent default capture rate. Configure capture on the producer and delivery caps on the receiving port. The [EOS subscription contract][doc:interfaces.server.eos.camera-frame-subscription] owns private framing, admission and bounds; [IsOS][doc:interfaces.server.isos.vision-bindings-and-websocket-frames] owns browser delivery.

<a id="status_snapshot--combined-robot-status"></a><a id="doc-nodes-eos-interface-statussnapshot-combined-robot-status"></a>

### status_snapshot — combined robot status

`eos.interface.egress.status_snapshot@v0.2` has no graph inputs and one `snapshot` output (`robot_snapshot@v0.1`, Unix-socket event observation). Bind 1–16 named `resources` to registered status pools. Resource names become stable member IDs. Core pool storage combines the latest admitted values; the interface performs no capture, stepping, inference or actuation. Existing `pool.ingest.writer` remains compatible; a pool bound directly to a hardware output already ingests that output without an extra graph hop.

`settings.capabilities` is a bounded object describing the admitted robot controls, physical units, frames, positive directions and their dispatcher bindings. It is descriptive context; command admission remains in EOS Dispatcher. Populate it from the selected verified hardware/controller contract. Never infer a direction from a field name. `settings.min_members` is a nonnegative integer, default 1, at most the resource count. Missing, unavailable or stale members are omitted with a per-member diagnostic, preserving available members. Zero permits a diagnostics-only snapshot. Each member retains its complete typed source payload and source clock, cursor, source identity and measured receive age; receive age is not measurement age.

`settings.warmup` optionally selects `required_members` (an array of admitted resource IDs) and `timeout_ms` (0–60000, default 0). Before that deadline, missing required members suppress the partial snapshot with `pool_snapshot_warming_up`; the owner never blocks its control lane waiting for a sensor. After the deadline it exports available members subject to `min_members`. Resource `max_age_ms` selects freshness independently. The fast profile uses zero warm-up and latest cached reads; a synchronized application should require its relevant members during warm-up and validate their source clocks and step identities. A snapshot is a bounded latest-value vector, not proof of an atomic simulator step.

The complete JSON output is limited to 32768 bytes, including capabilities and diagnostics. Each resource uses latest selection and copy access, and must bind a status pool with a sample bound at most 32768 bytes. Reserve at least 262144 copy bytes per binding for the combined JSON workspace and a short source read; normal default grants also work. Oversize snapshots reject with `pool_snapshot_size_exceeded`. Immutable media stays in a separate image pool; use `eos.interface.egress.image_snapshot@v0.2` for a separately admitted binary image to EI. Stop fences reads and publications, including diagnostics-only reads. No status output can grant actuator authority.

The explicit EOS-to-EI route is `snapshot` → `ei.bridge.command.robot@v0.2.snapshot`. An owner-private `POST /v1/observe` with the admitted interface node returns its `outputs[].output.payload`; `latest_output` can read an already published `snapshot`. Both require the active run/revision and preserve existing owner admission. Warm-up reads never cause hardware capture.

<a id="image_snapshot--cached-image-bridge"></a>

### image_snapshot — cached image bridge

`eos.interface.egress.image_snapshot@v0.2` exposes one `frame` output (`image_frame@v0.2`, Unix-socket event, image class), has no graph inputs or settings, and requires a `data` resource bound to a vision pool. The generic pool host reads cached latest/newer data and preserves the exact image payload; observing this interface never captures or advances hardware. Both snapshot interfaces advertise a Unix-socket bridge and explicit routes to the generic EI robot node. Existing `eos.pool.vision.export@v0.2.data` retains its local in-process contract. A cross-EI image binding uses latest/newer selection and the separately admitted binary media lane; oversized frames reject instead of being silently dropped. Stop and freshness follow the pool contract.

Model camera media uses the same bounded binary `vision_subscribe` framing as the UI media lane. For `image_snapshot`, both ticket paths are the interface node itself and the source port is `frame`; EOS validates the active run and admitted interface. The native worker reads the bound vision pool with the resource's freshness and copy grant, then releases the immutable resource before sending JPEG bytes. EI reads one frame and closes the subscription before inference. Camera resolution and JPEG quality are preserved. The 32768-byte semantic/status export bound does not apply to this binary image path; pool sample bounds, source output bounds, and the model node's image/request limits all remain enforced. Image bindings do not continuously push base64 JSON into EI.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [EOS built-in nodes][doc:nodes.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: node/eos</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [EOS built-in nodes](README.md)
  - [EOS Dispatcher nodes](dispatcher.md)
  - [EOS built-in hardware](hardware.md)
  - [EOS inference nodes](inference.md)
  - [EOS resource nodes](pool.md)
  - [EOS demo skill](skill.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.eos.camera-frame-subscription]: <../../api/server/eos.md#doc-interfaces-server-eos-camera-frame-subscription>
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../api/server/eos.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.isos.post-apiisosv1visioncontrol]: <../../api/server/isos.md#doc-interfaces-server-isos-post-apiisosv1visioncontrol>
[doc:interfaces.server.isos.vision-bindings-and-websocket-frames]: <../../api/server/isos.md#doc-interfaces-server-isos-vision-bindings-and-websocket-frames>
[doc:nodes.eos]: <README.md>
[doc:nodes.isos.ui.input]: <../isos/ui/input.md>
[doc:project]: <../../../README.md>
[doc:types.hardware.imageframev02]: <../../api/type/hardware.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
