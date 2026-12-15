# Demo

[中文][doc:node.eos-skill.demo:zh] | [System architecture][doc:system.overview] | [`joint_position`](../../../../../crates/eos-builtin-nodes/skill/demo/joint_position.rs)

The built-in native node `eos.skill.demo.joint_position@v0.2` builds a six-joint position target for the bundled mock arm from each admitted activation.

## Ports

<a id="doc-nodes-eos-skill"></a><a id="eos-demo-skill"></a><a id="skill_demo"></a><a id="skill_demo--skilldemo-group"></a><a id="skilldemo-group"></a><a id="skill_demo--joint-position"></a><a id="joint-position"></a><a id="skill_demo--eosskilldemojointpositionv02"></a><a id="eosskilldemojoint_positionv02"></a><a id="skill_demo--node-behavior-1"></a><a id="node-behavior"></a><a id="settings-and-timing"></a><a id="activation-and-target-example"></a><a id="skill_demo--owner-and-lifecycle-1"></a><a id="owner-and-lifecycle"></a>

Activation arrives over the declared EI `unix_socket` event route. The EOS host supplies the current hardware snapshot in `context.joint_state`, and the skill emits one `in_process` command event for that activation.

**`activation`**, input, required connection, `button_activation@v0.2`\
Receives the admitted EI trigger event.

**`command`**, output, required connection, `joint_position_command@v0.2`\
Sends an absolute joint target to Dispatcher for admission.

## Types

The linked contract owns JSON v1 encoding. Examples show values in protobuf text notation.

**`activation`**, `button_activation@v0.2`, Shared [activation contract][doc:types.button-activation]

```textproto
event_id: "event-001"
kind: "activate"
```

**`command`**, `joint_position_command@v0.2`, Shared [joint-position contract][doc:types.hardware.jointpositioncommandv02]

```textproto
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
position_rad: [0.05, -0.04, 0.03, -0.02, 0.01, -0.01]
```

## Limits and safety

EOS admits activation and Dispatcher admits movement. Confirmed deployment Stop closes command admission and reaps the mock worker.

**`activation`**. The payload must carry `kind: "activate"` and a valid event ID. Missing or invalid hardware state rejects preparation. Stale identities and duplicate event IDs are checked by the owner route.

**`command`**. The target adds `[0.05, -0.04, 0.03, -0.02, 0.01, -0.01]` rad to the six-joint snapshot. The example uses a zero snapshot. Dispatcher and the selected adapter check joint order, health and position limits before movement.

The skill has no settings or periodic frequency. Its implementation uses native ABI `isos_node_v1`.

## Links and verification

Check the node declaration for the offsets and [EOS demo activation][doc:interfaces.server.eos.eos-demo-arm-activation] for route admission and result handling.

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../../../api/server/eos.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:node.eos-skill.demo:zh]: <../../../../../docs_cn/specs/node/eos/skill/demo_cn.md>
[doc:system.overview]: <../../../../architecture.md>
[doc:types.button-activation]: <../../../../api/type/descriptors.md#doc-types-button-activation>
[doc:types.hardware.jointpositioncommandv02]: <../../../../api/type/hardware/manipulator.md#doc-types-hardware-jointpositioncommandv02>
<!-- doc-links:end -->
