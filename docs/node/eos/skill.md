# EOS demo skill

<a id="skill_demo"></a><a id="skill_demo--skilldemo-group"></a><a id="skilldemo-group"></a>

## skill/demo group

<a id="skill_demo--joint-position"></a><a id="joint-position"></a><a id="skill_demo--eosskilldemojointpositionv02"></a><a id="eosskilldemojoint_positionv02"></a>

### eos.skill.demo.joint_position@v0.2

<a id="skill_demo--node-behavior-1"></a><a id="node-behavior"></a>
**Node behavior:** Converts activation and current joint state into a standard absolute joint-position target.

**Input:** `activation`: `button_activation@v0.2`, in process.

**Output:** `command`: `joint_position_command@v0.2`, in process.

<a id="skill_demo--owner-and-lifecycle-1"></a><a id="owner-and-lifecycle"></a>
**Owner and lifecycle:** Emits `joint_names` and absolute `position_rad` using the shared manipulator contract; Dispatcher owns admission before movement.

See [arm control][doc:interfaces.server.eos.eos-demo-arm-activation].

[Shared manipulator payload fields and validation][doc:types.hardware].

<a id="activation-and-target-example"></a>
**Activation and target:** Activation input follows the [button contract][doc:nodes.isos.ui.input].

The host reads the current joint snapshot from the hardware status source into the skill invocation context (`context.joint_state`); it is not an additional activation field or control port. The demo adds `[0.05, -0.04, 0.03, -0.02, 0.01, -0.01]` radians to that six-joint snapshot and emits an absolute target. A zero snapshot produces the [standard command example][doc:types.hardware.jointpositioncommandv02]. Missing or invalid state rejects preparation before Dispatcher admission.

<a id="settings-and-timing"></a>
**Settings and timing:** This node declares no graph settings and no periodic frequency. Both ports use `in_process`; activation is event data and the absolute target is command data. One admitted activation prepares one target using the current snapshot; no periodic movement or default target is generated. Joint names, current state and configured limits come from the admitted hardware context.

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
  - [EOS interface nodes](interface.md)
  - [EOS resource nodes](pool.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../api/server/eos.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:nodes.eos]: <README.md>
[doc:nodes.isos.ui.input]: <../isos/ui/input.md>
[doc:project]: <../../../README.md>
[doc:types.hardware]: <../../api/type/hardware.md>
[doc:types.hardware.jointpositioncommandv02]: <../../api/type/hardware.md#doc-types-hardware-jointpositioncommandv02>
<!-- doc-links:end -->
