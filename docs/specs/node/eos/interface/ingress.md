# Ingress

[中文][doc:node.eos-interface.ingress:zh] | [Receive commands and export EOS observations][doc:nodes.eos.interface] | [joint_position](../../../../../crates/eos-builtin-nodes/skill/demo/joint_position.rs), [control_remote](../../../../../crates/eos-builtin-nodes/dispatcher/parts/control_remote.rs), [camera routing](../../../../../crates/isos-builtin-nodes/ui/monitor/camera/bindings.rs)

EOS ingress routes carry EI activations to the demo skill, Mission steps to remote Dispatcher, and Workbench view requests to the verified MuJoCo camera service. The [Dispatcher reference][doc:node.eos-dispatcher.parts] owns the step and receipt contracts.

<a id="interface_ingress"></a><a id="interface_ingress--interfaceingress-group"></a><a id="interfaceingress-group"></a><a id="interface_ingress--trigger"></a><a id="trigger"></a><a id="interface_ingress--eosinterfaceingresstriggerv02"></a><a id="eosinterfaceingresstriggerv02"></a><a id="interface_ingress--node-behavior"></a><a id="node-behavior"></a><a id="interface_ingress--owner-and-lifecycle"></a><a id="owner-and-lifecycle"></a><a id="schema-settings-and-timing"></a><a id="command"></a><a id="eosinterfaceingresscommandv02"></a><a id="doc-nodes-eos-interface-eosinterfaceingresscommandv02"></a><a id="camera_control"></a><a id="eosinterfaceingresscamera_controlv02"></a>

## Ports

Each target owns its input route. Actuator commands and scoped Stop go through Dispatcher admission. The camera control route works independently of the frame route.

**`activation`**, input, the demo skill requires an EI source, `button_activation@v0.2`\
`eos.skill.demo.joint_position@v0.2` accepts an EI activation event over a Unix socket.

**`request`**, input, optional on remote Dispatcher, `robot_command@v0.2`\
`eos.dispatcher.parts.control_remote@v0.2` receives a typed command or Stop through the run- and revision-fenced Unix data session.

**`control`**, input, MuJoCo camera control requires a Workbench source, `camera_control@v0.1`\
`eos.hardware.camera.control@v0.2` receives session and pose requests for the verified camera service.

**`step`**, input, optional on remote Dispatcher, `robot_step@v0.1`\
EI Execute publishes Mission steps to this port. See the [Dispatcher reference][doc:node.eos-dispatcher.parts] for the step and receipt contracts.

## Types

The examples use illustrative protobuf text notation. Each registered datatype defines its JSON v1 encoding.

**`activation`**, [`button_activation@v0.2`][doc:types.button-activation].

```textproto
event_id: "click-1"
kind: "activate"
```

**`request`**, [robot_command@v0.2](../../../../../contract/foundation/schemas/node/robot_command.v0.2.schema.json).

```textproto
op: "stop"
event_id: "arm-1"
dispatcher: "eos/dispatcher/parts/control"
```

**`control`**, [camera_control@v0.1](../../../../../contract/foundation/schemas/node/camera_control.v0.1.schema.json).

```textproto
operation: "acquire"
session_id: "view-1"
sequence: 0
```

## Limits and safety

Stop closes admission for the run and clears camera control leases.

**`activation`**. EOS verifies the admitted source. Actuator authority stays with Dispatcher.

**`request`**. Dispatcher verifies the run, revision, source, target and selected part. Read command or Stop outcomes from Dispatcher.

**`control`**. EOS checks the source, run, revision, camera service capability, lease and session ordering. The Workbench frame input may stay unwired.

## Links and verification

Verify route admission and rejection behavior in the server contracts. [Demo activation][doc:interfaces.server.eos.eos-demo-arm-activation], [camera control][doc:interfaces.server.isos.post-apiisosv1visioncontrol]

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../../../api/server/eos.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.isos.post-apiisosv1visioncontrol]: <../../../../api/server/isos.md#doc-interfaces-server-isos-post-apiisosv1visioncontrol>
[doc:node.eos-dispatcher.parts]: <../dispatcher/parts.md>
[doc:node.eos-interface.ingress:zh]: <../../../../../docs_cn/specs/node/eos/interface/ingress_cn.md>
[doc:nodes.eos.interface]: <../interface.md>
[doc:types.button-activation]: <../../../../api/type/descriptors.md#doc-types-button-activation>
<!-- doc-links:end -->
