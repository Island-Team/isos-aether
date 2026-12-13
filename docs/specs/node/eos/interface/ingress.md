# EOS ingress nodes

[中文][doc:node.eos-interface.ingress:zh] | [Receive commands and export EOS observations][doc:nodes.eos.interface] > EOS ingress nodes

**Node declarations** [`trigger`](../../../../../crates/eos-builtin-nodes/interface/ingress/trigger.rs), [`command_event`](../../../../../crates/eos-builtin-nodes/interface/ingress/command_event.rs), [`camera_control`](../../../../../crates/eos-builtin-nodes/interface/ingress/camera_control.rs)

EOS receives activations, typed commands, and virtual-camera control through ingress nodes. Each node admits its event on the route declared for that input.

<a id="interface_ingress"></a><a id="interface_ingress--interfaceingress-group"></a><a id="interfaceingress-group"></a><a id="interface_ingress--trigger"></a><a id="trigger"></a><a id="interface_ingress--eosinterfaceingresstriggerv02"></a><a id="eosinterfaceingresstriggerv02"></a>

## eos.interface.ingress.trigger@v0.2

<a id="interface_ingress--node-behavior"></a><a id="node-behavior"></a>
**Node behavior:** Receives the run-fenced EI activation bridge.

**Input:** `activation`: `button_activation@v0.2`, EI Unix socket.

**Output:** `activation`: `button_activation@v0.2`, in process.

<a id="interface_ingress--owner-and-lifecycle"></a><a id="owner-and-lifecycle"></a>
**Owner and lifecycle:** The EOS owner checks active run identity before forwarding the event into the local demo chain.

See [arm-control][doc:interfaces.server.eos.eos-demo-arm-activation].

<a id="schema-settings-and-timing"></a>

## Schema, settings and timing

EOS receives the [button activation payload][doc:types.button-activation] with run ID, revision and source path in the transport envelope. Input carrier is `unix_socket`, output carrier is `in_process`, data class is `event`, and payload encoding is registered JSON. This node declares no settings or periodic frequency; it forwards admitted events on arrival. No activation is synthesized for a disconnected input.

<a id="command"></a><a id="eosinterfaceingresscommandv02"></a><a id="doc-nodes-eos-interface-eosinterfaceingresscommandv02"></a>

## eos.interface.ingress.command_event@v0.2

Both `command` ports use `robot_command@v0.2`; ingress preserves `event_id` and connects to `eos.dispatcher.parts.control_event@v0.2`.

This executable EOS SDK node receives `command: robot_command@v0.2` from the EI command bridge over the run-fenced Unix carrier, validates the envelope and publishes the same command through its in-process `command` output. Connect that output to the selected Dispatcher’s `request` input. Ingress does not invoke Dispatcher admission or emit receipts. For System 2, connect `ei.bridge.command.execute@v0.2` output `command` to this ingress on the same EOS instance that provides the status snapshot. Execute reads the Dispatcher’s retained receipt without a return edge.

The shared command carries `op`, `event_id` and owner-local `dispatcher`. `op: command` additionally names `node`, `port`, `part_port` and the exact hardware command `payload`. Optional `data_type` must match that hardware port. `op: stop` requests scoped Dispatcher Stop through the same graph path. Shared schemas own exact fields and bounds.

| Setting | Default | Behavior |
| --- | --- | --- |
| `dispatcher` | Required | Expected owner-local Dispatcher target, such as `eos/dispatcher/parts/control`. This must match the command envelope and the connected Dispatcher. |
| `max_command_bytes` | 32768 | Serialized envelope limit, adjustable from 256 through 32768 bytes. |

Delivery is event driven, with one publication per valid input and no automatic retries. The input uses `unix_socket`; the output uses `in_process`; both use the same canonical event payload and contract. Schema, target or byte-limit mismatches reject before publication. A forwarding publication does not mean admission or movement. Owner run/revision fences apply to the cross-core carrier. Run Stop closes this node’s publications; scoped hardware Stop is an explicit `op: stop` command admitted by Dispatcher.

<a id="camera_control"></a><a id="eosinterfaceingresscamera_controlv02"></a>

## eos.interface.ingress.camera_control@v0.2

The EOS owner hosts this virtual camera carrier. Its required `control` input receives `camera_control@v0.1` events over `unix_socket` from an explicitly connected `isos.ui.control.camera@v0.2` node. Its in-process `control` output connects only to a camera's optional software `control` input. Both ports use the canonical `isos` / `camera_control@v0.1` / `0.1` contract. The [shared schema](../../../../../contract/foundation/schemas/node/camera_control.v0.1.schema.json) owns acquire, absolute pose and release fields and bounds; transport run/revision, source and ingress paths remain outside that payload.

This node has no settings or periodic frequency. The owner validates the complete declared control chain and the selected package service capability before executing the carrier and camera input adapter. A read-only camera monitor alone grants no control. Sessions, ordering, the 30 Hz update cap and idle expiry follow the [camera service contract][doc:interfaces.server.isos.post-apiisosv1visioncontrol]. Invalid payloads, foreign routes and stale sessions reject without publication or service effects. Stop closes admission and clears leases; the last acknowledged spectator pose remains. The route never submits actuator commands or changes robot sensor poses.

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../../../api/server/eos.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.isos.post-apiisosv1visioncontrol]: <../../../../api/server/isos.md#doc-interfaces-server-isos-post-apiisosv1visioncontrol>
[doc:node.eos-interface.ingress:zh]: <../../../../../docs_cn/specs/node/eos/interface/ingress_cn.md>
[doc:nodes.eos.interface]: <../interface.md>
[doc:types.button-activation]: <../../../../api/type/descriptors.md#doc-types-button-activation>
<!-- doc-links:end -->
