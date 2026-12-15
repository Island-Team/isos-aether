# Dispatcher parts

[中文][doc:node.eos-dispatcher.parts:zh] | [System architecture][doc:system.overview] | [part](../../../../../crates/eos-builtin-nodes/dispatcher/parts/part.rs), [control_event](../../../../../crates/eos-builtin-nodes/dispatcher/parts/control_event.rs), [control_remote](../../../../../crates/eos-builtin-nodes/dispatcher/parts/control_remote.rs), [port derivation](../../../../../crates/eos-profile/src/lib.rs)

EOS `eos.dispatcher.parts.part@v0.2` admits commands for one hardware input. The `eos.dispatcher.parts.control_event@v0.2` and `eos.dispatcher.parts.control_remote@v0.2` variants admit commands for multiple named parts of one robot.

<a id="doc-nodes-eos-dispatcher"></a><a id="eos-dispatcher-nodes"></a><a id="dispatcher_parts"></a><a id="dispatcherparts-group"></a><a id="doc-nodes-eos-dispatcher-dispatcherparts-group"></a><a id="eosdispatcherpartspartv02"></a><a id="eosdispatcherpartscontrolv02"></a><a id="port-interface"></a>

## Ports

Each hardware part has one Dispatcher owner. Its command input must bind the admitted Dispatcher output. Named part ports inherit the exact type, data class, carrier and delivery mode of the selected hardware. In `delta` mode the single-part node takes increments and releases absolute targets.

**`command`**, single-part input, optional graph source, hardware type in direct mode or `joint_delta_command@v0.2` in delta mode\
Accepts a direct target or an increment resolved against fresh observed positions.

**`request`**, multi-part input, optional connection, `robot_command@v0.2`\
Accepts a command envelope or scoped Stop. `control_event` takes an in-process event and `control_remote` uses the Foundation Unix data session.

**`step`**, remote multi-part input, optional connection, `robot_step@v0.1`\
Receives one step from EI Execute, with one action for each distinct selected hardware part.

**Selected part name**, multi-part input, optional connection, exact hardware command type\
Accepts a typed command from an admitted EOS interface or skill.

**`command`**, single-part output, requires selected hardware binding, exact hardware command type\
Releases an admitted command to the bound hardware part.

**`receipt`**, multi-part output, no return edge required, `command_receipt@v0.2`\
Reports the retained admission outcome as a Unix socket event.

**`step_receipt`**, remote multi-part output, no return edge required, `robot_step_receipt@v0.1`\
Retains the correlated step and individual action outcomes for Execute.

**Selected part name**, multi-part output, requires selected hardware binding, exact hardware command type\
Releases the admitted command to the selected hardware. Physical state comes from independent observation.

## Types

The examples use illustrative protobuf text notation. Each registered datatype defines its JSON v1 encoding. The dynamic port examples select the mock arm. The selected hardware determines the actual type.

**Input `command`**, [`joint_delta_command@v0.2`][doc:types.hardware.jointdeltacommandv02].

```textproto
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
delta_rad: [0.05, -0.04, 0.03, -0.02, 0.01, -0.01]
```

**`request`**, [robot_command@v0.2](../../../../../contract/foundation/schemas/node/robot_command.v0.2.schema.json).

```textproto
op: "stop"
event_id: "arm-1"
dispatcher: "eos/dispatcher/parts/control"
```

**`step`**, [`robot_step@v0.1`](../../../../../contract/foundation/schemas/node/robot_step.v0.1.schema.json).

```textproto
protocol: "robot_step/1"
step_id: "step-1"
dispatcher: "eos/dispatcher/parts/control"
actions {
  op: "command"
  event_id: "move-1"
  dispatcher: "eos/dispatcher/parts/control"
  part_port: "arm"
  node: "eos/hardware/mock/arm"
  port: "command"
  payload {
    joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
    position_rad: [0.05, -0.04, 0.03, -0.02, 0.01, -0.01]
  }
}
```

**Selected part input**, [`joint_position_command@v0.2`][doc:types.hardware.jointpositioncommandv02].

```textproto
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
position_rad: [0.05, -0.04, 0.03, -0.02, 0.01, -0.01]
```

**Output `command`**, [`joint_position_command@v0.2`][doc:types.hardware.jointpositioncommandv02].

```textproto
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
position_rad: [0.05, -0.04, 0.03, -0.02, 0.01, -0.01]
```

**`receipt`**, [command_receipt@v0.2](../../../../../contract/foundation/schemas/node/command_receipt.v0.2.schema.json). The explicit `null` represents a required nullable JSON field.

```textproto
event_id: "arm-1"
ok: true
outcome: "stopped"
dispatcher: "eos/dispatcher/parts/control"
error: null
```

**`step_receipt`**, [`robot_step_receipt@v0.1`](../../../../../contract/foundation/schemas/node/robot_step_receipt.v0.1.schema.json).

```textproto
protocol: "robot_step_receipt/1"
step_id: "step-1"
dispatcher: "eos/dispatcher/parts/control"
ok: true
outcome: "completed"
error: null
actions {
  event_id: "move-1"
  ok: true
  outcome: "completed"
  dispatcher: "eos/dispatcher/parts/control"
  error: null
}
```

**Selected part output**, [`joint_position_command@v0.2`][doc:types.hardware.jointpositioncommandv02].

```textproto
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
position_rad: [0.05, -0.04, 0.03, -0.02, 0.01, -0.01]
```

