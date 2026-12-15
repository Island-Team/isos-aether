# Execute

<a id="bridge-command-translation"></a>

[中文][doc:nodes.ei.bridge.command:zh] | [EI Mission][doc:nodes.ei.mission] > Execute | [Declaration](../../../../../ei/node/mission/command/execute/__init__.py)

`ei.mission.command.execute@v0.2` validates one selected Plan step and awaits its correlated Dispatcher result.

| Port | Direction | Datatype | Use |
| --- | --- | --- | --- |
| `next` | Input, one source | `mission_event@v0.1` | Connect Plan's `next` output. |
| `snapshot` | Input, one source, Unix socket | `robot_snapshot@v0.1` | Connect the selected EOS status snapshot. |
| `step` | Output, Unix socket | `robot_step@v0.1` | Connect to the one selected EOS remote Dispatcher `step` input. |
| `current` | Output | `mission_event@v0.1` | Feed the Plan's execution feedback input and System Transfer Pin. |

Execute uses the `applied_robot_profile_v1` dependency to match generated actions to the exact saved Dispatcher and snapshot source. It compares each control with the current EOS snapshot, checks observation prerequisites, validates arguments against the registered datatype and any legacy policy, and enforces distinct hardware targets within the complete step. EOS validates the typed batch and owns release. The EOS step carrier admits 1–16 actions and at most 32,768 encoded bytes. [Dispatcher parts][doc:nodes.eos.dispatcher]

Execute reads the matching `robot_step_receipt@v0.1` through the owner session. A completed receipt reports command completion. With effect verification enabled and adapter-declared checks for every action, Execute also waits for fresh matching measurements. Results identify completion, rejection or uncertainty and report whether effects were verified. An uncertain release blocks further submissions from this Execute instance until Stop. Mission can continue observing and recording outcomes. Stop fences subsequent submissions and results. EOS owns physical Stop. [Robot profile][doc:design.isos.robot-profile]

## Settings

**`ei.mission.command.execute@v0.2`**

<!-- ei-node:ei.mission.command.execute@v0.2:settings:start -->
<!-- ei-node:ei.mission.command.execute@v0.2:settings:end -->