<a id="validation-and-failure-behavior"></a><a id="configuration-and-timing"></a>

## Limits and safety

A Dispatcher owns its admission child and durable journal. Hardware workers can be shared within one EOS owner. Stop closes that Dispatcher's admission before stopping the scoped parts. Other Dispatchers keep their own admission state. Commands are admitted on arrival, with no periodic rate or default movement.

**Input `command`**. Direct mode supports the built-in demo skill as a graph producer. Delta mode uses the owner API. Unsupported connected producers fail setup with `unsupported_execution` and `part_graph_input_unavailable`. Delta targets add the direction-adjusted increment to a ready, fresh observed position. Direct mode applies joint directions about zero and preserves the payload when directions are absent. There is no calibration offset. Conversion follows durable deduplication, so an identical retry returns the retained outcome.

**`request`**. The owner checks the source port, run and revision. Dispatcher checks the envelope's exact target and selected part and records the supplied `event_id`. The remote variant uses the same EOS instance as Execute's snapshot. A queued request records arrival, and `op: stop` requests confirmed scoped Stop.

**`step`**. The full step must match the run, revision, Dispatcher, parts, action IDs and exact hardware payloads. Dispatcher reserves every action before releasing any. Overlapping parts, active movement leases and oversized steps reject. Actions can be submitted concurrently. A shared adapter worker can serialize its callbacks.

**Selected part input**. Only an admitted EOS interface or skill route may supply commands. A matching type alone carries no actuator authority. Declaration-only ports supply no executable route.

**Output `command`**. Release follows the selected hardware's exact contract. Closed admission, expired context, invalid values, unknown fields and uncertain previous releases prevent new movement. The owner also checks declared joints, axes, frame, lease, health, freshness, limits and command deadlines. Do not automatically retry uncertain outcomes.

**`receipt`**. Single-command callers read the selected Dispatcher's latest receipt through private `POST /v1/observe` using the active run, revision and owner-local path, and correlates `event_id`. The owner keeps the last receipt across producer loss and clears it at run teardown. Confirmed Stop and uncertain Stop have distinct outcomes.

**Selected part output**. Each binding selects one hardware input. Repeated hardware claims are rejected and unselected inputs such as `mode` stay unavailable. The node supplies no multiple-producer arbitration, priority selection or synchronized controller start. Several outputs can share workers or locks.

**Single-part settings.**

| Setting | Type, purpose and validation | Default |
| --- | --- | --- |
| `hardware_node` | Hardware actuator node path in the same EOS instance; no other Dispatcher may claim that hardware. | Required |
| `hardware_input` | Exact declared command-class hardware input name. | Required |
| `input_mode` | `direct` forwards the selected command representation; `delta` converts joint increments using fresh observed positions; currently supported by the built-in mock arm. Unsupported hardware/mode combinations reject validation. | `direct` |
| `directions` | Object keyed by declared joint names; each value is number `1` or `-1`. Reverses the corresponding joint target in direct mode or increment in delta mode. Unknown joints reject. Nonempty direction maps currently require the built-in mock arm. | Empty object; omitted joints use `1` |

**`step_receipt`**. Read the latest step outcome for the current run using `port: "step_receipt"`. Partial or uncertain release inhibits further motion until Stop recovery.

**Multi-part settings.** Required `parts` contains 1–256 bindings, each with only the required strings `port`, `hardware_node` and `hardware_input`. Part names `request`, `receipt`, `step` and `step_receipt` are reserved and duplicate names are rejected. There is no default part list. Only the remote variant uses `max_command_bytes`, from 256 to 32,768 bytes with a default of 32,768 bytes. Use a lower value to impose a tighter limit than the registered command and step datatypes. A single-part mode change alters the input contract, so update incompatible edges before Apply.

## Links and verification

Verify requests, receipts and scoped Stop at their owning boundaries. [EOS owner API][doc:interfaces.server.eos.eos-package-node-contributions], [Dispatcher runtime][doc:design.eos.dispatcher], [hardware status][doc:nodes.eos.hardware]

Use the EOS owner tests to check exact targets, byte limits, post-Stop rejection, receipt correlation and stale run or revision rejection.

```sh
cargo test -p eos-owner direct_sdk_request_preserves_dispatcher_target_stop_and_byte_bound
cargo test -p eos-owner execute_reads_dispatcher_outcome_without_a_reverse_link
```

The worker test sends a two-part step through independent mock and native sockets and checks that both receive the command before either replies. Owner tests cover part overlap, exact replay, lease fencing across restart, partial release and Stop.

```sh
cargo test --locked -p eos-runtime --test dispatcher_worker
cargo test --locked -p eos-owner --lib worker::dispatcher::tests
```

<!-- doc-links:start -->
[doc:design.eos.dispatcher]: <../../../core/eos/dispatcher.md>
[doc:interfaces.server.eos.eos-package-node-contributions]: <../../../../api/server/eos.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:node.eos-dispatcher.parts:zh]: <../../../../../docs_cn/specs/node/eos/dispatcher/parts_cn.md>
[doc:nodes.eos.hardware]: <../hardware.md>
[doc:system.overview]: <../../../../architecture.md>
[doc:types.hardware.jointdeltacommandv02]: <../../../../api/type/hardware/manipulator.md#doc-types-hardware-jointdeltacommandv02>
[doc:types.hardware.jointpositioncommandv02]: <../../../../api/type/hardware/manipulator.md#doc-types-hardware-jointpositioncommandv02>
<!-- doc-links:end -->
